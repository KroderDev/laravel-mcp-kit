use anyhow::{Context, Result, ensure};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value};

use crate::compat;

pub fn parse(source: &str) -> Result<DocumentMut> {
    source.parse().context("invalid Cargo.toml")
}

pub fn configure(doc: &mut DocumentMut) -> Result<()> {
    let rmcp = format!("={}", compat::rmcp_version());
    let runtime = table(doc, "dependencies")?;
    insert(runtime, "rmcp", &rmcp, false, compat::SERVER)?;
    ensure_dependency(runtime, "tokio-util", "0.7", &["rt"])?;
    ensure_dependency(runtime, "serde", "1", &["derive"])?;
    ensure_dependency(runtime, "tokio", "1", &["macros", "net", "sync", "time"])?;
    // Laravel already installs the subscriber; suppress tracing's default attributes feature.
    if !runtime.contains_key("tracing") {
        insert(runtime, "tracing", "0.1", false, &["std"])?;
    } else {
        ensure_dependency(runtime, "tracing", "0.1", &["std"])?;
    }

    let dev = table(doc, "dev-dependencies")?;
    insert(dev, "rmcp", &rmcp, false, compat::CLIENT)?;
    // Laravel enables reqwest without a TLS provider; the SDK smoke test requires one.
    ensure_dependency(dev, "rustls", "0.23", &["ring"])?;
    Ok(())
}

pub fn validate(doc: &DocumentMut) -> Result<()> {
    for (section, required) in [
        ("dependencies", compat::SERVER),
        ("dev-dependencies", compat::CLIENT),
    ] {
        let dep = doc
            .get(section)
            .and_then(|table| table.get("rmcp"))
            .with_context(|| format!("missing rmcp in [{section}]"))?;
        let entry = dep
            .as_table_like()
            .with_context(|| format!("declare rmcp with explicit features in [{section}]"))?;
        for feature in required {
            ensure!(
                entry
                    .get("features")
                    .and_then(Item::as_array)
                    .is_some_and(|values| values
                        .iter()
                        .any(|value| value.as_str() == Some(feature))),
                "declare rmcp feature `{feature}` in [{section}]"
            );
        }
    }
    Ok(())
}

fn table<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut Table> {
    doc.entry(name)
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()
        .with_context(|| format!("expected [{name}] to be a standard TOML table"))
}

fn insert(
    table: &mut Table,
    name: &str,
    version: &str,
    defaults: bool,
    features: &[&str],
) -> Result<()> {
    ensure!(
        !table.contains_key(name),
        "existing `{name}` declaration; review the integration manually"
    );
    let mut inline = InlineTable::new();
    inline.insert("version", Value::from(version));
    if !defaults {
        inline.insert("default-features", Value::from(false));
    }
    inline.insert(
        "features",
        Value::Array(
            features
                .iter()
                .map(|feature| Value::from(*feature))
                .collect(),
        ),
    );
    table.insert(name, Item::Value(Value::InlineTable(inline)));
    Ok(())
}

fn ensure_dependency(
    table: &mut Table,
    name: &str,
    version: &str,
    features: &[&str],
) -> Result<()> {
    let Some(item) = table.get_mut(name) else {
        return insert(table, name, version, name != "rustls", features);
    };
    // Don't rewrite existing requirements or default feature selections.
    if let Some(requirement) = item.as_value().and_then(Value::as_str) {
        let mut inline = InlineTable::new();
        inline.insert("version", Value::from(requirement));
        if let Some(old) = item.as_value() {
            *inline.decor_mut() = old.decor().clone();
        }
        *item = Item::Value(Value::InlineTable(inline));
    }
    let fields = item
        .as_table_like_mut()
        .with_context(|| format!("expected an explicit dependency for {name}"))?;
    ensure!(
        fields.get("version").and_then(Item::as_str).is_some()
            && !fields.contains_key("package")
            && fields.get("optional").and_then(Item::as_bool) != Some(true),
        "expected a direct non-optional dependency on {name}"
    );
    if !fields.contains_key("features") {
        fields.insert("features", Item::Value(Value::Array(Array::new())));
    }
    let current = fields
        .get_mut("features")
        .and_then(Item::as_array_mut)
        .context("expected feature array")?;
    for feature in features {
        if !current.iter().any(|value| value.as_str() == Some(feature)) {
            current.push(*feature);
        }
    }
    Ok(())
}
