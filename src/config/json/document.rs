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
/// `text` changed to hold `value`, keeping its order and layout. `None` if that can't be done.
pub(crate) fn rewritten(text: &str, value: &Value) -> Option<String> {
    let root = CstRootNode::parse(text, &ParseOptions::default()).ok()?;
    settle(&root.value()?, value);
    let text = root.to_string();
    (serde_json::from_str::<Value>(&text).ok()? == *value).then_some(text)
}

/// Brings `node` closer to `value`. The caller checks the result.
fn settle(node: &CstNode, value: &Value) {
    let differs = |node: &CstNode, value: &Value| node.to_serde_value().as_ref() != Some(value);
    if let (Some(object), Value::Object(new)) = (node.as_object(), value) {
        let mut seen = HashSet::new();
        // Of a name used twice, programs read the last one, so the others are left as they are.
        for property in object.properties().into_iter().rev() {
            let Some(name) = property.decoded_name() else {
                return;
            };
            if !seen.insert(name.clone()) && new.contains_key(&name) {
                continue;
            }
            match (new.get(&name), property.value()) {
                (None, _) => property.remove(),
                (Some(value), Some(old)) if differs(&old, value) => {
                    let nested = (old.as_object().is_some() && value.is_object())
                        || (old.as_array().is_some() && value.is_array());
                    if nested {
                        settle(&old, value);
                    } else {
                        property.set_value(input(value));
                    }
                }
                _ => {}
            }
        }
        for (name, value) in new {
            if object.get(name).is_none() {
                // A sorted object stays sorted, whichever server was added first: agents that
                // cache their prompt need the same order every time.
                let names: Vec<_> = object
                    .properties()
                    .iter()
                    .filter_map(|property| property.decoded_name())
                    .collect();
                let place = if names.is_sorted() {
                    names.partition_point(|other| other < name)
                } else {
                    names.len()
                };
                object.insert(place, name, input(value));
            }
        }
    } else if let (Some(array), Value::Array(new)) = (node.as_array(), value) {
        let mut wanted = new.iter().peekable();
        let old = array.elements();
        let same_length = old.len() == new.len();
        for element in old {
            match wanted.peek() {
                Some(value) if !differs(&element, value) => {
                    wanted.next();
                }
                Some(value) if same_length && value.is_object() => {
                    settle(&element, value);
                    wanted.next();
                }
                _ => element.remove(),
            }
        }
        for value in wanted {
            array.append(input(value));
        }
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
mod rewritten_tests {
    use super::rewritten;
    use serde_json::{Value, json};

    #[test]
    fn only_what_changed_is_written_differently() {
        let text = "{\n  \"z\": 1.10,\n  \"hooks\": {\n    \"Stop\": [\n      {\"b\": 1, \"a\": 2},\n      {\"mine\": true}\n    ]\n  },\n  \"a\": \"x\"\n}\n";
        let change = |edit: &dyn Fn(&mut Value)| {
            let mut value: Value = serde_json::from_str(text).unwrap_or_default();
            edit(&mut value);
            rewritten(text, &value).unwrap_or_default()
        };
        assert_eq!(change(&|_| {}), text);
        assert_eq!(
            change(&|value| value["a"] = json!("y")),
            text.replace("\"x\"", "\"y\"")
        );
        let added = change(&|value| {
            if let Some(stop) = value["hooks"]["Stop"].as_array_mut() {
                stop.push(json!({"ours": 1}));
            }
        });
        assert!(
            added.contains("{\"b\": 1, \"a\": 2},\n      {\"mine\": true}"),
            "{added}"
        );
        let removed: Value = serde_json::from_str(&added).unwrap_or_default();
        assert_eq!(removed["hooks"]["Stop"][2], json!({"ours": 1}));
        assert_eq!(
            rewritten(&added, &serde_json::from_str(text).unwrap_or_default()).as_deref(),
            Some(text)
        );
        let twice = "{\"x\": {\"a\": 1}, \"x\": {\"b\": 2}, \"y\": 1}";
        let mut value: Value = serde_json::from_str(twice).unwrap_or_default();
        value["y"] = json!(2);
        assert_eq!(
            rewritten(twice, &value),
            Some(twice.replace("\"y\": 1", "\"y\": 2"))
        );
        // An entry in the middle goes without moving the others.
        let gone = change(&|value| {
            if let Some(stop) = value["hooks"]["Stop"].as_array_mut() {
                stop.remove(0);
            }
        });
        assert!(gone.contains("[\n      {\"mine\": true}\n    ]"), "{gone}");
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
