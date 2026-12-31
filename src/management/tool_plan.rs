//! Reviewed catalog intent and exact client snapshots for tool lifecycle operations.

use super::{
    error::Error,
    plan::{Effect, Fingerprint, ManagedClient, ManagementRequest},
    tools::{self, ToolSnapshot},
};
use crate::{
    catalog::schema::ToolEntry,
    commands::plan::{PlanStep, SetupPlan},
    core::paths::KedvioPaths,
    integrations::SwitchedOff,
    runtime::{NodeRuntime, PythonRuntime},
};
use sha2::{Digest, Sha256};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Install,
    Update,
    Repair,
    Rollback,
    Remove,
}
impl Action {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Install => "install-tool",
            Self::Update => "update-tool",
            Self::Repair => "repair-tool",
            Self::Rollback => "rollback-tool",
            Self::Remove => "remove-tool",
        }
    }
    /// Only installing a tool for a client asks to switch it on there.
    pub(super) fn switched_off(self) -> SwitchedOff {
        match self {
            Self::Install => SwitchedOff::Enable,
            _ => SwitchedOff::Keep,
        }
    }
    pub(super) fn network(self) -> bool {
        matches!(self, Self::Install | Self::Update | Self::Repair)
    }
}

pub(super) struct Intent<'a> {
    pub action: Action,
    pub tool: &'a str,
    pub clients: &'a [ManagedClient],
    pub executable: Option<&'a Path>,
}

pub(super) fn intent(request: &ManagementRequest) -> Option<Intent<'_>> {
    let (action, tool_id, clients, client_executable) = match request {
        ManagementRequest::InstallTool {
            tool_id,
            clients,
            client_executable,
        } => (Action::Install, tool_id, clients, client_executable),
        ManagementRequest::UpdateTool {
            tool_id,
            clients,
            client_executable,
        } => (Action::Update, tool_id, clients, client_executable),
        ManagementRequest::RepairTool {
            tool_id,
            clients,
            client_executable,
        } => (Action::Repair, tool_id, clients, client_executable),
        ManagementRequest::RollbackTool {
            tool_id,
            clients,
            client_executable,
        } => (Action::Rollback, tool_id, clients, client_executable),
        ManagementRequest::RemoveTool {
            tool_id,
            clients,
            client_executable,
        } => (Action::Remove, tool_id, clients, client_executable),
        _ => return None,
    };
    Some(Intent {
        action,
        tool: tool_id,
        clients,
        executable: client_executable.as_deref(),
    })
}

pub(super) fn entry(id: &str) -> Result<ToolEntry, Error> {
    if !tools::safe_component(id) {
        return Err(Error::InvalidPlan);
    }
    crate::catalog::load_catalog()
        .map_err(|_| Error::Storage)?
        .tools
        .remove(id)
        .ok_or(Error::Unsupported)
}

pub(super) fn selected(paths: &KedvioPaths, home: &Path, id: &str) -> Result<ToolSnapshot, Error> {
    tools::snapshot(paths, home)?
        .tools
        .into_iter()
        .find(|tool| tool.id == id)
        .ok_or(Error::Unsupported)
}

pub(super) fn rollback_target(snapshot: &ToolSnapshot) -> Result<&str, Error> {
    tools::previous_version(
        &snapshot.installed_versions,
        snapshot.current_version.as_deref(),
    )
    .ok_or(Error::NoRetainedVersion)
}

pub(super) fn recipe(
    paths: &KedvioPaths,
    client: ManagedClient,
    entry: &ToolEntry,
) -> Result<SetupPlan, Error> {
    let name = match entry.id.as_str() {
        "markitdown" => "MarkItDown",
        "context7" => "Context7",
        "serena" => "Serena",
        "codebase-memory" => "Codebase Memory",
        "ponytail" => "Ponytail",
        "rtk" => "RTK",
        _ => return Err(Error::Unsupported),
    };
    if !entry
        .supported_clients
        .iter()
        .any(|id| crate::clients::matches_client(id, client.id()))
    {
        return Err(Error::Unsupported);
    }
    let mut runtime_steps = vec![];
    let runtime_name = match entry.runtime.as_str() {
        "python" if !PythonRuntime::new(paths.clone()).is_installed() => Some("Python"),
        "node" if !NodeRuntime::new(paths.clone()).is_installed() => Some("Node"),
        _ => None,
    };
    if let Some(name) = runtime_name {
        runtime_steps.push(PlanStep {
            name: name.into(),
            action: "Install".into(),
            detail: "Embedded catalog runtime".into(),
            estimated_size: None,
        });
    }
    Ok(SetupPlan {
        clients: vec![],
        runtime_steps,
        tool_steps: vec![PlanStep {
            name: name.into(),
            action: "Install".into(),
            detail: format!("{} {}", entry.install_strategy, entry.version),
            estimated_size: None,
        }],
        hook_steps: vec![],
    })
}

pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
) -> Result<Vec<Fingerprint>, Error> {
    let intent = intent(request).ok_or(Error::InvalidPlan)?;
    if intent.clients.is_empty()
        || intent.clients.len() > 3
        || intent
            .clients
            .iter()
            .enumerate()
            .any(|(index, client)| intent.clients[..index].contains(client))
    {
        return Err(Error::InvalidPlan);
    }
    let entry = entry(intent.tool)?;
    if entry.integration == "plugin" && intent.clients.len() != 1 {
        return Err(Error::InvalidPlan);
    }
    if intent.executable.is_some() && entry.integration != "plugin" {
        return Err(Error::InvalidPlan);
    }
    if entry.integration == "plugin" && intent.action == Action::Update {
        return Err(Error::Unsupported);
    }
    let snapshot = selected(paths, home, intent.tool)?;
    if snapshot.ownership == "unavailable" || snapshot.ownership == "unmanaged" {
        return Err(Error::StalePlan);
    }
    let receipts = tools::owned_receipts(paths, &snapshot)?;
    if intent.action != Action::Install && receipts.is_empty() {
        return Err(Error::ToolOwnership);
    }
    if matches!(intent.action, Action::Install | Action::Repair)
        && snapshot
            .current_version
            .as_deref()
            .is_some_and(|version| version != entry.version)
    {
        return Err(Error::CatalogMismatch);
    }
    if matches!(intent.action, Action::Update | Action::Rollback)
        && receipts.iter().any(|receipt| {
            receipt.clients.keys().any(|id| {
                !intent
                    .clients
                    .iter()
                    .any(|client| crate::clients::matches_client(id, client.id()))
            })
        })
    {
        return Err(Error::SharedTool);
    }
    if intent.action == Action::Update
        && snapshot
            .current_version
            .as_deref()
            .is_some_and(|current| is_up_to_date(current, &entry.version))
    {
        return Err(Error::AlreadyCurrent);
    }
    if intent.action == Action::Rollback {
        if entry.integration == "plugin" {
            return Err(Error::Unsupported);
        }
        let target = rollback_target(&snapshot)?;
        if tools::receipt(paths, intent.tool, target)?.is_none() {
            return Err(Error::Prerequisite);
        }
    }
    let mut fingerprints = vec![Fingerprint {
        root: true,
        path: format!("catalog-tool-intent/{}", intent.tool).into(),
        sha256: Some(hex::encode(Sha256::digest(
            serde_json::to_vec(&(
                &entry.id,
                &entry.version,
                &entry.integration,
                &entry.install_strategy,
                &entry.supported_clients,
                &snapshot,
            ))
            .map_err(|_| Error::Storage)?,
        ))),
    }];
    for client in intent.clients {
        let client_state = snapshot
            .clients
            .iter()
            .find(|state| state.client == client.id())
            .ok_or(Error::Unsupported)?;
        if matches!(
            client_state.status.as_str(),
            "unmanaged" | "drifted" | "unavailable"
        ) {
            return Err(Error::StalePlan);
        }
        if matches!(intent.action, Action::Update | Action::Repair) && entry.integration == "mcp" {
            super::setup::adapter(paths, home, *client)?
                .is_mcp_disabled(intent.tool)
                .map_err(|_| Error::Storage)?;
        }
        let plan = recipe(paths, *client, &entry)?;
        // Native plugin lifecycle needs a selected, fingerprinted client command for every action.
        fingerprints.extend(super::setup::preflight_plan(
            paths,
            home,
            *client,
            intent.executable,
            &plan,
            false,
        )?);
        if matches!(intent.action, Action::Remove | Action::Rollback)
            && !receipts.iter().any(|receipt| {
                receipt
                    .clients
                    .keys()
                    .any(|id| crate::clients::matches_client(id, client.id()))
            })
        {
            return Err(Error::ToolOwnership);
        }
    }
    Ok(fingerprints)
}

pub(super) fn effects(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
) -> Result<Vec<Effect>, Error> {
    let intent = intent(request).ok_or(Error::InvalidPlan)?;
    let entry = entry(intent.tool)?;
    let snapshot = selected(paths, home, intent.tool)?;
    let version = if intent.action == Action::Rollback {
        rollback_target(&snapshot)?
    } else {
        &entry.version
    };
    let mut effects = vec![Effect {
        path: paths.tools.join(intent.tool),
        change: format!(
            "{} {} (catalog target {}); preserve unselected registrations, manual entries and measurement data. Removed owned files are retained in private backups",
            intent.action.id(),
            entry.name,
            version
        ),
        network: intent.action.network(),
    }];
    for client in intent.clients {
        let adapter = super::setup::adapter(paths, home, *client)?;
        if intent.tool == "context7" && intent.action != Action::Rollback {
            if let Some(skill) = super::setup::context7_skill(*client) {
                effects.push(Effect { path: crate::clients::folders::path(home, skill), change: "Reconcile or remove only the receipt-owned Context7 skill; preserve custom guidance".into(), network: false });
            }
        }

        effects.extend(adapter.managed_files().into_iter().map(|path| Effect {
            path,
            change: format!(
                "Review receipt-owned {} configuration for {}; back up and verify each write",
                entry.name,
                client.id()
            ),
            network: false,
        }));
    }
    effects.push(Effect {
        path: paths.backups.clone(),
        change: "Retain configuration backups and removed owned tool files for recovery".into(),
        network: false,
    });
    for profile in [".zshenv", ".zprofile", ".zshrc"] {
        effects.push(Effect { path: home.join(profile), change: "Adjust only selected managed tool PATH entries when applicable; preserve unrelated shell content".into(), network: false });
    }
    if intent.action.network() {
        for path in [
            &paths.runtimes,
            &paths.cache,
            &paths.staging,
            &paths.receipts,
        ] {
            effects.push(Effect { path: path.clone(), change: "Use embedded catalog dependencies, bounded installation work and owned receipts; do not change collection consent".into(), network: true });
        }
    }
    if let Some(executable) = intent.executable {
        effects.push(Effect { path: executable.into(), change: "Invoke this selected client for native plugin management; upstream plugin-store changes are client-owned and can partially complete".into(), network: true });
    }
    Ok(effects)
}

/// Whether `current` is the catalogue's version or a newer one, so an update never goes back.
pub(crate) fn is_up_to_date(current: &str, catalogue: &str) -> bool {
    let version = |text: &str| semver::Version::parse(text.trim_start_matches('v')).ok();
    current == catalogue
        || version(current)
            .zip(version(catalogue))
            .is_some_and(|(current, catalogue)| current >= catalogue)
}

#[cfg(test)]
mod version_tests {
    use super::is_up_to_date;

    #[test]
    fn an_update_never_replaces_a_newer_version() {
        assert!(is_up_to_date("1.10.0", "1.9.0"));
        assert!(is_up_to_date("1.9.0", "1.9.0"));
        assert!(!is_up_to_date("1.9.0", "1.10.0"));
        assert!(!is_up_to_date("main", "1.10.0"));
    }
}
