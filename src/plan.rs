use std::{
    fs::{self, File, Metadata, Permissions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use similar::TextDiff;

use crate::project::Project;

const RECOVERY: &str = ".laravel-mcp-recovery";
const REPORT: &str = "RECOVER.txt";
const STAGING: &str = ".laravel-mcp-staging-";
const FINISHED: &str = ".laravel-mcp-finished-";

#[derive(Default)]
pub struct Plan(Vec<Change>);

struct Change {
    path: String,
    before: Option<String>,
    after: String,
}

struct Entry<'a> {
    change: &'a Change,
    before: Option<FileState>,
}

#[derive(PartialEq, Eq)]
struct FileState {
    permissions: Permissions,
    #[cfg(unix)]
    identity: (u64, u64),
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
        let (journal, entries) = self.prepare(project)?;
        let mut applied = Vec::new();
        let mut dirs = Vec::new();
        let result = (|| {
            for entry in &entries {
                let state = entry.apply(project, &mut dirs)?;
                applied.push((entry, state));
            }
            verify()?;
            for (entry, state) in &applied {
                entry.check_installed(project, state)?;
            }
            retire(project, &journal).context("finalizing verified changes")
        })();
        if let Err(error) = result {
            let mut conflicts = Vec::new();
            for (entry, state) in applied.into_iter().rev() {
                if let Err(rollback) = entry.restore(project, &state) {
                    conflicts.push(format!("{}: {rollback:#}", entry.change.path));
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
            if let Err(cleanup) = retire(project, &journal) {
                return Err(error.context(format!(
                    "changes rolled back but could not retire {}; review {REPORT}: {cleanup:#}",
                    journal.display()
                )));
            }
            return Err(error.context("changes rolled back"));
        }
        Ok(())
    }

    fn prepare(&self, project: &Project) -> Result<(PathBuf, Vec<Entry<'_>>)> {
        let staging = private_dir(&project.root, STAGING).context("staging recovery journal")?;
        let mut entries = Vec::new();
        let mut list = format!(
            "Laravel MCP Kit recovery journal\n\nStop the installer and its Cargo children before recovering. Only {RECOVERY}/ is active.\n\
             The paths below are planned, not necessarily applied. Compare live files, including permissions,\n\
             with before/ (originals), after/ (planned bytes), and your version control diff.\n\
             Leave originals alone. Restore or remove planned output only if you can attribute it to the kit.\n\
             Merge or retain divergent or uncertain paths manually. Remove this directory only after review.\n\n"
        );
        for change in &self.0 {
            let current = FileState::read(project, &change.path)?;
            ensure!(
                current.as_ref().map(|(text, _)| text) == change.before.as_ref(),
                "{} changed since planning; retry from the new source",
                change.path
            );
            snapshot(staging.path(), "after", &change.path, &change.after, None)?;
            if let Some((before, state)) = &current {
                snapshot(
                    staging.path(),
                    "before",
                    &change.path,
                    before,
                    Some(&state.permissions),
                )?;
                list.push_str(&format!("restore {}\n", change.path));
            } else {
                list.push_str(&format!("review/remove {}\n", change.path));
            }
            entries.push(Entry {
                change,
                before: current.map(|(_, state)| state),
            });
        }
        write_snapshot(&staging.path().join(REPORT), &list, None)?;
        require_clean(&project.root)?;
        let journal = project.root.join(RECOVERY);
        fs::rename(staging.path(), &journal).context("publishing the prepared recovery journal")?;
        // The scratch name no longer exists. Avoid any later path-based cleanup of that name.
        let _ = staging.keep();
        Ok((journal, entries))
    }
}

impl Entry<'_> {
    fn check_original(&self, project: &Project) -> Result<()> {
        ensure!(
            self.matches(project, self.change.before.as_deref(), self.before.as_ref())?,
            "{} changed since planning; retry from the new source",
            self.change.path
        );
        Ok(())
    }

    fn check_installed(&self, project: &Project, state: &FileState) -> Result<()> {
        ensure!(
            self.matches(project, Some(&self.change.after), Some(state))?,
            "{} changed after it was written",
            self.change.path
        );
        Ok(())
    }

    fn matches(
        &self,
        project: &Project,
        text: Option<&str>,
        state: Option<&FileState>,
    ) -> Result<bool> {
        let live = FileState::read(project, &self.change.path)?;
        Ok(live.as_ref().map(|(text, _)| text.as_str()) == text
            && live.as_ref().map(|(_, state)| state) == state)
    }

    fn apply(&self, project: &Project, dirs: &mut Vec<PathBuf>) -> Result<FileState> {
        let path = project.root.join(&self.change.path);
        // Validate the path before creating directories or a temporary file, then again just
        // before publishing the replacement, after the temporary file has been written/synced.
        self.check_original(project)?;
        make_dirs(path.parent().context("planned file has no parent")?, dirs)?;
        publish(&path, &self.change.after, self.before.as_ref(), || {
            self.check_original(project)
        })
    }

    fn restore(&self, project: &Project, installed: &FileState) -> Result<()> {
        self.check_installed(project, installed)?;
        let path = project.root.join(&self.change.path);
        if let Some(before) = &self.change.before {
            publish(&path, before, self.before.as_ref(), || {
                self.check_installed(project, installed)
            })?;
        } else {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

impl FileState {
    fn from_metadata(meta: Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            permissions: meta.permissions(),
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino()),
        }
    }

    fn read(project: &Project, relative: &str) -> Result<Option<(String, Self)>> {
        let Some(path) = project.path(relative)? else {
            return Ok(None);
        };
        let mut file = File::open(path).with_context(|| format!("opening {relative}"))?;
        let mut text = String::new();
        file.read_to_string(&mut text)
            .with_context(|| format!("reading {relative}"))?;
        Ok(Some((text, Self::from_metadata(file.metadata()?))))
    }
}

/// Keep the directory handle open for the entire command. Dry runs leave no lock file.
#[cfg(unix)]
pub fn lock(root: &Path) -> Result<File> {
    use std::fs::TryLockError;

    let file = File::open(root).context("opening project directory for the installer lock")?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => bail!(
            "another Laravel MCP Kit command is running in {}; wait for it to finish before retrying",
            root.display()
        ),
        Err(TryLockError::Error(error)) => {
            Err(error).context("acquiring the project installer lock")
        }
    }
}

#[cfg(not(unix))]
pub fn lock(_root: &Path) -> Result<File> {
    bail!("project directory locking requires Unix")
}

pub fn require_clean(root: &Path) -> Result<()> {
    match fs::symlink_metadata(root.join(RECOVERY)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).context("checking for an active recovery journal"),
        Ok(_) => bail!(
            "found active {RECOVERY}; review {REPORT} before retrying. If instructions or snapshots are missing, preserve the journal and compare the application with version control"
        ),
    }
}

fn private_dir(root: &Path, prefix: &str) -> std::io::Result<tempfile::TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(prefix);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(Permissions::from_mode(0o700));
    }
    builder.tempdir_in(root)
}

fn retire(project: &Project, journal: &Path) -> Result<()> {
    let finished =
        private_dir(&project.root, FINISHED).context("creating journal cleanup directory")?;
    // Rename is the commit/rollback completion point. Never recursively delete an active
    // journal: an interruption would leave a partial journal that looked uncommitted.
    fs::rename(journal, finished.path().join("journal")).context("retiring recovery journal")?;
    let path = finished.path().to_owned();
    if let Err(error) = finished.close() {
        eprintln!(
            "warning: could not remove inactive journal at {}: {error}; remove it manually",
            path.display()
        );
    }
    Ok(())
}

fn snapshot(
    root: &Path,
    side: &str,
    relative: &str,
    text: &str,
    permissions: Option<&Permissions>,
) -> Result<()> {
    let path = root.join(side).join(relative);
    fs::create_dir_all(path.parent().context("snapshot path has no parent")?)?;
    write_snapshot(&path, text, permissions)
        .with_context(|| format!("writing {side} snapshot of {relative}"))
}

fn write_snapshot(path: &Path, text: &str, permissions: Option<&Permissions>) -> Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(text.as_bytes())?;
    if let Some(permissions) = permissions {
        file.set_permissions(permissions.clone())?;
    }
    file.sync_all()?;
    Ok(())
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

fn publish(
    path: &Path,
    content: &str,
    original: Option<&FileState>,
    recheck: impl FnOnce() -> Result<()>,
) -> Result<FileState> {
    let dir = path.parent().context("file has no parent")?;
    let mut file = tempfile::Builder::new()
        .prefix(".laravel-mcp-write-")
        .tempfile_in(dir)
        .with_context(|| format!("staging replacement for {}", path.display()))?;
    file.write_all(content.as_bytes())?;
    if let Some(original) = original {
        file.as_file()
            .set_permissions(original.permissions.clone())?;
    }
    file.as_file().sync_all()?;
    let state = FileState::from_metadata(file.as_file().metadata()?);
    recheck()?;
    if original.is_some() {
        file.persist(path)
            .with_context(|| format!("replacing {}", path.display()))?;
    } else {
        file.persist_noclobber(path)
            .with_context(|| format!("creating {}", path.display()))?;
    }
    Ok(state)
}
