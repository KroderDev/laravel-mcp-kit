use std::{
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use cargo_metadata::{Metadata, MetadataCommand, Package, TargetKind};

pub struct Project {
    pub root: PathBuf,
    pub package: Package,
    pub binary: String,
}

impl Project {
    /// Locate the standalone manifest without asking Cargo to read it before we hold the lock.
    pub fn locate() -> Result<PathBuf> {
        let current = env::current_dir()?.canonicalize()?;
        for dir in current.ancestors() {
            match fs::symlink_metadata(dir.join("Cargo.toml")) {
                Ok(meta) => {
                    ensure!(
                        meta.is_file(),
                        "expected a regular Cargo.toml in {}",
                        dir.display()
                    );
                    return Ok(dir.to_owned());
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("locating Cargo.toml in {}", dir.display()));
                }
            }
        }
        anyhow::bail!("no Cargo.toml found; run inside a Laravel Rust package")
    }

    pub fn discover(root: PathBuf) -> Result<Self> {
        let info = MetadataCommand::new()
            .current_dir(&root)
            .no_deps()
            .exec()
            .context(
                "discovering project with cargo metadata; run inside a Laravel Rust package",
            )?;
        let package = info
            .root_package()
            .context("expected a root package (virtual workspaces are not supported)")?;
        ensure!(
            info.workspace_members.len() == 1
                && package.manifest_path.parent() == Some(&info.workspace_root),
            "expected a standalone Laravel Rust package; multi-package workspaces are not supported"
        );
        ensure!(
            info.workspace_root.as_std_path().canonicalize()? == root,
            "Cargo workspace root differs from the locked project directory"
        );
        let library = package
            .targets
            .iter()
            .find(|target| target.kind.contains(&TargetKind::Lib));
        ensure!(
            library.is_some_and(|target| target.name == "app"
                && target.src_path == info.workspace_root.join("src/lib.rs")),
            "expected the scaffold's `app` library at src/lib.rs"
        );
        let mut binaries = package
            .targets
            .iter()
            .filter(|target| target.kind.contains(&TargetKind::Bin));
        let binary = binaries
            .next()
            .context("expected a binary at src/main.rs")?;
        ensure!(
            binary.src_path == info.workspace_root.join("src/main.rs") && binaries.next().is_none(),
            "expected exactly one binary at src/main.rs"
        );
        Ok(Self {
            root,
            package: package.clone(),
            binary: binary.name.clone(),
        })
    }

    pub fn cargo(&self) -> Command {
        let mut cmd = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        cmd.current_dir(&self.root);
        cmd
    }

    pub fn metadata(&self, locked: bool) -> Result<Metadata> {
        let mut cmd = MetadataCommand::new();
        cmd.current_dir(&self.root);
        if locked {
            cmd.other_options(vec!["--locked".into()]);
        }
        cmd.exec()
            .context("resolving Cargo dependencies; review the manifest and lockfile")
    }

    pub fn read(&self, relative: &str) -> Result<Option<String>> {
        self.path(relative)?
            .map(|path| fs::read_to_string(path).with_context(|| format!("reading {relative}")))
            .transpose()
    }

    pub fn require(&self, relative: &str) -> Result<String> {
        self.read(relative)?
            .with_context(|| format!("expected {relative} in the Laravel scaffold"))
    }

    /// Reject symlinks observed during inspection. This is not a race-free path lookup.
    pub fn path(&self, relative: &str) -> Result<Option<PathBuf>> {
        let mut path = self.root.clone();
        ensure!(
            fs::symlink_metadata(&path)?.is_dir(),
            "project root changed: {}",
            path.display()
        );
        let mut parts = Path::new(relative).components().peekable();
        while let Some(part) = parts.next() {
            let Component::Normal(part) = part else {
                anyhow::bail!("invalid project path: {relative}");
            };
            path.push(part);
            match fs::symlink_metadata(&path) {
                Ok(meta) => ensure!(
                    if parts.peek().is_some() {
                        meta.is_dir()
                    } else {
                        meta.is_file()
                    },
                    "expected regular file and directories (not symlinks): {relative}"
                ),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error).with_context(|| format!("inspecting {relative}")),
            }
        }
        Ok(Some(path))
    }
}
