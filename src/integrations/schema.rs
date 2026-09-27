//! MCP tool schema minification and pruning engine.
//!
//! Compacts verbose JSON schemas declared by Model Context Protocol (MCP) servers
//! by removing redundant human descriptions, formatting whitespace, and non-structural
//! metadata, while strictly preserving tool names, types, required parameters, and enum values.

use crate::core::error::KedvioError;
use serde_json::Value;

/// Options controlling how aggressively MCP tool schemas are minified.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemaMinifyOptions {
    /// Whether to strip the top-level tool description entirely.
    pub strip_tool_description: bool,
    /// Whether to strip parameter-level descriptions within inputSchema.
    pub strip_property_descriptions: bool,
    /// Whether to truncate descriptions to their first sentence rather than removing them.
    pub truncate_descriptions: bool,
}

impl Default for SchemaMinifyOptions {
    fn default() -> Self {
        Self {
            strip_tool_description: false,
            strip_property_descriptions: true,
            truncate_descriptions: false,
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
            truncate_descriptions: false,
        }
    }

    /// Creates options that preserve concise first-sentence summaries for tools and properties.
    #[must_use]
    pub fn concise() -> Self {
        Self {
            strip_tool_description: false,
            strip_property_descriptions: false,
            truncate_descriptions: true,
        }
    }
}

/// Statistics describing token and byte reductions achieved by minification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinificationStats {
    /// Byte size of the original schema.
    pub original_bytes: usize,
    /// Byte size of the minified schema.
    pub minified_bytes: usize,
    /// Number of bytes saved.
    pub bytes_saved: usize,
    /// Estimated number of tokens saved (~4 characters per token).
    pub estimated_tokens_saved: usize,
    /// Percentage reduction (0 to 100).
    pub reduction_percentage: u32,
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
    if let Some(desc_val) = obj.get_mut("description") {
        if options.strip_tool_description {
            obj.remove("description");
        } else if options.truncate_descriptions {
            if let Some(desc_str) = desc_val.as_str() {
                let first_sentence = extract_first_sentence(desc_str);
                *desc_val = Value::String(first_sentence);
            }
        }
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
            if let Some(desc_val) = map.get_mut("description") {
                if !is_top_level && options.strip_property_descriptions {
                    map.remove("description");
                } else if options.truncate_descriptions {
                    if let Some(desc_str) = desc_val.as_str() {
                        let first_sentence = extract_first_sentence(desc_str);
                        *desc_val = Value::String(first_sentence);
                    }
                }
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

/// Minifies a collection of MCP tools (either a JSON array or `{ "tools": [...] }`).
pub fn minify_tools_collection(
    collection: &mut Value,
    options: &SchemaMinifyOptions,
) -> Result<MinificationStats, KedvioError> {
    let original_bytes = serde_json::to_vec(&collection)?.len();

    if let Some(arr) = collection.as_array_mut() {
        for tool in arr.iter_mut() {
            minify_tool_definition(tool, options);
        }
    } else if let Some(obj) = collection.as_object_mut() {
        if let Some(Value::Array(tools)) = obj.get_mut("tools") {
            for tool in tools.iter_mut() {
                minify_tool_definition(tool, options);
            }
        }
    }

    let minified_bytes = serde_json::to_vec(&collection)?.len();

    let bytes_saved = original_bytes.saturating_sub(minified_bytes);
    let estimated_tokens_saved = bytes_saved / 4;
    let reduction_percentage = if original_bytes > 0 {
        ((bytes_saved as f64 / original_bytes as f64) * 100.0).round() as u32
    } else {
        0
    };

    Ok(MinificationStats {
        original_bytes,
        minified_bytes,
        bytes_saved,
        estimated_tokens_saved,
        reduction_percentage,
    })
}

/// Minifies client configuration values (e.g. `mcpServers`, `mcp`, or embedded tool definitions).
pub fn minify_client_config(config: &mut Value, options: &SchemaMinifyOptions) {
    minify_tool_definition(config, options);

    let Some(obj) = config.as_object_mut() else {
        return;
    };

    for section in ["mcpServers", "mcp"] {
        if let Some(Value::Object(servers)) = obj.get_mut(section) {
            for server in servers.values_mut() {
                if let Some(Value::Array(tools)) = server.get_mut("tools") {
                    for tool in tools.iter_mut() {
                        minify_tool_definition(tool, options);
                    }
                }
                if server.get("inputSchema").is_some() {
                    minify_tool_definition(server, options);
                }
            }
        }
    }
}

/// Minifies a JSON string containing MCP tool definitions or schemas into a compact string.
pub fn minify_json_string(
    raw_json: &str,
    options: &SchemaMinifyOptions,
) -> Result<(String, MinificationStats), KedvioError> {
    let mut parsed: Value =
        serde_json::from_str(raw_json).map_err(|e| KedvioError::InvalidConfig(e.to_string()))?;

    let original_bytes = raw_json.len();

    if parsed.is_array() {
        minify_tools_collection(&mut parsed, options)?;
    } else {
        minify_client_config(&mut parsed, options);
    }

    let minified_string = serde_json::to_string(&parsed)?;
    let minified_bytes = minified_string.len();

    let bytes_saved = original_bytes.saturating_sub(minified_bytes);
    let estimated_tokens_saved = bytes_saved / 4;
    let reduction_percentage = if original_bytes > 0 {
        ((bytes_saved as f64 / original_bytes as f64) * 100.0).round() as u32
    } else {
        0
    };

    let stats = MinificationStats {
        original_bytes,
        minified_bytes,
        bytes_saved,
        estimated_tokens_saved,
        reduction_percentage,
    };

    Ok((minified_string, stats))
}

/// Helper function to extract the first sentence from a description string.
fn extract_first_sentence(text: &str) -> String {
    let trimmed = text.trim();
    if let Some(period_idx) = trimmed.find(". ") {
        format!("{}.", &trimmed[..period_idx])
    } else if let Some(period_idx) = trimmed.find(".\n") {
        format!("{}.", &trimmed[..period_idx])
    } else {
        trimmed.to_string()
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
    fn test_minify_tool_definition_concise() {
        let mut tool = json!({
            "name": "grep",
            "description": "Search directory using ripgrep. Matches regex patterns across files.\nExtra lines.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": {
                        "type": "string",
                        "description": "The search pattern to find. Can be regex."
                    }
                }
            }
        });

        let options = SchemaMinifyOptions::concise();
        minify_tool_definition(&mut tool, &options);

        assert_eq!(
            tool["description"].as_str().unwrap(),
            "Search directory using ripgrep."
        );
        assert_eq!(
            tool["inputSchema"]["properties"]["query"]["description"]
                .as_str()
                .unwrap(),
            "The search pattern to find."
        );
    }

    #[test]
    fn test_minify_tools_collection_and_stats() {
        let mut tools = json!({
            "tools": [
                {
                    "name": "t1",
                    "description": "Tool one description.",
                    "inputSchema": {
                        "type": "object",
                        "title": "T1Args",
                        "properties": {
                            "p1": {
                                "type": "string",
                                "description": "Param one verbose explanation."
                            }
                        }
                    }
                },
                {
                    "name": "t2",
                    "description": "Tool two description.",
                    "inputSchema": {
                        "type": "object",
                        "title": "T2Args",
                        "properties": {
                            "p2": {
                                "type": "boolean",
                                "description": "Param two verbose explanation."
                            }
                        }
                    }
                }
            ]
        });

        let options = SchemaMinifyOptions::default();
        let stats = minify_tools_collection(&mut tools, &options).unwrap();

        assert!(stats.original_bytes > stats.minified_bytes);
        assert!(stats.bytes_saved > 0);
        assert!(stats.reduction_percentage > 0);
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

    #[test]
    fn test_minify_json_string() {
        let raw = r#"{
            "name": "test_tool",
            "description": "A test tool description.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "count": {
                        "type": "integer",
                        "description": "Count parameter description."
                    }
                }
            }
        }"#;

        let options = SchemaMinifyOptions::default();
        let (minified, stats) = minify_json_string(raw, &options).unwrap();

        assert!(!minified.contains("Count parameter description"));
        assert!(minified.contains("\"name\":\"test_tool\""));
        assert!(stats.bytes_saved > 0);
    }
}
