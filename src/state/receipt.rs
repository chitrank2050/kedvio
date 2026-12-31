//! Install receipts: the ledger of client config changes kedvio made.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Current receipt schema version.
pub const RECEIPT_SCHEMA_VERSION: u32 = 1;

/// Configuration change kedvio applied to a single client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientChange {
    /// Integration type (e.g. `mcp`, `hook_and_instructions`).
    pub entry_type: String,
    /// Name/key of the entry within the client config.
    pub entry_name: String,
    /// Exact content kedvio wrote; compared against live config to detect user edits.
    pub entry_content: serde_json::Value,
}

/// Ledger entry recording one tool install and every config change it made.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    /// Receipt schema version.
    pub schema_version: u32,
    /// Tool identifier (catalog id).
    pub tool: String,
    /// Exact installed version.
    pub version: String,
    /// Downloaded artifact SHA-256 (`sha256:<hex>`) or an explicitly labelled source identity.
    pub checksum: String,
    /// ISO-8601 UTC timestamp of install.
    pub installed_at: String,
    /// Relative paths under the kedvio root that were created.
    pub paths: Vec<PathBuf>,
    /// Client config changes keyed by client id.
    pub clients: BTreeMap<String, ClientChange>,
    /// Extra unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Receipt {
    /// Serializes the receipt to a path under the receipts directory.
    pub fn save(&self, receipts_dir: &Path) -> Result<PathBuf, std::io::Error> {
        std::fs::create_dir_all(receipts_dir)?;
        let path = receipts_dir.join(receipt_file_name(&self.tool, &self.version));
        let rendered = serde_json::to_string_pretty(self);
        if rendered.is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "receipt serialization failed",
            ));
        }
        let rendered = rendered.unwrap_or_else(|_| String::new());
        if rendered.is_empty() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "receipt serialization produced empty output",
            ));
        }
        crate::config::atomic_write(&path, rendered.as_bytes())?;
        Ok(path)
    }

    /// Loads the receipt for a tool/version from the receipts directory.
    pub fn load(receipts_dir: &Path, tool: &str, version: &str) -> Result<Self, std::io::Error> {
        let path = receipts_dir.join(receipt_file_name(tool, version));
        if !path.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no receipt for {tool}@{version}"),
            ));
        }
        let content = std::fs::read_to_string(&path)?;
        let mut receipt: Self = serde_json::from_str(&content).map_err(|e| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{} is damaged: {e}", path.display()),
            )
        })?;
        if receipt.schema_version < RECEIPT_SCHEMA_VERSION {
            receipt = migrate_receipt(receipt)?;
        }
        Ok(receipt)
    }

    /// The receipt files of `tool`, whatever its version.
    fn files(receipts_dir: &Path, tool: &str) -> impl Iterator<Item = PathBuf> {
        std::fs::read_dir(receipts_dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(move |entry| {
                let name = entry.file_name();
                name.to_string_lossy()
                    .strip_prefix(tool)
                    .is_some_and(|rest| rest.starts_with('-') && rest.ends_with(".json"))
            })
            .map(|entry| entry.path())
    }

    /// Every receipt of `tool`, whatever its version, with `None` for one that cannot be read.
    pub(crate) fn all(receipts_dir: &Path, tool: &str) -> Vec<Option<Self>> {
        Self::files(receipts_dir, tool)
            .map(|path| serde_json::from_slice(&std::fs::read(path).ok()?).ok())
            .collect()
    }

    /// Removes every version's receipt of `tool`, readable or not.
    pub(crate) fn remove_all(receipts_dir: &Path, tool: &str) -> std::io::Result<()> {
        Self::files(receipts_dir, tool).try_for_each(std::fs::remove_file)
    }

    /// Whether this receipt records a change to `client`.
    pub(crate) fn has_client(&self, client: &str) -> bool {
        self.clients
            .keys()
            .any(|recorded| crate::clients::matches_client(recorded, client))
    }

    /// Drops `client` from every version's receipt of `tool`, once what they record there is
    /// gone. A later uninstall would otherwise take what the user adds since for Kedvio's.
    pub(crate) fn forget_client(
        receipts_dir: &Path,
        tool: &str,
        client: &str,
    ) -> Result<(), std::io::Error> {
        for path in Self::files(receipts_dir, tool) {
            // A damaged receipt proves nothing, so nothing is removed because of it.
            let Ok(mut receipt) = serde_json::from_slice::<Self>(&std::fs::read(&path)?) else {
                continue;
            };
            if receipt.has_client(client) {
                receipt
                    .clients
                    .retain(|recorded, _| !crate::clients::matches_client(recorded, client));
                crate::config::atomic_write(&path, &serde_json::to_vec_pretty(&receipt)?)?;
            }
        }
        Ok(())
    }

    /// Deletes the receipt (used after successful uninstall).
    pub fn remove(receipts_dir: &Path, tool: &str, version: &str) -> Result<(), std::io::Error> {
        let path = receipts_dir.join(receipt_file_name(tool, version));
        match path.exists() {
            true => std::fs::remove_file(path),
            false => Ok(()),
        }
    }
}

fn sanitize_component(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Migrates a receipt sequentially through schema versions up to [`RECEIPT_SCHEMA_VERSION`].
///
/// # Errors
///
/// Returns [`std::io::Error`] if the schema version is newer than supported or migration fails.
pub fn migrate_receipt(receipt: Receipt) -> Result<Receipt, std::io::Error> {
    if receipt.schema_version < RECEIPT_SCHEMA_VERSION {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Unsupported receipt schema version {} for migration",
                receipt.schema_version
            ),
        ));
    }
    Ok(receipt)
}

/// Canonical ledger filename shared with bounded inspection and reviewed lifecycle.
pub(crate) fn receipt_file_name(tool: &str, version: &str) -> String {
    format!("{}-{}.json", tool, sanitize_component(version))
}
