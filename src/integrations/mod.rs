//! Tool integrations for AI agent clients.
//!
//! Handles installation, configuration, health checks, updates, and removal
//! for managed tools such as Context7, MarkItDown, Serena, etc.

pub mod context7;
pub mod markitdown;
pub mod serena;

pub use context7::Context7Integration;
pub use markitdown::MarkItDownIntegration;
pub use serena::SerenaIntegration;
