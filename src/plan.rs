use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use similar::TextDiff;

use crate::project::Project;

pub const RECOVERY: &str = ".laravel-mcp-recovery";

#[derive(Default)]
pub struct Plan(Vec<Change>);

struct Change {
    path: String,
    before: Option<String>,
    after: String,
}

impl Plan {
    pub fn add(&mut self, path: &str, before: Option<String>, after: String) -> Result<()> {
        ensure!(
            !self.0.iter().any(|change| change.path == path),
            "duplicate planned path {path}"
        );
        if before.as_deref() != Some(&after) {
            self.0.push(Change {
                path: path.into(),
                before,
                after,
            });
        }
        Ok(())
    }

    pub fn print(&self, dry_run: bool) {
        for change in &self.0 {
            let kind = if change.before.is_none() {
                "create"
            } else {
                "modify"
            };
            println!("  {kind} {}", change.path);
            if dry_run {
                let old = if change.before.is_some() {
                    format!("a/{}", change.path)
                } else {
                    "/dev/null".to_owned()
                };
                let new = format!("b/{}", change.path);
                print!(
                    "{}",
                    TextDiff::from_lines(change.before.as_deref().unwrap_or(""), &change.after)
                        .unified_diff()
                        .header(&old, &new)
                );
            }
        }
    }

    pub fn apply(&self, project: &Project, verify: impl FnOnce() -> Result<()>) -> Result<()> {
        self.check_originals(project)?;
        let journal = project.root.join(RECOVERY);
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&journal).with_context(|| {
            format!(
                "creating recovery directory {}; review any interrupted operation before retrying",
                journal.display()
            )
        })?;
        if let Err(error) = self.backup(project, &journal) {
            fs::remove_dir_all(&journal).context("cleaning up unused recovery directory")?;
            return Err(error);
        }
        let mut applied = Vec::new();
        let mut dirs = Vec::new();
        let result = (|| {
            self.check_originals(project)?;
            for change in &self.0 {
                let path = project.root.join(&change.path);
                make_dirs(
                    path.parent().context("planned file has no parent")?,
                    &mut dirs,
                )?;
                change.check_original(project)?;
                replace(&path, &change.after, change.before.is_some())?;
                applied.push(change);
            }
            verify()?;
            for change in &self.0 {
                change.check_installed(project)?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut conflicts = Vec::new();
            for change in applied.into_iter().rev() {
                let restore = || -> Result<()> {
                    change.check_installed(project)?;
                    let path = project.root.join(&change.path);
                    match &change.before {
                        Some(before) => replace(&path, before, true)?,
                        None => fs::remove_file(path)?,
                    }
                    Ok(())
                };
                if let Err(rollback) = restore() {
                    conflicts.push(format!("{}: {rollback:#}", change.path));
                }
            }
            if !conflicts.is_empty() {
                return Err(anyhow::Error::context(
                    error,
                    format!(
                        "rollback incomplete; preserved conflicting files; review {}:\n{}",
                        journal.display(),
                        conflicts.join("\n")
                    ),
                ));
            }
            for dir in dirs.into_iter().rev() {
                // Only remove directories we created, and only while they remain empty.
                let _ = fs::remove_dir(dir);
            }
            fs::remove_dir_all(&journal).context("cleaning up after rollback")?;
            return Err(error.context("changes rolled back"));
        }
        fs::remove_dir_all(&journal)
            .context("changes verified, but the recovery directory could not be removed")?;
        Ok(())
    }

    fn check_originals(&self, project: &Project) -> Result<()> {
        for change in &self.0 {
            change.check_original(project)?;
        }
        Ok(())
    }

    fn backup(&self, project: &Project, journal: &Path) -> Result<()> {
        let mut list = String::from(
            "Stop other kit commands before recovering. Project writes start only after this file is written.\n\nCompare each live file with after/ (planned output) and before/ (originals).\nIf live matches after/, restore from before/ or remove a planned new file.\nLeave already-restored files alone. Merge or retain any divergent edits manually.\nRemove this directory only after reviewing every path.\n\n",
        );
        for change in &self.0 {
            change.check_original(project)?;
            let planned = journal.join("after").join(&change.path);
            fs::create_dir_all(planned.parent().context("snapshot path has no parent")?)?;
            fs::write(planned, &change.after)?;
            if let Some(before) = &change.before {
                let backup = journal.join("before").join(&change.path);
                fs::create_dir_all(backup.parent().context("backup path has no parent")?)?;
                fs::write(&backup, before)?;
                fs::set_permissions(
                    backup,
                    fs::metadata(project.root.join(&change.path))?.permissions(),
                )?;
                list.push_str(&format!("restore {}\n", change.path));
            } else {
                list.push_str(&format!("review/remove {}\n", change.path));
            }
        }
        fs::write(journal.join("RECOVER.txt"), list)?;
        Ok(())
    }
}

impl Change {
    fn check_original(&self, project: &Project) -> Result<()> {
        ensure!(
            project.read(&self.path)? == self.before,
            "{} changed since planning; retry from the new source",
            self.path
        );
        Ok(())
    }

    fn check_installed(&self, project: &Project) -> Result<()> {
        ensure!(
            project.read(&self.path)?.as_deref() == Some(&self.after),
            "{} changed after it was written",
            self.path
        );
        Ok(())
    }
}

pub fn require_clean(project: &Project) -> Result<()> {
    match fs::symlink_metadata(project.root.join(RECOVERY)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
        Ok(_) => anyhow::bail!(
            "found {RECOVERY}; finish the running command or review RECOVER.txt before retrying"
        ),
    }
}

fn make_dirs(path: &Path, created: &mut Vec<PathBuf>) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => ensure!(meta.is_dir(), "expected a directory: {}", path.display()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            make_dirs(path.parent().context("no parent directory")?, created)?;
            fs::create_dir(path)?;
            created.push(path.into());
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn replace(path: &Path, content: &str, existed: bool) -> Result<()> {
    let dir = path.parent().context("file has no parent")?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(content.as_bytes())?;
    if existed {
        file.as_file()
            .set_permissions(fs::metadata(path)?.permissions())?;
        file.as_file().sync_all()?;
        file.persist(path)
            .with_context(|| format!("replacing {}", path.display()))?;
    } else {
        file.as_file().sync_all()?;
        file.persist_noclobber(path)
            .with_context(|| format!("creating {}", path.display()))?;
    }
    Ok(())
}
