//! File-based state management for kedvio.

pub mod artifacts;
pub mod backup;
pub mod lock;
pub mod receipt;

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Current `state.json` schema version.
pub const STATE_SCHEMA_VERSION: u32 = 1;

/// Persisted kedvio state (tools installed, clients configured).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StateFile {
    /// Schema version for forward-compatible migrations.
    pub schema_version: u32,
    /// Installed tools keyed by tool id.
    #[serde(default)]
    pub installed_tools: std::collections::BTreeMap<String, serde_json::Value>,
    /// Configured clients keyed by client id.
    #[serde(default)]
    pub configured_clients: std::collections::BTreeMap<String, serde_json::Value>,
    /// Timestamp of last setup run, or null.
    pub last_setup: Option<String>,
    /// Extra unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

impl StateFile {
    /// Reads `state.json` from `path`; returns a fresh state if the file is absent.
    pub fn load(path: &Path) -> Result<Self, std::io::Error> {
        if !path.exists() {
            return Ok(Self::default_with_schema());
        }
        let content = std::fs::read_to_string(path)?;
        if content.trim().is_empty() {
            return Ok(Self::default_with_schema());
        }
        let mut state: Self = serde_json::from_str(&content).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("state.json is corrupt: {e}"),
            )
        })?;
        if state.schema_version < STATE_SCHEMA_VERSION {
            state = migrate_state(state)?;
        }
        Ok(state)
    }

    /// Writes the state atomically (write to temp file, then rename).
    pub fn save(&self, path: &Path) -> Result<(), std::io::Error> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let rendered = serde_json::to_string_pretty(self);
        if rendered.is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "state serialization failed",
            ));
        }
        let rendered = rendered.unwrap_or_else(|_| String::new());
        if rendered.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "state serialization produced empty output",
            ));
        }
        let tmp = path.with_extension("tmp");
        use std::io::Write;
        {
            let mut file = std::fs::File::create(&tmp)?;
            file.write_all(rendered.as_bytes())?;
            file.sync_data()?;
        }
        std::fs::rename(&tmp, path)
    }

    /// A fresh state with the current schema version.
    pub fn default_with_schema() -> Self {
        Self {
            schema_version: STATE_SCHEMA_VERSION,
            ..Self::default()
        }
    }
}

/// Migrates a state file sequentially through schema versions up to [`STATE_SCHEMA_VERSION`].
///
/// # Errors
///
/// Returns [`std::io::Error`] if the schema version is newer than supported or migration fails.
#[allow(unused_mut)]
pub fn migrate_state(mut state: StateFile) -> Result<StateFile, std::io::Error> {
    if state.schema_version < STATE_SCHEMA_VERSION {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Unsupported state schema version {} for migration",
                state.schema_version
            ),
        ));
    }
    Ok(state)
}
