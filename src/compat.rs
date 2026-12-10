use std::{collections::BTreeSet, sync::LazyLock};

use anyhow::{Context, Result, ensure};
use cargo_metadata::{DependencyKind, Metadata, semver::Version};
use toml_edit::DocumentMut;

use crate::project::Project;

static BASELINE: LazyLock<DocumentMut> = LazyLock::new(|| {
    include_str!("../compatibility.toml")
        .parse()
        .expect("valid embedded compatibility baseline")
});

pub fn template_revision() -> &'static str {
    BASELINE["template-revision"]
        .as_str()
        .expect("template revision string")
}

pub fn laravel_version() -> &'static str {
    BASELINE["laravel"]
        .as_str()
        .expect("Laravel version string")
}

pub fn rmcp_version() -> &'static str {
    BASELINE["rmcp"].as_str().expect("rmcp version string")
}

pub const SERVER: &[&str] = &["macros", "server", "transport-streamable-http-server"];
pub const CLIENT: &[&str] = &["transport-streamable-http-client-reqwest"];
pub const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

pub fn declared(project: &Project) -> Result<()> {
    let dependency = project
        .package
        .dependencies
        .iter()
        .find(|dependency| {
            dependency.name == "laravel-rust"
                && dependency.kind == DependencyKind::Normal
                && dependency.target.is_none()
                && dependency.rename.is_none()
        })
        .context("expected a direct `laravel-rust` dependency in [dependencies]")?;
    ensure!(
        dependency
            .source
            .as_ref()
            .is_some_and(|s| s.repr == REGISTRY)
            && !dependency.optional,
        "expected a non-optional crates.io Laravel Rust dependency"
    );
    let laravel = laravel_version();
    ensure!(
        dependency.req.matches(&Version::parse(laravel)?),
        "unsupported Laravel Rust requirement {}; this release supports {laravel}",
        dependency.req
    );
    Ok(())
}

pub fn resolved(info: &Metadata, integrated: bool) -> Result<()> {
    let graph = info
        .resolve
        .as_ref()
        .context("Cargo did not return a dependency graph")?;
    let package = info
        .root_package()
        .context("root package missing in Cargo metadata")?;
    let root = graph
        .nodes
        .iter()
        .find(|node| node.id == package.id)
        .context("package missing in Cargo resolve graph")?;
    let check = |name: &str, version: &str, features: &[&str]| -> Result<()> {
        let dep =
            root.deps
                .iter()
                .find(|dep| {
                    dep.name == name
                        && dep.dep_kinds.iter().any(|kind| {
                            kind.kind == DependencyKind::Normal && kind.target.is_none()
                        })
                })
                .with_context(|| format!("missing direct dependency: {name}"))?;
        let package = &info[&dep.pkg];
        ensure!(
            package.version.to_string() == version
                && package.source.as_ref().is_some_and(|s| s.repr == REGISTRY),
            "unsupported resolved {} {}; expected crates.io {version}",
            package.name,
            package.version
        );
        let node = graph
            .nodes
            .iter()
            .find(|node| node.id == dep.pkg)
            .context("dependency node missing")?;
        for feature in features {
            ensure!(
                node.features
                    .iter()
                    .any(|active| active.as_str() == *feature),
                "enable the `{feature}` feature on {name}"
            );
        }
        Ok(())
    };
    check("laravel", laravel_version(), &[])?;
    if integrated {
        check("rmcp", rmcp_version(), &[SERVER, CLIENT].concat())?;
    }
    Ok(())
}

pub fn locked_versions_preserved(before: &str, after: &str) -> Result<()> {
    fn packages(lock: &str) -> Result<BTreeSet<(String, String, String)>> {
        let doc: DocumentMut = lock.parse().context("reading Cargo.lock")?;
        let mut packages = BTreeSet::new();
        for package in doc
            .get("package")
            .and_then(|item| item.as_array_of_tables())
            .into_iter()
            .flatten()
        {
            let field = |key| package.get(key).and_then(|item| item.as_str());
            if let Some(source) = field("source") {
                packages.insert((
                    field("name").context("missing lockfile name")?.into(),
                    field("version").context("missing lockfile version")?.into(),
                    source.into(),
                ));
            }
        }
        Ok(packages)
    }
    let before = packages(before)?;
    let after = packages(after)?;
    if let Some((name, version, _)) = before.difference(&after).next() {
        anyhow::bail!(
            "integration would remove or change locked dependency {name} {version}; resolve dependency changes explicitly first"
        );
    }
    Ok(())
}
