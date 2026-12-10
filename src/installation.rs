use anyhow::{Context, Result, ensure};
use toml_edit::{DocumentMut, Item, value};

use crate::{compat, project::Project};

pub const MARKER: &str = ".laravel-mcp.toml";
const UNSUPPORTED: &str =
    "unsupported installation marker .laravel-mcp.toml; review the existing integration manually";

fn fields() -> [(&'static str, &'static str); 3] {
    [
        ("template_revision", compat::template_revision()),
        ("laravel_version", compat::laravel_version()),
        ("rmcp_version", compat::rmcp_version()),
    ]
}

pub fn marker() -> String {
    let mut doc = DocumentMut::new();
    for (key, version) in fields() {
        doc[key] = value(version);
    }
    doc.to_string()
}

/// An unsupported marker is an error, never a signal to initialize over existing source.
pub fn is_installed(project: &Project) -> Result<bool> {
    let Some(content) = project.read(MARKER).context(UNSUPPORTED)? else {
        return Ok(false);
    };
    let doc: DocumentMut = content.parse().context(UNSUPPORTED)?;
    let expected = fields();
    ensure!(
        doc.as_table().len() == expected.len()
            && expected
                .iter()
                .all(|(key, version)| doc.get(key).and_then(Item::as_str) == Some(*version)),
        UNSUPPORTED
    );
    Ok(true)
}
