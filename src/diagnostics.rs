use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::{compat, project::Project, source};

pub fn require_integration(project: &Project) -> Result<()> {
    ensure!(
        source::integration_present(project)?,
        "no rmcp dependency or `mcp:serve` registration found; use `cargo laravel-mcp init --dry-run` to check whether initialization is safe"
    );
    Ok(())
}

pub fn check(project: &Project, rmcp_features: &[&str]) -> Result<()> {
    let metadata = project.locked_metadata()?;
    let laravel = compat::dependency(&metadata, "laravel-rust", &[])?;
    let rmcp = compat::dependency(&metadata, "rmcp", rmcp_features)?;
    println!(
        "OK: resolved Laravel Rust {}, rmcp {}",
        laravel.version, rmcp.version
    );
    Ok(())
}

pub fn compile(project: &Project) -> Result<()> {
    // Check production targets without dev-only feature unification as well as app tests.
    run(
        project
            .cargo()
            .args(["check", "--locked", "--lib", "--bin", &project.binary]),
        "cargo check --locked --lib --bin",
    )?;
    run(
        project.cargo().args(["check", "--locked", "--all-targets"]),
        "cargo check --locked --all-targets",
    )
}

pub fn doctor(project: &Project) -> Result<()> {
    require_integration(project)?;
    check(project, compat::HTTP_SERVER)?;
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
