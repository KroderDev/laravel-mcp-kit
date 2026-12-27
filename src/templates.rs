use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};
use heck::ToSnakeCase;

use crate::project::Project;

macro_rules! embedded {
    ($($name:literal),+ $(,)?) => {
        &[$(($name, include_str!(concat!("../templates/", $name)))),+]
    };
}

pub const FILES: &[(&str, &str)] = embedded![
    "src/config/mcp.rs",
    "src/console/mcp.rs",
    "src/mcp/mod.rs",
    "src/mcp/auth.rs",
    "src/mcp/context.rs",
    "src/mcp/error.rs",
    "src/mcp/runtime.rs",
    "src/mcp/server.rs",
    "src/mcp/tools/mod.rs",
    "src/mcp/tools/example.rs",
];

pub fn tool_name(name: &str) -> Result<String> {
    ensure!(
        name.len() <= 64
            && name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        "use an ASCII Rust-style tool name such as GetProfile (1–64 characters)"
    );
    let slug = name.to_snake_case();
    ensure!(
        slug.len() <= 64,
        "tool name `{slug}` exceeds 64 characters after normalization to snake_case"
    );
    // syn accepts `gen` for older editions, but our generated modules use Rust 2024.
    ensure!(
        syn::parse_str::<syn::Ident>(&slug).is_ok()
            && !["gen", "mod", "lib"].contains(&slug.as_str()),
        "`{slug}` is not a usable Rust tool module name"
    );
    Ok(slug)
}

pub fn tool(name: &str) -> String {
    include_str!("../templates/tool.rs.in").replace("__TOOL__", name)
}

pub fn format(project: &Project, source: &str) -> Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .current_dir(&project.root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("running rustfmt; install the rustfmt component for this toolchain")?;
    child
        .stdin
        .take()
        .context("opening rustfmt stdin")?
        .write_all(source.as_bytes())?;
    let result = child.wait_with_output()?;
    ensure!(result.status.success(), "rustfmt failed: {}", result.status);
    String::from_utf8(result.stdout).context("rustfmt returned non-UTF-8 source")
}
