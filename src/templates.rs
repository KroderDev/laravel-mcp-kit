use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};
use heck::ToSnakeCase;

use crate::project::Project;

pub const MARKER: &str = ".laravel-mcp.toml";
pub const VERSION: &str = "template = \"v1\"\n";

macro_rules! embedded {
    ($($name:literal),+ $(,)?) => {
        &[
            $(($name, include_str!(concat!("../templates/v1/", $name)))),+,
            ("src/mcp/LICENSE-MIT", include_str!("../LICENSE")),
        ]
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
    "tests/mcp_smoke.rs",
    "tests/support/mcp_process.rs",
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
        syn::parse_str::<syn::Ident>(&slug).is_ok() && !["mod", "lib"].contains(&slug.as_str()),
        "`{slug}` is not a usable Rust tool module name"
    );
    Ok(slug)
}

pub fn tool(name: &str) -> String {
    include_str!("../templates/v1/tool.rs.in").replace("__TOOL__", name)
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
    let formatted =
        String::from_utf8(result.stdout).context("rustfmt returned non-UTF-8 source")?;
    Ok(format!(
        "// SPDX-License-Identifier: MIT\n// Laravel MCP Kit template; notice: src/mcp/LICENSE-MIT.\n\n{formatted}"
    ))
}
