//! Reviewed setup pins catalog intent and existing files, and commits through shared installers.
use super::{
    apply::OperationResult,
    error::Error,
    plan::{Effect, Fingerprint, ManagedClient},
    private,
    storage::Store,
};
use crate::{
    clients::{
        ClaudeCodeAdapter, ClientAdapter, CodexAdapter, DetectedClient, OpenCodeAdapter,
        ShellManager,
    },
    commands::plan::{SetupPlan, build_plan_for_tools, resolve_tools},
    core::paths::KedvioPaths,
    integrations::SwitchedOff,
    runtime::{NodeRuntime, PythonRuntime},
};
use sha2::{Digest, Sha256};
use std::os::unix::fs::PermissionsExt;
use std::{
    path::{Path, PathBuf},
    time::Instant,
};

pub(super) fn adapter(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
) -> Result<Box<dyn ClientAdapter>, Error> {
    Ok(match client {
        ManagedClient::Claude => {
            Box::new(ClaudeCodeAdapter::new(home.into(), paths.receipts.clone()))
        }
        ManagedClient::Codex => Box::new(CodexAdapter::new(home.into(), paths.receipts.clone())),
        ManagedClient::Opencode => {
            Box::new(OpenCodeAdapter::new(home.into(), paths.receipts.clone()))
        }
        _ => return Err(Error::Unsupported),
    })
}
pub(super) fn selected_tools(
    client: ManagedClient,
    tools: &[String],
    preset: Option<&str>,
) -> Result<Vec<String>, Error> {
    resolve_tools(tools, preset, Some(client.id())).map_err(|_| Error::ToolSelection)
}

fn recipe(
    paths: &KedvioPaths,
    client: ManagedClient,
    selection: (&[String], Option<&str>),
) -> Result<SetupPlan, Error> {
    let tools = selected_tools(client, selection.0, selection.1)?;
    let clients = [DetectedClient {
        id: client.id(),
        name: client.id(),
        version: "not_probed".into(),
        capabilities: vec![],
    }];
    build_plan_for_tools(paths, Some(&clients), Some(client.id()), &tools)
        .map_err(|_| Error::Storage)
}
fn files(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
) -> Result<Vec<(bool, PathBuf)>, Error> {
    let mut files = adapter(paths, home, client)?
        .managed_files()
        .into_iter()
        .map(|path| {
            crate::clients::folders::relative(home, &path)
                .map(|relative| (false, relative))
                .ok_or(Error::UnsafePath)
        })
        .collect::<Result<Vec<_>, _>>()?;
    files.extend([".zshenv", ".zprofile", ".zshrc"].map(|path| (false, PathBuf::from(path))));
    if client == ManagedClient::Codex {
        files.push((false, ".codex/RTK.md".into()));
    }
    if let Some(skill) = context7_skill(client) {
        files.push((false, skill));
    }
    files.push((true, "receipts".into()));
    Ok(files)
}
pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    selection: (&[String], Option<&str>),
) -> Result<Vec<Fingerprint>, Error> {
    preflight_plan(
        paths,
        home,
        client,
        client_executable,
        &recipe(paths, client, selection)?,
        selected_tools(client, selection.0, selection.1)?
            .iter()
            .any(|tool| tool == "context7"),
    )
}

pub(super) fn preflight_plan(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    plan: &SetupPlan,
    reconcile_guidance: bool,
) -> Result<Vec<Fingerprint>, Error> {
    // Existing shell installers interpolate these paths into shell-profile exports.
    for path in [&paths.root, home] {
        if path
            .to_string_lossy()
            .contains(['$', '`', '\\', '\n', '\r', '"'])
        {
            return Err(Error::UnsafePath);
        }
    }
    let mut result = vec![Fingerprint {
        root: true,
        path: "catalog-and-setup-intent".into(),
        sha256: Some(hex::encode(Sha256::digest(
            serde_json::to_vec(plan).map_err(|_| Error::Storage)?,
        ))),
    }];
    if plan.tool_steps.iter().any(|step| step.name == "Ponytail") {
        let executable = client_executable
            .ok_or(Error::Prerequisite)?
            .canonicalize()
            .map_err(|_| Error::Prerequisite)?;
        let metadata = executable.metadata().map_err(|_| Error::Prerequisite)?;
        if !metadata.is_file() || metadata.permissions().mode() & 0o111 == 0 {
            return Err(Error::Prerequisite);
        }
        result.push(Fingerprint {
            root: false,
            path: executable.clone(),
            sha256: Some(super::plan::engine_hash(&executable)?),
        });
    }
    let mut total = 0;
    let include_guidance =
        reconcile_guidance || plan.tool_steps.iter().any(|step| step.name == "Context7");
    for (root, path) in files(paths, home, client)? {
        if !include_guidance && context7_skill(client).as_ref() == Some(&path) {
            continue;
        }
        let base = if root { &paths.root } else { home };
        let absolute = base.join(&path);
        if absolute.symlink_metadata().is_ok_and(|meta| meta.is_dir()) {
            private::directory(&absolute, false)?;
            result.push(Fingerprint {
                root,
                path: path.clone(),
                sha256: Some("directory".into()),
            });
            let mut pending = vec![path.clone()];
            let mut count = 0;
            while let Some(directory) = pending.pop() {
                if directory.components().count() > 8 {
                    return Err(Error::UnsafePath);
                }
                let mut children = std::fs::read_dir(base.join(&directory))
                    .map_err(|_| Error::Storage)?
                    .take(257)
                    .map(|entry| entry.map(|entry| entry.file_name()))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|_| Error::Storage)?;
                children.sort();
                count += children.len();
                if count > 256 {
                    return Err(Error::UnsafePath);
                }
                for name in children {
                    let child = directory.join(name);
                    let metadata =
                        std::fs::symlink_metadata(base.join(&child)).map_err(|_| Error::Storage)?;
                    if metadata.is_dir() {
                        private::directory(&base.join(&child), false)?;
                        result.push(Fingerprint {
                            root,
                            path: child.clone(),
                            sha256: Some("directory".into()),
                        });
                        pending.push(child);
                    } else {
                        let bytes =
                            super::read::bounded(base, &child).map_err(|_| Error::UnsafePath)?;
                        total += bytes.as_ref().map_or(0, Vec::len);
                        if total > 4 * 1024 * 1024 {
                            return Err(Error::UnsafePath);
                        }
                        result.push(Fingerprint {
                            root,
                            path: child,
                            sha256: bytes.map(|bytes| hex::encode(Sha256::digest(bytes))),
                        });
                    }
                }
            }
        } else {
            let bytes =
                super::read::either(paths, home, root, &path).map_err(|_| Error::UnsafePath)?;
            total += bytes.as_ref().map_or(0, Vec::len);
            if total > 4 * 1024 * 1024 {
                return Err(Error::UnsafePath);
            }
            result.push(Fingerprint {
                root,
                path,
                sha256: bytes.map(|bytes| hex::encode(Sha256::digest(bytes))),
            });
        }
    }
    Ok(result)
}
pub(super) fn effects(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    selection: (&[String], Option<&str>),
) -> Result<Vec<Effect>, Error> {
    let plan = recipe(paths, client, selection)?;
    let codebase_memory = selected_tools(client, selection.0, selection.1)?
        .iter()
        .any(|id| id == "codebase-memory");
    let network = !plan.runtime_steps.is_empty() || !plan.tool_steps.is_empty();
    let native_plugin = plan.tool_steps.iter().any(|step| step.name == "Ponytail");
    let mut effects=files(paths,home,client)?.into_iter().map(|(root,path)|Effect{path:super::read::location(paths, home, root, &path),change:"Preserve user content while configuring the selected client's catalog integrations, owned receipts and fenced tool PATH entries".into(),network:false}).collect::<Vec<_>>();
    if codebase_memory {
        effects.push(Effect {
            path: paths.cache.join("codebase-memory"),
            change: crate::commands::plan::CODEBASE_MEMORY_NOTICE.into(),
            network: false,
        });
    }
    if native_plugin {
        let executable = client_executable.ok_or(Error::Prerequisite)?;
        effects.push(Effect { path: executable.into(), change: "Invoke this reviewed client CLI for native marketplace/plugin registration. Verify the approved v1.0.0 source commit before plugin installation; the client owns its plugin-store changes, which can partially complete.".into(), network: true });
        effects.push(Effect { path: crate::clients::folders::path(home, if client == ManagedClient::Claude { ".claude/plugins" } else { ".codex/plugins" }), change: "Delegate native plugin-store management to the selected client's plugin commands; unrelated plugins remain client-owned".into(), network: true });
    }
    for directory in [
        &paths.runtimes,
        &paths.tools,
        &paths.cache,
        &paths.staging,
        &paths.receipts,
        &paths.backups,
        &paths.logs,
        &paths.artifacts,
    ] {
        effects.push(Effect {
            path: directory.clone(),
            change: "Create or reuse the selected core's private installation directories".into(),
            network: false,
        });
    }
    for step in plan.runtime_steps {
        effects.push(Effect {
            path: paths.runtimes.clone(),
            change: format!(
                "{} {} using the embedded catalog: {}",
                step.action, step.name, step.detail
            ),
            network: true,
        });
    }
    for step in plan.tool_steps {
        effects.push(Effect{path:paths.tools.clone(),change:format!("{} {} using the embedded catalog: {}; temporary downloads and staging stay in the selected state root",step.action,step.name,step.detail),network:true});
    }
    effects.push(Effect{path:paths.cache.clone(),change:"Store installation downloads and temporary archives in the selected cache/staging directories; no provider requests or collection consent changes".into(),network});
    Ok(effects)
}
fn boundary(paths: &KedvioPaths, id: &str, began: Instant) -> Result<(), Error> {
    if began.elapsed().as_secs() >= 600
        || Store::open(paths)?
            .read::<bool>("cancellations", id)?
            .unwrap_or(false)
    {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}
pub(super) fn backup(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    id: &str,
    plan: &SetupPlan,
    reconcile_guidance: bool,
) -> Result<(), Error> {
    let fingerprints = preflight_plan(
        paths,
        home,
        client,
        client_executable,
        plan,
        reconcile_guidance,
    )?;
    let store = Store::open(paths)?;
    let mut manifest: Vec<serde_json::Value> = store.read("backups", id)?.unwrap_or_default();
    for entry in &fingerprints {
        if entry.path.is_absolute()
            || entry.sha256.is_none()
            || entry.sha256.as_deref() == Some("directory")
            || entry.path == Path::new("catalog-and-setup-intent")
        {
            continue;
        }
        let source = super::read::location(paths, home, entry.root, &entry.path);
        if manifest
            .iter()
            .any(|value| value.get("path").and_then(|path| path.as_str()) == source.to_str())
        {
            continue;
        }
        if manifest.len() >= 1024 {
            return Err(Error::Storage);
        }
        if let Some(bytes) = super::read::either(paths, home, entry.root, &entry.path)
            .map_err(|_| Error::UnsafePath)?
        {
            let name = format!("{id}-{}.backup", manifest.len());
            store.bytes("backups", &name, &bytes)?;
            manifest.push(serde_json::json!({"path":source,"backup":name}));
        }
    }
    store.write("backups", id, &manifest)
}

pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    result: &mut OperationResult,
    selection: (&[String], Option<&str>),
) -> Result<(), Error> {
    apply_plan(
        paths,
        home,
        client,
        client_executable,
        result,
        recipe(paths, client, selection)?,
        selected_tools(client, selection.0, selection.1)?
            .iter()
            .any(|tool| tool == "context7"),
        SwitchedOff::Enable,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_plan(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
    client_executable: Option<&Path>,
    result: &mut OperationResult,
    plan: SetupPlan,
    reconcile_guidance: bool,
    switched_off: SwitchedOff,
) -> Result<(), Error> {
    if tokio::runtime::Handle::try_current().is_ok() {
        return Err(Error::Unsupported);
    }
    // Legacy runtime installers also consult HOME for their native child processes.
    // Refuse an embedded caller's different home before any installation side effect.
    if directories::BaseDirs::new().and_then(|base| base.home_dir().canonicalize().ok())
        != home.canonicalize().ok()
    {
        return Err(Error::UnsafePath);
    }
    let sync_context7 =
        reconcile_guidance || plan.tool_steps.iter().any(|step| step.name == "Context7");
    let adapter = adapter(paths, home, client)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Error::Storage)?;
    let began = Instant::now();
    backup(
        paths,
        home,
        client,
        client_executable,
        &result.id,
        &plan,
        reconcile_guidance,
    )?;
    for directory in [
        &paths.runtimes,
        &paths.tools,
        &paths.cache,
        &paths.staging,
        &paths.receipts,
        &paths.backups,
        &paths.logs,
        &paths.artifacts,
    ] {
        private::directory(directory, true)?;
    }
    runtime.block_on(async {
        let python = PythonRuntime::new(paths.clone());
        let node = NodeRuntime::new(paths.clone());
        let shell = ShellManager::from_home(home);
        for step in plan.runtime_steps {
            boundary(paths, &result.id, began)?;
            if step.name.contains("Python") {
                python
                    .ensure_installed()
                    .await
                    .map_err(|_| Error::Storage)?;
            } else if step.name.contains("Node") {
                node.ensure_installed().await.map_err(|_| Error::Storage)?;
            } else {
                return Err(Error::Unsupported);
            }
            result.committed.push(
                if step.name.contains("Python") {
                    "python_runtime"
                } else {
                    "node_runtime"
                }
                .into(),
            );
            Store::open(paths)?.write("operations", &result.id, result)?;
        }
        for step in plan.tool_steps {
            let control_paths = paths.clone();
            let control_id = result.id.clone();
            let stop =
                std::sync::Arc::new(move || boundary(&control_paths, &control_id, began).is_err());
            boundary(paths, &result.id, began)?;
            crate::commands::setup::install_tool_step(
                paths,
                &step.name,
                &[adapter.as_ref()],
                &shell,
                client_executable,
                Some(stop),
                switched_off,
            )
            .await
            .map_err(|_| Error::Storage)?;
            let id = match step.name.as_str() {
                "MarkItDown" => "markitdown",
                "Context7" => "context7",
                "Serena" => "serena",
                "Codebase Memory" => "codebase_memory",
                "Ponytail" => "ponytail",
                "RTK" => "rtk",
                _ => return Err(Error::Unsupported),
            };
            result.committed.push(id.into());
            Store::open(paths)?.write("operations", &result.id, result)?;
        }
        boundary(paths, &result.id, began)?;
        if sync_context7
            && adapter
                .read_mcp_entry("context7")
                .map_err(|_| Error::UnsafePath)?
                .is_some()
        {
            adapter
                .sync_mcp_guidance("context7")
                .map_err(|_| Error::Storage)?;
        }
        Ok(())
    })
}

pub(super) fn context7_skill(client: ManagedClient) -> Option<PathBuf> {
    match client {
        ManagedClient::Claude => Some(".claude/skills/context7-mcp/SKILL.md".into()),
        ManagedClient::Codex => Some(".agents/skills/context7-mcp/SKILL.md".into()),
        ManagedClient::Opencode => Some(".config/opencode/skills/context7-mcp/SKILL.md".into()),
        _ => None,
    }
}
