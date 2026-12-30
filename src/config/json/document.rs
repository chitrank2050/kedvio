//! Bounded JSONC syntax-tree edits that retain unrelated comments and formatting.
use crate::core::error::KedvioError;
use jsonc_parser::{
    ParseOptions,
    cst::{CstInputValue, CstNode, CstObject, CstRootNode},
};
use serde_json::Value;
use std::{collections::HashSet, io::Read, path::Path};

fn invalid() -> KedvioError {
    KedvioError::InvalidConfig(
        "Expected an unambiguous JSON/JSONC object (maximum 1 MiB, depth 64)".into(),
    )
}

/// Parsed editor document; retains its root while any descendant is in use.
pub struct Document(CstRootNode);
impl Document {
    /// Removes only explicitly embedded tool metadata, preserving surrounding JSONC syntax.
    pub fn compact_embedded_tools(&self, aggressive: bool) -> Result<String, KedvioError> {
        let root = self.0.object_value().ok_or_else(invalid)?;
        for section in ["mcpServers", "mcp"] {
            if root.get(section).is_some() && root.object_value(section).is_none() {
                return Err(invalid());
            }
            let Some(servers) = root.object_value(section) else {
                continue;
            };
            for property in servers.properties() {
                let Some(server) = property.value().and_then(|v| v.as_object()) else {
                    return Err(invalid());
                };
                let Some(tools) = server.array_value("tools") else {
                    continue;
                };
                for tool in tools.elements() {
                    let mut desired = tool.to_serde_value().ok_or_else(invalid)?;
                    let options = if aggressive {
                        crate::integrations::schema::SchemaMinifyOptions::aggressive()
                    } else {
                        crate::integrations::schema::SchemaMinifyOptions::default()
                    };
                    crate::integrations::schema::minify_tool_definition(&mut desired, &options);
                    remove_omitted(&tool, &desired)?;
                }
            }
        }
        Ok(self.0.to_string())
    }
    /// Reads bounded text and validates object shape and duplicate decoded keys.
    pub fn read(path: &Path) -> Result<(String, Self), KedvioError> {
        let text = match std::fs::File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
                if bytes.len() > 1024 * 1024 {
                    return Err(invalid());
                }
                String::from_utf8(bytes).map_err(|_| KedvioError::NonUtf8 {
                    path: path.to_path_buf(),
                })?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}\n".into(),
            Err(e) => return Err(e.into()),
        };
        // An empty file holds no settings, the same as a missing one; clients create them so.
        let doc = if text.trim().is_empty() {
            Self::parse("{}\n")?
        } else {
            Self::parse(&text)?
        };
        Ok((text, doc))
    }
    /// Parses JSON with comments/trailing commas, without permissive JSON5 syntax.
    pub fn parse(text: &str) -> Result<Self, KedvioError> {
        let options = ParseOptions {
            allow_comments: true,
            allow_trailing_commas: true,
            allow_loose_object_property_names: false,
            allow_missing_commas: false,
            allow_single_quoted_strings: false,
            allow_hexadecimal_numbers: false,
            allow_unary_plus_numbers: false,
            allow_bare_decimal_point_numbers: false,
            allow_non_finite_numbers: false,
            allow_extended_string_escapes: false,
        };
        let root = CstRootNode::parse(text, &options).map_err(|_| invalid())?;
        let node = root.value().ok_or_else(invalid)?;
        if node.as_object().is_none() {
            return Err(invalid());
        }
        validate(&node, 0)?;
        Ok(Self(root))
    }
    /// Returns one server value, rejecting a non-object server container.
    pub fn get(&self, section: &str, name: &str) -> Result<Option<Value>, KedvioError> {
        let root = self.0.object_value().ok_or_else(invalid)?;
        if root.get(section).is_some() && root.object_value(section).is_none() {
            return Err(invalid());
        }
        Ok(root
            .object_value(section)
            .and_then(|o| o.get(name))
            .and_then(|p| p.value())
            .and_then(|v| v.to_serde_value()))
    }
    /// The whole document as a value, without its comments.
    pub fn value(&self) -> Result<Value, KedvioError> {
        self.0
            .value()
            .and_then(|root| root.to_serde_value())
            .ok_or_else(invalid)
    }
    /// Removes `section` when it holds nothing, and returns the text.
    pub fn without_empty(&self, section: &str) -> Result<String, KedvioError> {
        let root = self.0.object_value().ok_or_else(invalid)?;
        let empty = root
            .object_value(section)
            .is_some_and(|servers| servers.properties().is_empty());
        if let Some(property) = root.get(section).filter(|_| empty) {
            property.remove();
        }
        self.text()
    }
    /// The text to save. One too large to read back is refused before it is written.
    fn text(&self) -> Result<String, KedvioError> {
        let text = self.0.to_string();
        if text.len() > 1024 * 1024 {
            return Err(invalid());
        }
        Ok(text)
    }
    /// Updates or removes exactly one server property, preserving other syntax.
    pub fn edit(
        &self,
        section: &str,
        name: &str,
        value: Option<&Value>,
    ) -> Result<String, KedvioError> {
        self.get(section, name)?;
        let root = self.0.object_value().ok_or_else(invalid)?;
        if value.is_none() && root.get(section).is_none() {
            return Ok(self.0.to_string());
        }
        let servers = root.object_value_or_create(section).ok_or_else(invalid)?;
        match (servers.get(name), value) {
            (Some(prop), Some(value)) => {
                match (prop.value().and_then(|old| old.as_object()), value) {
                    (Some(old), Value::Object(new)) => update(&old, new)?,
                    _ => prop.set_value(input(value)),
                }
            }
            (None, Some(value)) => {
                servers.append(name, input(value));
            }
            (Some(prop), None) => prop.remove(),
            (None, None) => (),
        }
        self.text()
    }
}
/// Changes only the properties that differ, so comments beside the others stay.
fn update(old: &CstObject, new: &serde_json::Map<String, Value>) -> Result<(), KedvioError> {
    for property in old.properties() {
        if !new.contains_key(&property.decoded_name().ok_or_else(invalid)?) {
            property.remove();
        }
    }
    for (name, value) in new {
        match old.get(name) {
            Some(property) => {
                let current = property.value().and_then(|value| value.to_serde_value());
                if current.as_ref() != Some(value) {
                    property.set_value(input(value));
                }
            }
            None => {
                old.append(name, input(value));
            }
        }
    }
    Ok(())
}
fn remove_omitted(node: &CstNode, desired: &Value) -> Result<(), KedvioError> {
    if let (Some(object), Some(values)) = (node.as_object(), desired.as_object()) {
        for property in object.properties() {
            let name = property.decoded_name().ok_or_else(invalid)?;
            if let Some(value) = values.get(&name) {
                remove_omitted(&property.value().ok_or_else(invalid)?, value)?;
            } else {
                property.remove();
            }
        }
    } else if let (Some(array), Some(values)) = (node.as_array(), desired.as_array()) {
        for (child, value) in array.elements().iter().zip(values) {
            remove_omitted(child, value)?;
        }
    }
    Ok(())
}
fn validate(node: &CstNode, depth: usize) -> Result<(), KedvioError> {
    if depth > 64 {
        return Err(invalid());
    }
    if let Some(object) = node.as_object() {
        let mut keys = HashSet::new();
        for prop in object.properties() {
            if !keys.insert(prop.decoded_name().ok_or_else(invalid)?) {
                return Err(invalid());
            }
        }
    }
    for child in node.children_exclude_trivia_and_tokens() {
        validate(&child, depth + 1)?;
    }
    Ok(())
}
fn input(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(v) => CstInputValue::Bool(*v),
        Value::Number(v) => CstInputValue::Number(v.to_string()),
        Value::String(v) => CstInputValue::String(v.clone()),
        Value::Array(v) => CstInputValue::Array(v.iter().map(input).collect()),
        Value::Object(v) => {
            CstInputValue::Object(v.iter().map(|(k, v)| (k.clone(), input(v))).collect())
        }
    }
}

#[cfg(test)]
mod empty_file_tests {
    use super::Document;

    #[test]
    fn an_empty_or_blank_file_reads_as_an_empty_object() -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        for (name, text) in [("empty.json", ""), ("blank.json", " \n\t\n")] {
            let path = temp.path().join(name);
            std::fs::write(&path, text)?;
            let (read, document) = Document::read(&path)?;
            assert_eq!(read, text, "the original text is kept for change detection");
            assert_eq!(document.get("servers", "kedvio")?, None);
        }
        let path = temp.path().join("broken.json");
        std::fs::write(&path, "{")?;
        assert!(Document::read(&path).is_err());
        Ok(())
    }
}
