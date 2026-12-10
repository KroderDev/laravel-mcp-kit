use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{compat, installation::Installation, manifest, project::Project, source, templates};

pub fn installed(project: &Project) -> Result<()> {
    Installation::read(project)?.context(
        "integration not initialized; run `cargo laravel-mcp init --dry-run` to preview it",
    )?;
    check(project)
}

pub fn check(project: &Project) -> Result<()> {
    compat::declared(project)?;
    source::bootstrap(project)?;
    for (path, declaration) in source::MODULES {
        source::module(&project.require(path)?, path, declaration, true)?;
    }
    for (path, _) in templates::FILES {
        project.path(path)?.with_context(|| {
            format!("missing integration file {path}; restore or reconcile it manually")
        })?;
    }
    source::command_conflicts(project, true)?;
    let (_, modules) = source::register_tool(&project.require(source::TOOLS)?, None)?;
    source::check_tool_names(project, modules, None)?;
    manifest::validate(&manifest::parse(&project.require("Cargo.toml")?)?)?;
    compat::resolved(&project.metadata(true)?, true)?;
    Ok(())
}

pub fn compile(project: &Project) -> Result<()> {
    run(
        project.cargo().args(["check", "--locked", "--all-targets"]),
        "cargo check --locked --all-targets",
    )
}

pub fn doctor(project: &Project) -> Result<()> {
    let installation = Installation::read(project)?.context(
        "integration not initialized; run `cargo laravel-mcp init --dry-run` to preview it",
    )?;
    println!(
        "Recorded template revision {} (installed by CLI {}; source may be customized)",
        installation.revision, installation.installed_by
    );
    check(project)?;
    println!(
        "OK: resolved Laravel Rust {}, rmcp {}, crate features and module/tool registration",
        compat::laravel_version(),
        compat::rmcp_version()
    );
    compile(project)?;
    run(
        project.cargo().args([
            "run",
            "--locked",
            "--bin",
            &project.binary,
            "--",
            "mcp:serve",
            "--check",
        ]),
        "Laravel mcp:serve --check; inspect your Laravel providers and MCP_* environment settings",
    )?;
    println!("OK: application builds and MCP configuration is valid");
    Ok(())
}

fn run(command: &mut Command, label: &str) -> Result<()> {
    let status = command
        .status()
        .with_context(|| format!("running {label}"))?;
    ensure!(status.success(), "{label} failed ({status})");
    Ok(())
}
