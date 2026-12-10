mod compat;
mod diagnostics;
mod installation;
mod manifest;
mod plan;
mod project;
mod resolution;
mod source;
mod templates;

use std::env;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use installation::Installation;
use plan::Plan;
use project::Project;

#[derive(Parser)]
#[command(name = "cargo laravel-mcp", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Scaffold and compile the native MCP integration.
    Init {
        /// Show the complete diff without editing the project or running its build scripts.
        #[arg(long)]
        dry_run: bool,
    },
    /// Check integration, compilation, and application configuration without binding.
    Doctor,
    /// Add source for an MCP component.
    Add {
        #[command(subcommand)]
        component: Component,
    },
}

#[derive(Subcommand)]
enum Component {
    /// Generate and register a native rmcp tool starter.
    Tool { name: String },
}

fn main() -> Result<()> {
    let mut args = env::args_os();
    let executable = args.next().context("missing executable name")?;
    let mut args = args.peekable();
    if args.peek().is_some_and(|arg| arg == "laravel-mcp") {
        args.next();
    }
    let cli = Cli::parse_from(std::iter::once(executable).chain(args));
    let root = Project::locate()?;
    let _lock = plan::lock(&root)?;
    plan::require_clean(&root)?;
    let project = Project::discover(root)?;
    match cli.command {
        Command::Init { dry_run } => init(&project, dry_run),
        Command::Doctor => diagnostics::doctor(&project),
        Command::Add {
            component: Component::Tool { name },
        } => add_tool(&project, &name),
    }
}

fn init(project: &Project, dry_run: bool) -> Result<()> {
    if Installation::read(project)?.is_some() {
        diagnostics::check(project)?;
        println!(
            "MCP is already initialized. No changes; existing source retained. Run `cargo laravel-mcp doctor` for verification."
        );
        return Ok(());
    }
    compat::declared(project)?;
    source::bootstrap(project)?;
    source::command_conflicts(project, false)?;
    for path in [
        "src/config/mcp/mod.rs",
        "src/console/mcp/mod.rs",
        "src/mcp.rs",
    ] {
        ensure!(
            project.path(path)?.is_none(),
            "existing implementation at {path}; no changes made"
        );
    }
    let mut changes = Plan::default();
    for (path, declaration) in source::MODULES {
        let original = project.require(path)?;
        let updated = source::module(&original, path, declaration, false)?;
        changes.add(path, Some(original), updated)?;
    }
    for &(path, source) in templates::FILES {
        ensure!(
            project.path(path)?.is_none(),
            "existing implementation at {path}; no changes made"
        );
        let content = if path.ends_with(".rs") {
            templates::format(project, &source.replace("__APP_BIN__", &project.binary))?
        } else {
            source.to_owned()
        };
        changes.add(path, None, content)?;
    }

    let original = project.require("Cargo.toml")?;
    let mut doc = manifest::parse(&original)?;
    for key in ["patch", "replace", "workspace"] {
        ensure!(
            doc.get(key).is_none(),
            "[{key}] is not supported for initialization; integrate manually"
        );
    }
    ensure!(
        !project
            .package
            .dependencies
            .iter()
            .any(|dep| dep.name == "rmcp" || dep.rename.as_deref() == Some("rmcp")),
        "existing rmcp dependency; review the integration manually"
    );
    manifest::configure(&mut doc)?;
    let updated = doc.to_string();
    let lock = project.read("Cargo.lock")?;
    let sandbox = resolution::Sandbox::new(project)?;
    let (baseline, baseline_lock) = match &lock {
        Some(lock) => (project.metadata(true)?, lock.clone()),
        None => sandbox.resolve(&original, None)?,
    };
    compat::resolved(&baseline, false)?;
    let (resolved, new_lock) = sandbox.resolve(&updated, Some(&baseline_lock))?;
    compat::resolved(&resolved, true)?;
    compat::locked_versions_preserved(&baseline_lock, &new_lock)?;
    changes.add("Cargo.toml", Some(original), updated)?;
    changes.add("Cargo.lock", lock, new_lock)?;
    changes.add(installation::MARKER, None, Installation::marker())?;
    println!(
        "Laravel Rust {} + rmcp {} (template {})",
        compat::laravel_version(),
        compat::rmcp_version(),
        compat::template_revision()
    );
    changes.print(dry_run);
    if dry_run {
        println!("Dry run: no scaffold files changed.");
        return Ok(());
    }
    changes.apply(project, || {
        diagnostics::installed(project)?;
        diagnostics::compile(project)
    })?;
    println!(
        "MCP initialized. Run `cargo run --bin {} -- mcp:serve` and connect to http://127.0.0.1:8081/mcp.",
        project.binary
    );
    println!("Run `cargo test --test mcp_smoke` for the SDK smoke test.");
    Ok(())
}

fn add_tool(project: &Project, name: &str) -> Result<()> {
    let name = templates::tool_name(name)?;
    diagnostics::installed(project)
        .context("run `cargo laravel-mcp doctor` for integration diagnostics")?;
    let original = project.require(source::TOOLS)?;
    let (updated, modules) = source::register_tool(&original, Some(&name))?;
    source::check_tool_names(project, modules, Some(&name))?;
    let path = format!("src/mcp/tools/{name}.rs");
    let alternative = format!("src/mcp/tools/{name}/mod.rs");
    ensure!(
        project.path(&path)?.is_none() && project.path(&alternative)?.is_none(),
        "existing tool implementation for {name}; no changes made"
    );
    let mut changes = Plan::default();
    changes.add(
        &path,
        None,
        templates::format(project, &templates::tool(&name))?,
    )?;
    changes.add(source::TOOLS, Some(original), updated)?;
    changes.print(false);
    changes.apply(project, || diagnostics::compile(project))?;
    println!("Registered `{name}`. Edit {path} to implement it.");
    Ok(())
}
