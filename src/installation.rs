use anyhow::{Context, Result, ensure};
use cargo_metadata::semver::Version;
use toml_edit::{DocumentMut, Item, value};

use crate::{compat, project::Project};

pub const MARKER: &str = ".laravel-mcp.toml";
const SCHEMA: i64 = 1;

pub struct Installation {
    pub revision: String,
    pub installed_by: String,
}

impl Installation {
    pub fn marker() -> String {
        let mut doc = DocumentMut::new();
        doc["schema_version"] = value(SCHEMA);
        doc["template_revision"] = value(compat::template_revision());
        doc["installed_by"] = value(env!("CARGO_PKG_VERSION"));
        doc["laravel_version"] = value(compat::laravel_version());
        doc["rmcp_version"] = value(compat::rmcp_version());
        doc.to_string()
    }

    pub fn read(project: &Project) -> Result<Option<Self>> {
        let Some(content) = project.read(MARKER)? else {
            return Ok(None);
        };
        let doc: DocumentMut = content
            .parse()
            .with_context(|| format!("invalid {MARKER}; review it against version control"))?;
        if !doc.contains_key("schema_version") {
            ensure!(
                doc.get("template").and_then(Item::as_str) != Some("v1"),
                "ambiguous legacy template `v1` in {MARKER}; multiple development revisions used that marker. Review the source and dependencies manually or initialize a clean scaffold; do not replace the marker alone"
            );
        }
        let schema = doc
            .get("schema_version")
            .and_then(Item::as_integer)
            .with_context(|| format!("missing or invalid integer schema_version in {MARKER}; review the marker against version control"))?;
        ensure!(
            schema == SCHEMA,
            "unsupported installation schema {schema} in {MARKER} (this CLI supports {SCHEMA}); use a CLI that supports schema {schema}"
        );
        let field = |key| {
            doc.get(key)
                .and_then(Item::as_str)
                .with_context(|| format!("missing or invalid {key} in {MARKER}"))
        };
        let revision = field("template_revision")?;
        ensure!(
            revision == compat::template_revision(),
            "unsupported template revision `{revision}` in {MARKER}; this CLI supports `{}`. Use a matching CLI or reconcile the integration manually",
            compat::template_revision()
        );
        let installed_by = field("installed_by")?;
        Version::parse(installed_by)
            .with_context(|| format!("invalid installed_by version in {MARKER}"))?;
        for (key, expected) in [
            ("laravel_version", compat::laravel_version()),
            ("rmcp_version", compat::rmcp_version()),
        ] {
            let recorded = field(key)?;
            ensure!(
                recorded == expected,
                "template `{revision}` records {key} = `{recorded}` in {MARKER}; the tested baseline is `{expected}`. Review installation provenance before changing the marker"
            );
        }
        Ok(Some(Self {
            revision: revision.to_owned(),
            installed_by: installed_by.to_owned(),
        }))
    }
}
