use std::{fs, path::Component};

use anyhow::{Context, Result, ensure};
use cargo_metadata::{Metadata, MetadataCommand};

use crate::{compat, project::Project};

/// Resolve against an isolated manifest and lockfile, without copying app files or executing build scripts.
pub struct Sandbox<'a> {
    project: &'a Project,
    dir: tempfile::TempDir,
}

impl<'a> Sandbox<'a> {
    pub fn new(project: &'a Project) -> Result<Self> {
        ensure!(
            project.package.dependencies.iter().all(|dep| dep
                .source
                .as_ref()
                .is_some_and(|s| s.repr == compat::REGISTRY)),
            "this release can only stage projects with direct crates.io dependencies (no path, git or alternate registries)"
        );
        let dir = tempfile::tempdir().context("creating isolated Cargo resolver directory")?;
        for target in &project.package.targets {
            let relative = target
                .src_path
                .as_std_path()
                .strip_prefix(&project.root)
                .context("Cargo target points outside the project")?;
            ensure!(
                relative
                    .components()
                    .all(|part| matches!(part, Component::Normal(_))),
                "unsupported Cargo target path: {}",
                relative.display()
            );
            let path = dir.path().join(relative);
            fs::create_dir_all(
                path.parent()
                    .context("Cargo target has no parent directory")?,
            )?;
            fs::write(path, "")?;
        }
        Ok(Self { project, dir })
    }

    pub fn resolve(&self, manifest: &str, lock: Option<&str>) -> Result<(Metadata, String)> {
        let manifest_path = self.dir.path().join("Cargo.toml");
        let lock_path = self.dir.path().join("Cargo.lock");
        fs::write(&manifest_path, manifest)?;
        match lock {
            Some(lock) => fs::write(&lock_path, lock)?,
            None if lock_path.exists() => fs::remove_file(&lock_path)?,
            None => (),
        }
        // Resolve from the original working directory so Cargo still sees its local configuration.
        let info = MetadataCommand::new()
            .current_dir(&self.project.root)
            .manifest_path(manifest_path)
            .exec()
            .context("resolving dependencies in an isolated manifest")?;
        Ok((info, fs::read_to_string(lock_path)?))
    }
}
