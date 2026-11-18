//! Receipt-owned scoped MCP operations; grants and local verification are explicit.
use super::{
    error::Error,
    models::{ConfigurationStatus, Integration},
    plan::{Effect, Fingerprint, ManagedClient, ManagementRequest},
    private,
    storage::Store,
};
use crate::{
    catalog::schema::McpEntry,
    clients::{
        ClientAdapter,
        editors::{EditorAdapter, EditorKind},
    },
    core::paths::KedvioPaths,
};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

const CLIENTS: [ManagedClient; 5] = [
    ManagedClient::Claude,
    ManagedClient::Codex,
    ManagedClient::Opencode,
    ManagedClient::Vscode,
    ManagedClient::Antigravity,
];
fn adapter(paths: &KedvioPaths, home: &Path, client: ManagedClient) -> EditorAdapter {
    let kind = match client {
        ManagedClient::Claude => EditorKind::ClaudeCode,
        ManagedClient::Codex => EditorKind::Codex,
        ManagedClient::Opencode => EditorKind::OpenCode,
        ManagedClient::Vscode => EditorKind::VsCode,
        ManagedClient::Antigravity => EditorKind::Antigravity,
    };
    EditorAdapter::new(home.into(), paths.receipts.clone(), kind)
}
fn files(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
) -> Result<Vec<(bool, PathBuf)>, Error> {
    let adapter = adapter(paths, home, client);
    let mut files = adapter
        .managed_files()
        .into_iter()
        .map(|path| {
            path.strip_prefix(home)
                .map(|relative| (false, relative.into()))
                .map_err(|_| Error::UnsafePath)
        })
        .collect::<Result<Vec<_>, _>>()?;
    files.push((
        true,
        PathBuf::from(format!("receipts/{}_editor_kedvio.json", client.id())),
    ));
    Ok(files)
}
fn content_fingerprints(
    paths: &KedvioPaths,
    home: &Path,
    client: ManagedClient,
) -> Result<Vec<Fingerprint>, Error> {
    files(paths, home, client)?
        .into_iter()
        .map(|(root, path)| {
            let content = super::read::bounded(if root { &paths.root } else { home }, &path)
                .map_err(|_| Error::UnsafePath)?;
            Ok(Fingerprint {
                root,
                path,
                sha256: content.map(|value| hex::encode(Sha256::digest(value))),
            })
        })
        .collect()
}
fn desired(paths: &KedvioPaths, roots: &[PathBuf], ids: &[String]) -> Result<McpEntry, Error> {
    if roots.is_empty()
        || roots.len() > 8
        || ids.len() > 64
        || ids.iter().any(|id| {
            id.len() != 64
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        })
    {
        return Err(Error::InvalidPlan);
    }
    let mut args = vec!["serve".into(), "--mcp".into()];
    for root in roots {
        private::directory(root, false)?;
        let root = root.canonicalize().map_err(|_| Error::UnsafePath)?;
        if root.starts_with(&paths.root) || paths.root.starts_with(&root) {
            return Err(Error::UnsafePath);
        }
        args.extend([
            "--root".into(),
            root.to_str().ok_or(Error::UnsafePath)?.into(),
        ]);
    }
    for id in ids {
        args.extend(["--artifact-id".into(), id.clone()]);
    }
    let executable = std::env::current_exe().map_err(|_| Error::Storage)?;
    let root = paths.root.canonicalize().map_err(|_| Error::UnsafePath)?;
    Ok(McpEntry {
        command: executable.to_str().ok_or(Error::UnsafePath)?.into(),
        args,
        base_args: vec![],
        env: BTreeMap::from([(
            "KEDVIO_ROOT".into(),
            root.to_str().ok_or(Error::UnsafePath)?.into(),
        )]),
        env_var: None,
    })
}
pub(super) fn preflight(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
) -> Result<Vec<Fingerprint>, Error> {
    let client = request.client().ok_or(Error::Unsupported)?;
    let mut fingerprints = content_fingerprints(paths, home, client)?;
    let adapter = adapter(paths, home, client);
    if adapter
        .read_mcp_entry("kedvio")
        .map_err(|_| Error::UnsafePath)?
        .is_some()
    {
        adapter
            .verified_entry("kedvio")
            .map_err(|_| Error::StalePlan)?;
    }
    if let ManagementRequest::ConnectMcp {
        workspace_roots,
        artifact_ids,
        ..
    } = request
    {
        desired(paths, workspace_roots, artifact_ids)?;
        for root in workspace_roots {
            let metadata = private::directory(root, false)?
                .metadata()
                .map_err(|_| Error::UnsafePath)?;
            fingerprints.push(Fingerprint {
                root: false,
                path: root.clone(),
                sha256: Some(format!("{}:{}", metadata.dev(), metadata.ino())),
            });
        }
    }
    Ok(fingerprints)
}
pub(super) fn effects(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
) -> Result<Vec<Effect>, Error> {
    let client = request.client().ok_or(Error::Unsupported)?;
    let mut effects=files(paths,home,client)?.into_iter().map(|(root,path)| Effect { path:if root {paths.root.join(path)} else {home.join(path)},change:"Update only the receipt-owned Kedvio MCP entry; preserve unrelated servers. Local handshake is not native-client invocation or authentication.".into(),network:false }).collect::<Vec<_>>();
    if let ManagementRequest::ConnectMcp {
        workspace_roots,
        artifact_ids,
        ..
    } = request
    {
        for root in workspace_roots {
            effects.push(Effect {path:root.clone(),change:"Grant read-only access to this explicit workspace while the client owns its stdio session".into(),network:false});
        }
        if !artifact_ids.is_empty() {
            effects.push(Effect {path:paths.artifacts.clone(),change:format!("Grant only {} explicit immutable artifact IDs; no directory-wide artifact access",artifact_ids.len()),network:false});
        }
    }
    Ok(effects)
}
pub(super) fn apply(
    paths: &KedvioPaths,
    home: &Path,
    request: &ManagementRequest,
    id: &str,
) -> Result<(), Error> {
    let before = preflight(paths, home, request)?;
    let adapter = adapter(paths, home, request.client().ok_or(Error::Unsupported)?);
    let entry = if let ManagementRequest::ConnectMcp {
        workspace_roots,
        artifact_ids,
        ..
    } = request
    {
        let entry = desired(paths, workspace_roots, artifact_ids)?;
        crate::commands::mcp::scoped::probe::check(&entry).map_err(|_| Error::Unsupported)?;
        Some(entry)
    } else {
        None
    };
    if Store::open(paths)?
        .read::<bool>("cancellations", id)?
        .unwrap_or(false)
    {
        return Err(Error::Cancelled);
    }
    if preflight(paths, home, request)? != before {
        return Err(Error::StalePlan);
    }
    if let Some(entry) = entry {
        adapter
            .write_mcp_entry("kedvio", &entry)
            .map_err(|_| Error::Storage)?;
        if adapter
            .verified_entry("kedvio")
            .map_err(|_| Error::Recovery)?
            != entry
        {
            return Err(Error::Recovery);
        }
    } else {
        adapter
            .remove_mcp_entry("kedvio")
            .map_err(|_| Error::Storage)?;
        if adapter
            .read_mcp_entry("kedvio")
            .map_err(|_| Error::Recovery)?
            .is_some()
        {
            return Err(Error::Recovery);
        }
    }
    Ok(())
}

fn valid_grants(paths: &KedvioPaths, entry: &McpEntry) -> bool {
    if !entry.args.starts_with(&["serve".into(), "--mcp".into()])
        || !(entry.args.len() - 2).is_multiple_of(2)
    {
        return false;
    }
    let mut roots = Vec::new();
    let mut ids = Vec::new();
    for pair in entry.args[2..].as_chunks::<2>().0 {
        match pair[0].as_str() {
            "--root" => roots.push(PathBuf::from(&pair[1])),
            "--artifact-id" => ids.push(pair[1].clone()),
            _ => return false,
        }
    }
    desired(paths, &roots, &ids).is_ok()
}

pub(super) fn inspect(paths: &KedvioPaths, home: &Path) -> Vec<Integration> {
    CLIENTS.into_iter().map(|client| {
        let adapter=adapter(paths,home,client);
        let state=(|| {
            let fingerprints=content_fingerprints(paths,home,client)?;
            let entry=adapter.read_mcp_entry("kedvio").map_err(|_|Error::UnsafePath)?;
            let Some(entry)=entry else { return Ok((if fingerprints[1].sha256.is_some(){ConfigurationStatus::Drifted}else{ConfigurationStatus::NotConfigured},false)); };
            if adapter.verified_entry("kedvio").is_err() { return Ok((ConfigurationStatus::Drifted,false)); }
            let current=std::env::current_exe().map_err(|_|Error::Storage)?;
            let expected_root=paths.root.canonicalize().map_err(|_|Error::UnsafePath)?;
            let bound=valid_grants(paths,&entry) && Path::new(&entry.command)==current && entry.args.starts_with(&["serve".into(),"--mcp".into()]) && entry.env.get("KEDVIO_ROOT").map(Path::new)==Some(expected_root.as_path());
            Ok::<_,Error>((if bound {ConfigurationStatus::Configured}else{ConfigurationStatus::Drifted},!bound))
        })();
        let (status,reconfigurable)=state.unwrap_or((ConfigurationStatus::Unavailable,false));
        let supported_actions=match status {ConfigurationStatus::NotConfigured=>vec!["connect-mcp".into()], ConfigurationStatus::Configured=>vec!["connect-mcp".into(),"disconnect-mcp".into()], ConfigurationStatus::Drifted if reconfigurable=>vec!["connect-mcp".into(),"disconnect-mcp".into()], _=>vec![]};
        Integration {client:client.id().into(),mechanism:"scoped_mcp".into(),status,enabled:None,reconfigurable,reason:"Scoped server configuration only; client invocation, authentication and activity are not established".into(),activity:None,supported_actions}
    }).collect()
}
