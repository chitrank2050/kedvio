//! Scoped MCP document operations over existing JSONC and TOML format-preserving utilities.
use super::json::document::Document as JsonDocument;
use crate::core::error::KedvioError;
use serde_json::Value;
use std::{io::Read, path::Path};
/// Configuration document retaining original syntax for targeted edits.
pub enum Document {
    /// JSON/JSONC editor configuration.
    Json(JsonDocument),
    /// TOML configuration and its complete logical values for ownership comparisons.
    Toml(Box<toml_edit::DocumentMut>, toml::Value),
}
fn invalid() -> KedvioError {
    KedvioError::InvalidConfig("Invalid scoped MCP configuration shape".into())
}
impl Document {
    /// Reads a bounded document in the explicitly selected dialect.
    pub fn read(path: &Path, is_toml: bool) -> Result<(String, Self), KedvioError> {
        if !is_toml {
            return JsonDocument::read(path).map(|(s, d)| (s, Self::Json(d)));
        }
        let mut text = String::new();
        match std::fs::File::open(path) {
            Ok(file) => {
                file.take(1024 * 1024 + 1).read_to_string(&mut text)?;
                if text.len() > 1024 * 1024 {
                    return Err(invalid());
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
        let syntax = text.parse().map_err(|_| invalid())?;
        let values = toml::from_str(&text).map_err(|_| invalid())?;
        Ok((text, Self::Toml(Box::new(syntax), values)))
    }
    /// Returns the complete raw logical server object, rejecting malformed containers.
    pub fn get(&self, section: &str, name: &str) -> Result<Option<Value>, KedvioError> {
        match self {
            Self::Json(doc) => doc.get(section, name),
            Self::Toml(_, value) => {
                let Some(servers) = value.get(section) else {
                    return Ok(None);
                };
                let servers = servers.as_table().ok_or_else(invalid)?;
                servers
                    .get(name)
                    .map(|v| serde_json::to_value(v).map_err(|_| invalid()))
                    .transpose()
            }
        }
    }
    /// Changes one MCP entry using the corresponding shared format-preserving helper.
    pub fn edit(
        &mut self,
        section: &str,
        name: &str,
        value: Option<&Value>,
    ) -> Result<String, KedvioError> {
        self.get(section, name)?;
        match self {
            Self::Json(doc) => doc.edit(section, name, value),
            Self::Toml(doc, _) => {
                if let Some(value) = value {
                    let entry = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
                    super::toml::set_mcp_entry(doc, name, &entry);
                } else {
                    super::toml::remove_mcp_entry(doc, name);
                }
                Ok(doc.to_string())
            }
        }
    }
}
