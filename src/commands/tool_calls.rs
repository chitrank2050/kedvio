//! Explicit controls for recording MCP tool calls through client hooks.
//!
//! `kedvio metrics tool-calls enable --client <claude|codex>` adds a `PostToolUse` hook for
//! `mcp__*` tools that runs `kedvio tool-call-hook`. The hook records the server, tool, response
//! size, duration and failure, never arguments or content, and only while metrics recording is
//! enabled. Codex skips a new hook until the user approves it; `kedvio doctor` and `tool-calls status`
//! report that.

use crate::cli::ToolCallsCommand;
use crate::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter, HookSpec};
use crate::commands::optimize::shell_quote;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::health::codex_hooks::Approval;
use crate::metrics::MetricsLedger;

/// Clients whose hooks can record tool calls.
pub const CLIENTS: [&str; 2] = ["claude", "codex"];

/// Applies a tool-call recording action.
///
/// # Errors
/// Fails for an unknown client, when recording is disabled on enable, or when a client's hooks
/// file cannot be written or does not hold the hook afterwards.
pub fn manage(paths: &KedvioPaths, action: ToolCallsCommand) -> Result<(), KedvioError> {
    let home = directories::BaseDirs::new()
        .ok_or_else(|| KedvioError::Other("could not resolve user home directory".into()))?
        .home_dir()
        .to_path_buf();
    manage_in(paths, &home, action)
}

/// [`manage`] against an explicit home directory holding the clients' configuration.
///
/// # Errors
/// As [`manage`].
pub fn manage_in(
    paths: &KedvioPaths,
    home: &std::path::Path,
    action: ToolCallsCommand,
) -> Result<(), KedvioError> {
    let home = home.to_path_buf();
    match action {
        ToolCallsCommand::Status { json } => {
            let recording = MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)?;
            let states: Vec<_> = CLIENTS
                .iter()
                .map(|client| (*client, registered(paths, &home, client)))
                .collect();
            // Codex runs its hook only once the user approves it, so ask Codex when it is in place.
            let codex_approval = states
                .iter()
                .any(|(client, on)| *client == "codex" && *on)
                .then(|| {
                    crate::health::codex_hooks::hook_approval(&crate::clients::folders::path(
                        &home, ".codex",
                    ))
                })
                .flatten();
            if json {
                let clients: serde_json::Map<_, _> = states
                    .iter()
                    .map(|(client, on)| ((*client).to_string(), serde_json::json!(on)))
                    .collect();
                let mut report =
                    serde_json::json!({"metrics_recording": recording, "clients": clients});
                if let Some(approval) = codex_approval {
                    report["codex_hook"] = serde_json::json!(approval.as_str());
                }
                println!("{report}");
            } else {
                if !recording {
                    println!(
                        "Metrics recording is disabled: installed hooks record nothing until `kedvio metrics enable`."
                    );
                }
                for (client, on) in states {
                    let approval = (client == "codex").then_some(codex_approval).flatten();
                    println!("{client}: {}", describe(on, recording, approval));
                }
            }
        }
        ToolCallsCommand::Enable { client } => {
            let client = client_id(&client)?;
            if !MetricsLedger::recording_enabled(&paths.metrics, &paths.metrics_lock)? {
                return Err(KedvioError::Other(
                    "metrics recording is disabled; run `kedvio metrics enable` first".into(),
                ));
            }
            let _lock = crate::clients::folders::lock(paths)?;
            enable(paths, &home, client)?;
            println!(
                "Recording MCP tool calls from {client}: server, tool, response size, duration and failures."
            );
            println!("Arguments and response content are never stored.");
            if client == "codex" {
                println!(
                    "Codex runs a new hook only after you approve it: use Review hooks in the Codex app's message box, or `/hooks` in the Codex CLI. `kedvio doctor` and `kedvio metrics tool-calls status` report it until then."
                );
            }
        }
        ToolCallsCommand::Disable { client } => {
            let _lock = crate::clients::folders::lock(paths)?;
            let selected = match client {
                Some(client) => vec![client_id(&client)?],
                None => CLIENTS.to_vec(),
            };
            for client in selected {
                disable(paths, &home, client)?;
                println!(
                    "Stopped recording MCP tool calls from {client}; recorded events were kept."
                );
            }
        }
    }
    Ok(())
}

/// One client's line in `tool-calls status`. `approval` is what Codex reported for its hook.
fn describe(on: bool, recording: bool, approval: Option<Approval>) -> &'static str {
    match (on, recording, approval) {
        (false, _, _) => "off",
        (true, _, Some(Approval::NotApproved)) => {
            "hook installed, waiting for approval in Codex (Review hooks in the Codex app, or /hooks in the Codex CLI)"
        }
        (true, _, Some(Approval::ChangedSinceApproval)) => {
            "hook changed since you approved it in Codex; approve it again (Review hooks in the Codex app, or /hooks in the Codex CLI)"
        }
        (true, _, Some(Approval::TurnedOff)) => {
            "hook installed, turned off in Codex; turn it on in Codex's hook settings or with /hooks in the Codex CLI"
        }
        (true, _, Some(Approval::NotListed)) => {
            "hook installed, but Codex doesn't list it; check that hooks are turned on in Codex"
        }
        (true, true, _) => "recording MCP tool calls",
        (true, false, _) => "hook installed, not recording",
    }
}

/// Removes every tool-call hook during a full uninstall, through the given adapters.
///
/// # Errors
/// Fails when a client's hooks file cannot be updated.
pub fn uninstall(paths: &KedvioPaths, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
    use crate::integrations::{remove_all, remove_hook};
    remove_all(
        adapters
            .iter()
            .filter(|adapter| CLIENTS.contains(&adapter.id()))
            .map(|adapter| {
                let specs = hook_specs(paths, adapter.id())?;
                remove_all(specs.iter().map(|spec| remove_hook(*adapter, spec)))
            }),
    )
}

/// Whether every tool-call hook for `client` is in place exactly as Kedvio wrote it.
pub fn registered(paths: &KedvioPaths, home: &std::path::Path, client: &str) -> bool {
    let Ok(specs) = hook_specs(paths, client) else {
        return false;
    };
    !specs.is_empty()
        && specs.iter().all(|spec| match client {
            "claude" => crate::config::hooks::registered(&claude(paths, home).hook_file(spec)),
            "codex" => crate::config::hooks::registered(&codex(paths, home).hook_file(spec)),
            _ => false,
        })
}

/// The hooks Kedvio installs for `client`: a `PostToolUse` hook, plus `PostToolUseFailure`
/// where the client reports failed calls separately.
///
/// # Errors
/// Fails when the running executable or state root has no UTF-8 path.
pub fn hook_specs(paths: &KedvioPaths, client: &str) -> Result<Vec<HookSpec>, KedvioError> {
    let executable = std::env::current_exe().map_err(|error| {
        KedvioError::Other(format!("could not resolve Kedvio executable: {error}"))
    })?;
    let executable = executable
        .to_str()
        .ok_or_else(|| KedvioError::Other("client executable requires a UTF-8 path".into()))?;
    let root = paths
        .root
        .to_str()
        .ok_or_else(|| KedvioError::Other("client state root requires a UTF-8 path".into()))?;
    let command = format!(
        "env KEDVIO_ROOT={} {} tool-call-hook --client {client}",
        shell_quote(root),
        shell_quote(executable)
    );
    let spec = |id: &str, event: &str| HookSpec {
        id: id.into(),
        name: "Kedvio MCP tool-call recording".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        client: client.into(),
        matcher: "mcp__.*".into(),
        event: event.into(),
        command: command.clone(),
        timeout: Some(5),
    };
    Ok(match client {
        "claude" => vec![
            spec("kedvio-tool-calls", "PostToolUse"),
            spec("kedvio-tool-call-failures", "PostToolUseFailure"),
        ],
        "codex" => vec![spec("kedvio-tool-calls", "PostToolUse")],
        _ => Vec::new(),
    })
}

fn enable(paths: &KedvioPaths, home: &std::path::Path, client: &str) -> Result<(), KedvioError> {
    let adapter = adapter(paths, home, client)?;
    let installed = hook_specs(paths, client)?
        .iter()
        .try_for_each(|spec| adapter.install_hook(spec));
    if let Err(error) = installed {
        // Never leave half of the hooks behind.
        let _ = disable(paths, home, client);
        return Err(error);
    }
    if !registered(paths, home, client) {
        let _ = disable(paths, home, client);
        return Err(KedvioError::Other(format!(
            "{client} kept a customized or missing tool-call hook; recording was not enabled"
        )));
    }
    Ok(())
}

fn disable(paths: &KedvioPaths, home: &std::path::Path, client: &str) -> Result<(), KedvioError> {
    let adapter = adapter(paths, home, client)?;
    hook_specs(paths, client)?
        .iter()
        .try_for_each(|spec| adapter.remove_hook(spec))
}

fn client_id(client: &str) -> Result<&'static str, KedvioError> {
    match client.to_ascii_lowercase().as_str() {
        "claude" | "claude-code" => Ok("claude"),
        "codex" => Ok("codex"),
        _ => Err(KedvioError::Other(
            "tool-call recording supports --client claude or --client codex".into(),
        )),
    }
}

fn adapter(
    paths: &KedvioPaths,
    home: &std::path::Path,
    client: &str,
) -> Result<Box<dyn ClientAdapter>, KedvioError> {
    match client {
        "claude" => Ok(Box::new(claude(paths, home))),
        "codex" => Ok(Box::new(codex(paths, home))),
        _ => Err(KedvioError::Other(format!(
            "tool-call recording does not support client '{client}'"
        ))),
    }
}

fn claude(paths: &KedvioPaths, home: &std::path::Path) -> ClaudeCodeAdapter {
    ClaudeCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
}

fn codex(paths: &KedvioPaths, home: &std::path::Path) -> CodexAdapter {
    CodexAdapter::new(home.to_path_buf(), paths.receipts.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_line_follows_what_codex_reports() {
        assert_eq!(describe(false, true, None), "off");
        assert_eq!(describe(true, true, None), "recording MCP tool calls");
        assert_eq!(
            describe(true, true, Some(Approval::Approved)),
            "recording MCP tool calls"
        );
        assert_eq!(
            describe(true, false, Some(Approval::Approved)),
            "hook installed, not recording"
        );
        assert!(describe(true, true, Some(Approval::NotApproved)).contains("waiting for approval"));
        assert!(
            describe(true, false, Some(Approval::NotApproved)).contains("waiting for approval")
        );
        assert!(
            describe(true, true, Some(Approval::ChangedSinceApproval)).contains("approve it again")
        );
        assert!(describe(true, true, Some(Approval::TurnedOff)).contains("turned off in Codex"));
        assert!(describe(true, true, Some(Approval::NotListed)).contains("doesn't list it"));
    }
}
