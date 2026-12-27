//! MCP tool schema minification and pruning engine.
//!
//! Compacts verbose JSON schemas declared by Model Context Protocol (MCP) servers
//! by removing redundant human descriptions, formatting whitespace, and non-structural
//! metadata, while strictly preserving tool names, types, required parameters, and enum values.

use serde_json::Value;

/// Options controlling how aggressively MCP tool schemas are minified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaMinifyOptions {
    /// Whether to strip the top-level tool description entirely.
    pub strip_tool_description: bool,
    /// Whether to strip parameter-level descriptions within inputSchema.
    pub strip_property_descriptions: bool,
}

impl Default for SchemaMinifyOptions {
    fn default() -> Self {
        Self {
            strip_tool_description: false,
            strip_property_descriptions: true,
        }
    }
}

impl SchemaMinifyOptions {
    /// Creates options for maximum compaction (strips both tool and parameter descriptions).
    #[must_use]
    pub fn aggressive() -> Self {
        Self {
            strip_tool_description: true,
            strip_property_descriptions: true,
        }
    }
}

/// Minifies an individual MCP tool object in-place according to the given options.
///
/// Typical MCP tool shape:
/// ```json
/// {
///   "name": "tool_name",
///   "description": "Verbose tool description...",
///   "inputSchema": { ... }
/// }
/// ```
pub fn minify_tool_definition(tool: &mut Value, options: &SchemaMinifyOptions) {
    let Some(obj) = tool.as_object_mut() else {
        return;
    };

    // 1. Process top-level tool description
    if options.strip_tool_description {
        obj.remove("description");
    }

    // 2. Process inputSchema if present
    if let Some(schema) = obj.get_mut("inputSchema") {
        minify_schema_node(schema, options, false);
    }
}

/// Recursively minifies a JSON Schema node in-place.
pub fn minify_schema_node(node: &mut Value, options: &SchemaMinifyOptions, is_top_level: bool) {
    match node {
        Value::Object(map) => {
            // Remove non-essential schema metadata
            map.remove("$schema");
            map.remove("title");
            map.remove("examples");
            map.remove("$comment");

            // Process description
            if !is_top_level && options.strip_property_descriptions {
                map.remove("description");
            }

            // Recursively process properties
            if let Some(Value::Object(properties)) = map.get_mut("properties") {
                for prop_val in properties.values_mut() {
                    minify_schema_node(prop_val, options, false);
                }
            }

            // Recursively process array items schema
            if let Some(items) = map.get_mut("items") {
                minify_schema_node(items, options, false);
            }

            // Recursively process anyOf / oneOf / allOf
            for key in ["anyOf", "oneOf", "allOf"] {
                if let Some(Value::Array(variants)) = map.get_mut(key) {
                    for variant in variants.iter_mut() {
                        minify_schema_node(variant, options, false);
                    }
                }
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                minify_schema_node(item, options, false);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use serde_json::json;

    #[test]
    fn test_minify_tool_definition_default() {
        let mut tool = json!({
            "name": "read_file",
            "description": "Read the complete contents of a file. Extra explanation here.",
            "inputSchema": {
                "$schema": "http://json-schema.org/draft-07/schema#",
                "title": "ReadFileArgs",
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "The absolute path to read."
                    },
                    "limit": {
                        "type": "integer",
                        "description": "Maximum lines to read.",
                        "examples": [10, 50]
                    }
                },
                "required": ["path"]
            }
        });

        let options = SchemaMinifyOptions::default();
        minify_tool_definition(&mut tool, &options);

        // Tool description preserved
        assert_eq!(
            tool["description"].as_str().unwrap(),
            "Read the complete contents of a file. Extra explanation here."
        );

        // inputSchema metadata removed
        let schema = &tool["inputSchema"];
        assert!(schema.get("$schema").is_none());
        assert!(schema.get("title").is_none());

        // Parameter descriptions and examples removed
        assert!(schema["properties"]["path"].get("description").is_none());
        assert!(schema["properties"]["limit"].get("description").is_none());
        assert!(schema["properties"]["limit"].get("examples").is_none());

        // Structural requirements preserved
        assert_eq!(schema["type"].as_str().unwrap(), "object");
        assert_eq!(schema["required"][0].as_str().unwrap(), "path");
        assert_eq!(
            schema["properties"]["path"]["type"].as_str().unwrap(),
            "string"
        );
        assert_eq!(
            schema["properties"]["limit"]["type"].as_str().unwrap(),
            "integer"
        );
    }

    #[test]
    fn test_minify_tool_definition_aggressive() {
        let mut tool = json!({
            "name": "write_file",
            "description": "Write entire contents to file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Destination path."
                    }
                }
            }
        });

        let options = SchemaMinifyOptions::aggressive();
        minify_tool_definition(&mut tool, &options);

        // Tool description stripped
        assert!(tool.get("description").is_none());
        assert!(
            tool["inputSchema"]["properties"]["path"]
                .get("description")
                .is_none()
        );
        assert_eq!(
            tool["inputSchema"]["properties"]["path"]["type"]
                .as_str()
                .unwrap(),
            "string"
        );
    }
}
