//! Bounded JSONC syntax-tree edits that retain unrelated comments and formatting.
use crate::core::error::KedvioError;
use jsonc_parser::{
    ParseOptions,
    cst::{CstInputValue, CstNode, CstRootNode},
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
    /// Reads bounded text and validates object shape and duplicate decoded keys.
    pub fn read(path: &Path) -> Result<(String, Self), KedvioError> {
        let text = match std::fs::File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
                if bytes.len() > 1024 * 1024 {
                    return Err(invalid());
                }
                String::from_utf8(bytes).map_err(|_| invalid())?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => "{}\n".into(),
            Err(e) => return Err(e.into()),
        };
        let doc = Self::parse(&text)?;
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
            (Some(prop), Some(value)) => prop.set_value(input(value)),
            (None, Some(value)) => {
                servers.append(name, input(value));
            }
            (Some(prop), None) => prop.remove(),
            (None, None) => (),
        }
        Ok(self.0.to_string())
    }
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
