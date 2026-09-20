//! Static tool catalog: pinned versions, checksums, and install strategies.
//!
//! The catalog is embedded in the binary at compile time via `include_str!` so
//! kedvio works fully offline after the first install.

pub mod schema;

use std::collections::BTreeMap;

use serde_json::{Map, Value};
use thiserror::Error;

pub use schema::{
    Catalog, McpEntry, NativeOptions, NodeOptions, PluginOptions, PythonOptions, ToolEntry,
    ToolKind,
};

/// The embedded catalog source (parsed on demand by [`load_catalog`]).
pub const CATALOG_SOURCE: &str = include_str!("../../assets/catalog.toml");

/// Schema version supported by this binary.
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// Errors that can occur while loading or validating the catalog.
#[derive(Error, Debug)]
pub enum CatalogError {
    /// The catalog TOML failed to parse.
    #[error("Failed to parse catalog: {0}")]
    Parse(String),
    /// The catalog's `schema_version` is not supported.
    #[error("Unsupported schema version: {0}")]
    UnsupportedSchemaVersion(u32),
}

/// Loads and validates the embedded catalog.
pub fn load_catalog() -> Result<Catalog, CatalogError> {
    let doc: Value =
        toml::from_str(CATALOG_SOURCE).map_err(|e| CatalogError::Parse(e.to_string()))?;
    let obj = doc
        .as_object()
        .ok_or_else(|| CatalogError::Parse("catalog root must be a table".to_string()))?;

    let meta: schema::Meta = serde_json::from_value(
        obj.get("meta")
            .cloned()
            .ok_or_else(|| CatalogError::Parse("catalog is missing [meta]".to_string()))?,
    )
    .map_err(|e| CatalogError::Parse(e.to_string()))?;

    if meta.schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(CatalogError::UnsupportedSchemaVersion(meta.schema_version));
    }

    let tools_raw = obj
        .get("tools")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| CatalogError::Parse("catalog is missing [tools]".to_string()))?;

    let mut tools = BTreeMap::new();
    for (id, raw) in &tools_raw {
        let entry = parse_tool_entry(raw).map_err(|e| CatalogError::Parse(format!("{id}: {e}")))?;
        tools.insert(id.clone(), entry);
    }

    Ok(Catalog { meta, tools })
}

/// Parses a single tool entry from its raw JSON value.
///
/// The flat TOML table is normalized: type-specific fields (e.g. `isolated`,
/// `npm_package`) are grouped into the typed option structs on [`ToolEntry`].
pub fn parse_tool_entry(raw: &Value) -> Result<ToolEntry, String> {
    let obj = raw
        .as_object()
        .ok_or_else(|| "tool entry must be a table".to_string())?;
    let kind_raw = obj.get("type").cloned().unwrap_or(Value::Null);
    let kind: ToolKind =
        serde_json::from_value(kind_raw).map_err(|e| format!("invalid type: {e}"))?;

    let mut norm = obj.clone();

    if !norm.contains_key("id") {
        if let Some(id) = raw.get("id").and_then(Value::as_str) {
            norm.insert("id".to_string(), Value::String(id.to_string()));
        } else {
            norm.insert("id".to_string(), Value::String(String::new()));
        }
    }

    normalize_options(&mut norm, kind);

    serde_json::from_value(Value::Object(norm)).map_err(|e| e.to_string())
}

/// Groups type-specific fields into their option sub-structs in `entry`.
fn normalize_options(entry: &mut Map<String, Value>, kind: ToolKind) {
    match kind {
        ToolKind::Python => {
            let grouped = group(entry, &["isolated", "pip_package"]);
            entry.insert("python".to_string(), grouped);
        }
        ToolKind::Node => {
            let grouped = group(entry, &["npm_package"]);
            entry.insert("node".to_string(), grouped);
        }
        ToolKind::Native => {
            if let Some(cache_env_var) = entry.remove("cache_env_var") {
                entry.insert(
                    "native".to_string(),
                    Value::Object({
                        let mut m = Map::new();
                        if cache_env_var != Value::Null {
                            m.insert("cache_env_var".to_string(), cache_env_var);
                        }
                        m
                    }),
                );
            }
        }
        ToolKind::Plugin => {
            let grouped = group(entry, &["marketplace", "marketplace_name", "plugin_ref"]);
            entry.insert("plugin".to_string(), grouped);
        }
    }
}

/// Pulls the given keys out of `entry` into a fresh object value.
fn group(entry: &mut Map<String, Value>, keys: &[&str]) -> Value {
    let mut m = Map::new();
    for k in keys {
        if let Some(v) = entry.remove(*k) {
            m.insert((*k).to_string(), v);
        }
    }
    Value::Object(m)
}
