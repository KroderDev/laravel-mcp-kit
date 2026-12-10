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
                replace(&path, &change.after, change.before.is_some())?;
                applied.push(change);
            }
            verify()
        })();
        if let Err(error) = result {
            for change in applied.into_iter().rev() {
                let restore = || -> Result<()> {
                    ensure!(
                        project.read(&change.path)?.as_deref() == Some(&change.after),
                        "{} changed after it was written",
                        change.path
                    );
                    let path = project.root.join(&change.path);
                    match &change.before {
                        Some(before) => replace(&path, before, true)?,
                        None => fs::remove_file(path)?,
                    }
                    Ok(())
                };
                if let Err(rollback) = restore() {
                    return Err(error.context(format!(
                        "rollback stopped: {rollback:#}; review backups in {}",
                        journal.display()
                    )));
                }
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
            ensure!(
                project.read(&change.path)? == change.before,
                "{} changed since planning; retry from the new source",
                change.path
            );
        }
        Ok(())
    }

    fn backup(&self, project: &Project, journal: &Path) -> Result<()> {
        let mut list = String::from(
            "Review the project and restore originals from before/ if rolling back.\nOnly remove planned new files after confirming you do not need their contents.\n\n",
        );
        for change in &self.0 {
            if change.before.is_some() {
                let backup = journal.join("before").join(&change.path);
                fs::create_dir_all(backup.parent().context("backup path has no parent")?)?;
                fs::copy(project.root.join(&change.path), backup)?;
                list.push_str(&format!("restore {}\n", change.path));
            } else {
                list.push_str(&format!("review/remove {}\n", change.path));
            }
        }
        fs::write(journal.join("RECOVER.txt"), list)?;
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
