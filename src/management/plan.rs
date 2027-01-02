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

/// Supported client target for reviewed configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum ManagedClient {
    /// Claude Code Bash output hook.
    Claude,
    /// Codex managed guidance.
    Codex,
    /// OpenCode output plugin.
    Opencode,
    /// VS Code scoped MCP.
    Vscode,
    /// Antigravity scoped MCP.
    Antigravity,
}
impl ManagedClient {
    /// Stable adapter identifier.
    pub fn id(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Opencode => "opencode",
            Self::Vscode => "vscode",
            Self::Antigravity => "antigravity",
        }
    }
}

/// Explicit ledger selected for a reviewed reset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementTarget {
    /// Kedvio output reduction observations.
    Output,
    /// Claude's independently consented transcript observations.
    Claude,
    /// Codex's independently consented transcript observations.
    Codex,
}

/// Reviewed operation request, never arbitrary file writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ManagementRequest {
    /// Apply selected generated rules; arbitrary replacement text is not accepted.
    ApplyLearnedRules {
        /// Authenticated core-generated preview.
        snapshot_id: String,
        /// Explicit selected generated IDs.
        rule_ids: Vec<String>,
    },
    /// Remove only reviewed artifact candidates from the active store, retaining a backup.
    PruneArtifacts {
        /// Explicit maximum age in days; zero selects all current artifacts.
        days: u64,
        /// Explicit active-store quota in MiB.
        max_mb: u64,
    },
    /// Enable one provider with an explicit source and history choice.
    EnableTranscriptAccounting {
        /// Explicit provider.
        client: crate::metrics::transcripts::Client,
        /// User-selected transcript directory.
        source_root: PathBuf,
        /// Include existing history or baseline it.
        history: crate::metrics::transcripts::History,
    },
    /// Disable ingestion while preserving aggregate observations.
    DisableTranscriptAccounting {
        /// Explicit provider.
        client: crate::metrics::transcripts::Client,
    },
    /// Ingest one bounded slice after separate consent.
    RefreshTranscriptAccounting {
        /// Explicit provider.
        client: crate::metrics::transcripts::Client,
        /// Previously consented source directory.
        source_root: PathBuf,
    },
    /// Reset counts while preserving consent and source logs.
    ResetMeasurements {
        /// Independent ledger selection.
        target: MeasurementTarget,
        /// Separately requested external RTK history reset.
        include_rtk: bool,
    },
    /// Prune only output observations before an explicit UTC cutoff.
    PruneMeasurements {
        /// RFC 3339 or Unix-second cutoff.
        before: String,
    },

    /// Change only explicit local output measurement consent.
    SetOutputRecording {
        /// Whether future output events may be recorded.
        enabled: bool,
    },
    /// Remove only owned integrations for explicit clients while retaining core and data.
    RemoveAllManaged {
        /// Explicit clients; native plugins require separate executable-bound removal first.
        clients: Vec<ManagedClient>,
    },
    /// Install one catalog tool for explicit clients.
    InstallTool {
        /// Exact embedded catalog identifier.
        tool_id: String,
        /// Explicit affected clients; empty or duplicate selections are rejected.
        clients: Vec<ManagedClient>,
        /// Trusted native client executable when plugin lifecycle requires it.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Update all eligible owned tools to embedded catalogue pins.
    UpdateAll,
    /// Update one owned tool to its embedded catalog version.
    UpdateTool {
        /// Exact embedded catalog identifier.
        tool_id: String,
        /// Explicit affected clients; empty or duplicate selections are rejected.
        clients: Vec<ManagedClient>,
        /// Trusted native client executable when plugin lifecycle requires it.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Reinstall and reconfigure one owned catalog tool.
    RepairTool {
        /// Exact embedded catalog identifier.
        tool_id: String,
        /// Explicit affected clients; empty or duplicate selections are rejected.
        clients: Vec<ManagedClient>,
        /// Trusted native client executable when plugin lifecycle requires it.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Activate the reviewed receipt-backed retained version.
    RollbackTool {
        /// Exact embedded catalog identifier.
        tool_id: String,
        /// Explicit affected clients; empty or duplicate selections are rejected.
        clients: Vec<ManagedClient>,
        /// Trusted native client executable when plugin lifecycle requires it.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Remove selected owned registrations and retain shared installations.
    RemoveTool {
        /// Exact embedded catalog identifier.
        tool_id: String,
        /// Explicit affected clients; empty or duplicate selections are rejected.
        clients: Vec<ManagedClient>,
        /// Trusted native client executable when plugin lifecycle requires it.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Install the exact official release from an authenticated expiring selection.
    InstallRelease {
        /// Opaque selection identifier produced by explicit release resolution.
        selection_id: String,
    },
    /// Install and configure the selected client using reviewed catalog steps.
    SetupClient {
        /// Explicit supported CLI client.
        client: ManagedClient,
        /// Exact catalogue tool IDs explicitly selected for setup.
        #[serde(default)]
        tools: Vec<String>,
        /// Explicit named bundle; mutually exclusive with tools.
        #[serde(default)]
        preset: Option<String>,
        /// Explicit trusted native client command when marketplace plugin setup is required.
        #[serde(default)]
        client_executable: Option<PathBuf>,
    },
    /// Configure the scoped read-only Kedvio server with explicit grants.
    ConnectMcp {
        /// Explicit client configuration target.
        client: ManagedClient,
        /// Explicit approved workspace roots, never inferred from the working directory.
        workspace_roots: Vec<PathBuf>,
        /// Exact immutable artifact identifiers; no directory-wide artifact grant.
        artifact_ids: Vec<String>,
    },
    /// Remove only a receipt-verified Kedvio server registration.
    DisconnectMcp {
        /// Explicit client configuration target.
        client: ManagedClient,
    },
    /// Configure a supported optimizer mechanism.
    EnableOptimizer {
        /// Explicit target client.
        client: ManagedClient,
    },
    /// Install the explicitly trusted running seed outside the application bundle.
    LinkTerminal {
        /// Explicit user-local terminal command destination.
        destination: PathBuf,
    },
    /// Install the explicitly trusted running seed outside the application bundle.
    InstallCore {
        /// Trusted packaged seed; must be this running executable.
        seed: PathBuf,
        /// SHA-256 recorded by the app package.
        expected_sha256: String,
    },
    /// Remove only a selected verified owned mechanism.
    DisableOptimizer {
        /// Explicit target client.
        client: ManagedClient,
    },
}
impl ManagementRequest {
    pub(super) fn client(&self) -> Option<ManagedClient> {
        match self {
            Self::SetupClient { client, .. }
            | Self::EnableOptimizer { client }
            | Self::DisableOptimizer { client }
            | Self::ConnectMcp { client, .. }
            | Self::DisconnectMcp { client } => Some(*client),
            Self::ApplyLearnedRules { .. }
            | Self::PruneArtifacts { .. }
            | Self::EnableTranscriptAccounting { .. }
            | Self::DisableTranscriptAccounting { .. }
            | Self::RefreshTranscriptAccounting { .. }
            | Self::ResetMeasurements { .. }
            | Self::PruneMeasurements { .. }
            | Self::SetOutputRecording { .. }
            | Self::RemoveAllManaged { .. }
            | Self::InstallTool { .. }
            | Self::UpdateAll
            | Self::UpdateTool { .. }
            | Self::RepairTool { .. }
            | Self::RollbackTool { .. }
            | Self::RemoveTool { .. }
            | Self::InstallCore { .. }
            | Self::InstallRelease { .. }
            | Self::LinkTerminal { .. } => None,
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
    /// Reviewed tool rows for a batch update.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<super::update_all::UpdateRow>,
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
    #[serde(default)]
    pub batch: Vec<super::update_all::Item>,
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
    if let ManagementRequest::SetupClient {
        client,
        tools,
        preset,
        ..
    } = &request
    {
        for tool in super::setup::selected_tools(*client, tools, preset.as_deref())? {
            crate::platform::check_tool(&tool)?;
        }
    } else if let Some(intent) = super::tool_plan::intent(&request) {
        if intent.action.network() {
            crate::platform::check_tool(intent.tool)?;
        }
    } else if matches!(request, ManagementRequest::UpdateAll) {
        crate::platform::check_installed_tools(paths)?;
    }
    super::bootstrap::validate_root(&paths.root)?;
    let selected_engine = std::env::current_exe()
        .and_then(|p| p.canonicalize())
        .map_err(|_| Error::Storage)?;
    if !matches!(
        request,
        ManagementRequest::InstallCore { .. } | ManagementRequest::InstallRelease { .. }
    ) {
        super::bootstrap::validate_root(&selected_engine)?;
    }
    let store = Store::open(paths)?;
    let _lock = store.lock()?;
    let home = home.canonicalize().map_err(|_| Error::UnsafePath)?;
    if matches!(
        &request,
        ManagementRequest::EnableOptimizer { .. } | ManagementRequest::DisableOptimizer { .. }
    ) {
        let client = request.client().ok_or(Error::Unsupported)?;
        let report = super::inspect::inspect(paths, &home).map_err(|_| Error::Storage)?;
        let selected = report
            .integrations
            .iter()
            .find(|i| i.client == client.id() && i.mechanism != "scoped_mcp")
            .ok_or(Error::Unsupported)?;
        if selected.status == super::models::ConfigurationStatus::Unavailable
            || (selected.status == super::models::ConfigurationStatus::Drifted
                && !selected.reconfigurable)
        {
            return Err(Error::StalePlan);
        }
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
        batch: vec![],
    };
    let mut record = record;
    let mut batch_effects = vec![];
    if matches!(record.request, ManagementRequest::UpdateAll) {
        (record.batch, batch_effects) = super::update_all::review(paths, &record.home)?;
    } else {
        record.fingerprints = fingerprints_for(paths, &record.home, &record.request)?;
    }
    let effects = if matches!(record.request, ManagementRequest::UpdateAll) {
        batch_effects
    } else if let ManagementRequest::ApplyLearnedRules {
        snapshot_id,
        rule_ids,
    } = &record.request
    {
        super::workspace::effects(paths, &record.home, snapshot_id, rule_ids, &record.id)?
    } else if let ManagementRequest::PruneArtifacts { days, max_mb } = &record.request {
        super::artifact_actions::effects(paths, *days, *max_mb)?
    } else if super::measurement_settings::handles(&record.request) {
        super::measurement_settings::effects(paths, &record.request)?
    } else if let ManagementRequest::RemoveAllManaged { clients } = &record.request {
        super::remove_all::effects(paths, &record.home, clients)?
    } else if super::tool_plan::intent(&record.request).is_some() {
        super::tool_plan::effects(paths, &record.home, &record.request)?
    } else if let ManagementRequest::SetupClient {
        client,
        tools,
        preset,
        client_executable,
    } = &record.request
    {
        super::setup::effects(
            paths,
            &record.home,
            *client,
            client_executable.as_deref(),
            (tools, preset.as_deref()),
        )?
    } else if matches!(
        &record.request,
        ManagementRequest::ConnectMcp { .. } | ManagementRequest::DisconnectMcp { .. }
    ) {
        super::mcp::effects(paths, &record.home, &record.request)?
    } else if matches!(record.request, ManagementRequest::InstallRelease { .. }) {
        vec![Effect { path: paths.root.join("bin/kedvio"), change: "Download and verify the selected official release; install the durable CLI without changing terminal PATH, client configuration or collection consent".into(), network: true }]
    } else if let Some(client) = record.request.client() {
        let change = match &record.request {
            ManagementRequest::EnableOptimizer { .. } => {
                "Enable the selected managed mechanism; preserve unrelated configuration and collection consent"
            }
            _ => {
                "Remove only the selected verified owned mechanism; retain shared enablement while other mechanisms remain"
            }
        };
        targets(client)
            .into_iter()
            .map(|(root, path)| Effect {
                path: super::read::location(paths, &record.home, root, &path),
                change: change.into(),
                network: false,
            })
            .collect()
    } else if let ManagementRequest::LinkTerminal { destination } = &record.request {
        vec![Effect { path: destination.clone(), change: "Create the explicitly reviewed user-local terminal link; do not change PATH or replace unmanaged commands".into(), network: false }]
    } else {
        vec![Effect { path: paths.root.join("bin/kedvio"), change: "Install the reviewed core outside the app; preserve unrelated terminal installations and collection consent".into(), network: false }]
    };
    store.write("plans", &record.id, &record)?;
    Ok(PlanPreview {
        schema: 1,
        id: record.id,
        expires_at: record.expires,
        root: paths.root.clone(),
        request: record.request,
        executable: record.engine,
        effects,
        tools: record.batch.into_iter().map(|item| item.row).collect(),
    })
}

pub(super) fn fingerprints_for(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
) -> Result<Vec<Fingerprint>, Error> {
    if let ManagementRequest::ApplyLearnedRules {
        snapshot_id,
        rule_ids,
    } = request
    {
        return super::workspace::preflight(paths, home, snapshot_id, rule_ids);
    }
    if let ManagementRequest::PruneArtifacts { days, max_mb } = request {
        return super::artifact_actions::preflight(paths, *days, *max_mb);
    }
    if super::measurement_settings::handles(request) {
        return super::measurement_settings::preflight(paths, request);
    }
    if let ManagementRequest::RemoveAllManaged { clients } = request {
        return super::remove_all::preflight(paths, home, clients);
    }
    if super::tool_plan::intent(request).is_some() {
        return super::tool_plan::preflight(paths, home, request);
    }
    match request {
        ManagementRequest::SetOutputRecording { .. } => {
            super::measurement_settings::recording_fingerprint(paths)
        }
        ManagementRequest::InstallRelease { selection_id } => {
            super::releases::preflight(paths, home, selection_id)
        }
        ManagementRequest::SetupClient {
            client,
            tools,
            preset,
            client_executable,
        } => super::setup::preflight(
            paths,
            home,
            *client,
            client_executable.as_deref(),
            (tools, preset.as_deref()),
        ),
        ManagementRequest::ConnectMcp { .. } | ManagementRequest::DisconnectMcp { .. } => {
            super::mcp::preflight(paths, home, request)
        }
        ManagementRequest::InstallCore {
            seed,
            expected_sha256,
        } => super::bootstrap::preflight(paths, seed, expected_sha256),
        ManagementRequest::LinkTerminal { destination } => {
            super::bootstrap::link_preflight(paths, home, destination)
        }
        _ => fingerprints(paths, home, request.client().ok_or(Error::Unsupported)?),
    }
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
            let bytes =
                super::read::either(paths, home, root, &path).map_err(|_| Error::UnsafePath)?;
            Ok(Fingerprint {
                root,
                path,
                sha256: bytes.map(|b| hex::encode(Sha256::digest(b))),
            })
        })
        .collect()
}

pub(super) fn targets(client: ManagedClient) -> Vec<(bool, PathBuf)> {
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
        _ => return vec![],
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
    let mut total = 0u64;
    loop {
        let n = file.read(&mut buffer).map_err(|_| Error::Storage)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > 256 * 1024 * 1024 {
            return Err(Error::Storage);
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
