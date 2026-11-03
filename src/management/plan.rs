//! Core-generated review plans bind exact intent, engine and configuration state.

use super::{
    error::Error,
    storage::{Store, random_id},
};
use crate::core::{error::KedvioError, paths::KedvioPaths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Supported optimizer configuration target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum ManagedClient {
    /// Claude Code Bash output hook.
    Claude,
    /// Codex managed guidance.
    Codex,
    /// OpenCode output plugin.
    Opencode,
}
impl ManagedClient {
    /// Stable adapter identifier.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Opencode => "opencode",
        }
    }
}

/// Reviewed operation request, never arbitrary file writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ManagementRequest {
    /// Configure a supported optimizer mechanism.
    EnableOptimizer {
        /// Explicit target client.
        client: ManagedClient,
    },
    /// Remove only a selected verified owned mechanism.
    DisableOptimizer {
        /// Explicit target client.
        client: ManagedClient,
    },
}
impl ManagementRequest {
    pub(super) fn client(&self) -> ManagedClient {
        match self {
            Self::EnableOptimizer { client } | Self::DisableOptimizer { client } => *client,
        }
    }
}

/// Sanitized description of one proposed effect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    /// Exact configuration or receipt path affected.
    pub path: PathBuf,
    /// Effect description without existing configuration values.
    pub change: String,
    /// Whether this effect requires network access.
    pub network: bool,
}

/// Reviewable public plan; only its opaque ID is accepted by apply.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanPreview {
    /// Management schema version.
    pub schema: u32,
    /// Opaque core-owned plan identifier.
    pub id: String,
    /// Unix expiry time; plans expire after fifteen minutes.
    pub expires_at: u64,
    /// Explicit selected state root.
    pub root: PathBuf,
    /// Exact requested action and target, with no configuration values.
    pub request: ManagementRequest,
    /// Exact executable whose effects were reviewed.
    pub executable: PathBuf,
    /// Sanitized proposed effects.
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Fingerprint {
    pub root: bool,
    pub path: PathBuf,
    pub sha256: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    pub schema: u32,
    pub id: String,
    pub request: ManagementRequest,
    pub home: PathBuf,
    pub root: PathBuf,
    pub engine: PathBuf,
    pub engine_sha256: String,
    pub issued: u64,
    pub expires: u64,
    pub fingerprints: Vec<Fingerprint>,
}

/// Plans one change without modifying client configuration or enabling collection.
///
/// # Errors
/// Rejects unsafe paths, unsupported/drifted mechanisms and private-state failures.
pub fn plan(
    paths: &KedvioPaths,
    home: &Path,
    request: ManagementRequest,
) -> Result<PlanPreview, KedvioError> {
    plan_inner(paths, home, request).map_err(Into::into)
}
fn plan_inner(
    paths: &KedvioPaths,
    home: &Path,
    request: ManagementRequest,
) -> Result<PlanPreview, Error> {
    let store = Store::open(paths)?;
    let _lock = store.lock()?;
    let home = home.canonicalize().map_err(|_| Error::UnsafePath)?;
    let report = super::inspect::inspect(paths, &home).map_err(|_| Error::Storage)?;
    let selected = report
        .integrations
        .iter()
        .find(|i| i.client == request.client().id())
        .ok_or(Error::Unsupported)?;
    if selected.status == super::models::ConfigurationStatus::Unavailable
        || (selected.status == super::models::ConfigurationStatus::Drifted
            && !selected.reconfigurable)
    {
        return Err(Error::StalePlan);
    }
    let engine = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|_| Error::Storage)?;
    let now = now()?;
    let record = Record {
        schema: 1,
        id: random_id()?,
        request,
        home,
        root: paths.root.canonicalize().map_err(|_| Error::UnsafePath)?,
        engine_sha256: engine_hash(&engine)?,
        engine,
        issued: now,
        expires: now + 900,
        fingerprints: vec![],
    };
    let mut record = record;
    record.fingerprints = fingerprints(paths, &record.home, record.request.client())?;
    let change = match record.request {
        ManagementRequest::EnableOptimizer { .. } => {
            "Enable the selected managed mechanism; preserve unrelated configuration and collection consent"
        }
        ManagementRequest::DisableOptimizer { .. } => {
            "Remove only the selected verified owned mechanism; retain shared enablement while other mechanisms remain"
        }
    };
    let effects = targets(record.request.client())
        .into_iter()
        .map(|(root, path)| Effect {
            path: if root {
                paths.root.join(path)
            } else {
                record.home.join(path)
            },
            change: change.into(),
            network: false,
        })
        .collect();
    store.write("plans", &record.id, &record)?;
    Ok(PlanPreview {
        schema: 1,
        id: record.id,
        expires_at: record.expires,
        root: paths.root.clone(),
        request: record.request,
        executable: record.engine,
        effects,
    })
}

pub(super) fn fingerprints(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
) -> Result<Vec<Fingerprint>, Error> {
    let mut all = vec![(true, PathBuf::from("optimizer.enabled"))];
    for candidate in [
        ManagedClient::Claude,
        ManagedClient::Codex,
        ManagedClient::Opencode,
    ] {
        all.extend(
            targets(candidate)
                .into_iter()
                .filter(|(_, path)| path != Path::new("optimizer.enabled")),
        );
    }
    let _ = client;
    all.into_iter()
        .map(|(root, path)| {
            let bytes = super::read::bounded(if root { &paths.root } else { home }, &path)
                .map_err(|_| Error::UnsafePath)?;
            Ok(Fingerprint {
                root,
                path,
                sha256: bytes.map(|b| hex::encode(Sha256::digest(b))),
            })
        })
        .collect()
}

fn targets(client: ManagedClient) -> Vec<(bool, PathBuf)> {
    let mut targets = vec![(true, PathBuf::from("optimizer.enabled"))];
    let (file, receipt) = match client {
        ManagedClient::Codex => (".codex/AGENTS.md", None),
        ManagedClient::Claude => (
            ".claude/settings.json",
            Some("claude_code_hook_kedvio-output-optimizer.json"),
        ),
        ManagedClient::Opencode => (
            ".config/opencode/plugins/kedvio-output-optimizer.js",
            Some("opencode_plugin_kedvio-output-optimizer.json"),
        ),
    };
    targets.push((false, PathBuf::from(file)));
    if let Some(receipt) = receipt {
        targets.push((true, PathBuf::from("receipts").join(receipt)));
    }
    targets
}

pub(super) fn engine_hash(path: &Path) -> Result<String, Error> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|_| Error::Storage)?;
    if file.metadata().map_err(|_| Error::Storage)?.len() > 256 * 1024 * 1024 {
        return Err(Error::Storage);
    }
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 8192];
    loop {
        let n = file.read(&mut buffer).map_err(|_| Error::Storage)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}
pub(super) fn now() -> Result<u64, Error> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| Error::Storage)
}
