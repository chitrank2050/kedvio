//! Tool integrations for AI agent clients.
//!
//! Handles installation, configuration, health checks, updates, and removal
//! for managed tools such as Context7, MarkItDown, Serena, etc.

pub mod codebase_memory;
pub mod context7;
pub mod markitdown;
pub mod ponytail;
pub mod rtk;
pub mod schema;
pub mod serena;

pub use codebase_memory::CodebaseMemoryIntegration;
pub use context7::Context7Integration;
pub use markitdown::MarkItDownIntegration;
pub use ponytail::PonytailIntegration;
pub use rtk::RtkIntegration;
pub use schema::{
    MinificationStats, SchemaMinifyOptions, minify_client_config, minify_json_string,
    minify_tool_definition, minify_tools_collection,
};
pub use serena::SerenaIntegration;
