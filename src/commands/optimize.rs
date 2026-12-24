//! Explicit controls for the experimental output optimizer for Claude Code, OpenCode and Codex.

use crate::clients::{
    ClaudeCodeAdapter, ClientAdapter, CodexAdapter, HookSpec, OpenCodeAdapter, PluginAddon,
};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

const HOOK_ID: &str = "kedvio-output-optimizer";

/// Managed instruction text inserted into Codex `AGENTS.md` for proactive token optimization.
pub const CODEX_OPTIMIZER_INSTRUCTIONS: &str = "\
Before source reads use codebase-memory or Serena symbol/call-site discovery when available. If no index exists, use narrow `rg` searches rather than indexing the whole repository solely for a small task.\n\n\
For files over 150 lines, run `kedvio outline <path>` before inspecting explicit line slices. If Kedvio is unavailable, use an available symbol outline or scoped search. Avoid broad repository scans and unbounded output.";

fn optimizer_receipt_path(paths: &KedvioPaths) -> std::path::PathBuf {
    paths
        .receipts
        .join("claude_code_hook_kedvio-output-optimizer.json")
}

/// Returns the plugin addon specification for the OpenCode output optimizer plugin.
pub fn opencode_optimizer_plugin_addon() -> PluginAddon {
    PluginAddon {
        id: "kedvio-output-optimizer".to_string(),
        name: "Kedvio Output Optimizer".to_string(),
        version: "0.1.0".to_string(),
        client: "opencode".to_string(),
        marketplace: None,
        plugin_ref: Some(crate::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS.to_string()),
    }
}

/// Builds an output plugin pinned to this executable and the selected core root.
///
/// # Errors
/// Fails when executable identity or literal path encoding is unavailable.
pub fn opencode_optimizer_plugin_addon_for(
    paths: &KedvioPaths,
) -> Result<PluginAddon, KedvioError> {
    let executable = std::env::current_exe()?;
    let root = serde_json::to_string(&paths.root)?;
    let binary = serde_json::to_string(&executable)?;
    let source = crate::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS;
    let root_line = r#"const baseDir = process.env.KEDVIO_ROOT || path.join(os.homedir(), "Library", "Application Support", "Kedvio");"#;
    let bin_line = r#"const kedvioBin = process.env.KEDVIO_METRICS_BIN || "kedvio";"#;
    if !source.contains(root_line) || !source.contains(bin_line) {
        return Err(KedvioError::Other(
            "optimizer template bindings are unavailable".into(),
        ));
    }
    let source = source
        .replace(root_line, "const baseDir = KEDVIO_MANAGED_ROOT;")
        .replace(bin_line, "const kedvioBin = KEDVIO_MANAGED_BIN;");
    let mut addon = opencode_optimizer_plugin_addon();
    addon.plugin_ref = Some(format!(
        "const KEDVIO_MANAGED_ROOT = {root};\nconst KEDVIO_MANAGED_BIN = {binary};\n{source}"
    ));
    Ok(addon)
}

/// Whether the OpenCode plugin is one Kedvio wrote, unedited, whose code differs from this version's.
/// The two lines binding it to an executable and a state root are not part of its version.
pub(crate) fn opencode_plugin_outdated(
    paths: &KedvioPaths,
    receipt: &std::path::Path,
    plugin: &std::path::Path,
) -> bool {
    fn code(source: &str) -> String {
        source
            .lines()
            .filter(|line| !line.starts_with("const KEDVIO_MANAGED_"))
            .collect::<Vec<_>>()
            .join("\n")
    }
    let installed = std::fs::read_to_string(plugin).ok();
    let owned = std::fs::read(receipt)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<PluginAddon>(&bytes).ok())
        .and_then(|addon| addon.plugin_ref);
    let current = opencode_optimizer_plugin_addon_for(paths)
        .ok()
        .and_then(|addon| addon.plugin_ref);
    match (installed, owned, current) {
        (Some(installed), Some(owned), Some(current)) => {
            installed == owned && code(&installed) != code(&current)
        }
        _ => false,
    }
}

/// Applies a user-selected optimizer action.
pub fn run(paths: &KedvioPaths, action: crate::cli::OptimizeCommand) -> Result<(), KedvioError> {
    match action {
        crate::cli::OptimizeCommand::Status => crate::commands::inspect::run(paths, false)?,
        crate::cli::OptimizeCommand::Enable { client } => {
            if client.eq_ignore_ascii_case("claude") || client.eq_ignore_ascii_case("claude-code") {
                enable_claude(paths)?;
                println!("Experimental Claude Code Bash output optimization enabled.");
                println!(
                    "Original stdout is retained in private local artifacts for recovery and may contain sensitive content."
                );
                println!("Old ones are deleted automatically; see `kedvio artifacts limits`.");
                println!("Turn it off with `kedvio optimize disable --client claude`.");
            } else if client.eq_ignore_ascii_case("opencode") {
                enable_opencode(paths)?;
                println!("Experimental OpenCode tool output optimization plugin enabled.");
                println!("Turn it off with `kedvio optimize disable --client opencode`.");
            } else if client.eq_ignore_ascii_case("codex") {
                enable_codex(paths)?;
                println!("Codex proactive optimization enabled (instructions added to AGENTS.md).");
                println!("Turn it off with `kedvio optimize disable --client codex`.");
            } else {
                return Err(KedvioError::Other(
                    "the optimizer supports --client claude, --client opencode, or --client codex"
                        .into(),
                ));
            }
        }
        crate::cli::OptimizeCommand::Disable { client } => {
            if let Some(client) = client {
                let home = directories::BaseDirs::new().ok_or_else(|| {
                    KedvioError::Other("could not resolve user home directory".into())
                })?;
                crate::management::optimizer::disable_client(paths, home.home_dir(), &client)?;
                println!(
                    "Output optimization is off for {}.",
                    crate::clients::display_names(&[crate::clients::normalize_client_id(&client)])
                );
            } else {
                let _lock = crate::state::lock::StateLock::acquire(&paths.lock)?;
                disable(paths)?;
                println!("Output optimization is off for every agent.");
            }
            println!("Outputs saved so far are kept.");
        }
    }
    Ok(())
}

/// Processes an internal client hook. Unsupported or invalid input is a no-op.
pub fn hook(paths: &KedvioPaths) {
    crate::optimizer::run_claude_hook(paths, std::io::stdin(), std::io::stdout());
}

fn enable_claude(paths: &KedvioPaths) -> Result<(), KedvioError> {
    enable_selected(paths, "claude")
}
fn enable_opencode(paths: &KedvioPaths) -> Result<(), KedvioError> {
    enable_selected(paths, "opencode")
}
fn enable_selected(paths: &KedvioPaths, client: &str) -> Result<(), KedvioError> {
    let home = directories::BaseDirs::new()
        .ok_or_else(|| KedvioError::Other("could not resolve user home directory".into()))?;
    crate::management::optimizer::enable_client(paths, home.home_dir(), client)
}

/// Enables the optimizer plugin for OpenCode using the specified adapter and plugin addon.
pub fn enable_opencode_with(
    paths: &KedvioPaths,
    adapter: &OpenCodeAdapter,
    addon: &PluginAddon,
) -> Result<(), KedvioError> {
    adapter.install_plugin(addon)?;
    if let Err(error) = crate::config::atomic_write(&paths.optimizer_enabled, b"enabled\n") {
        let _ = adapter.remove_plugin(addon);
        return Err(error.into());
    }
    Ok(())
}

fn enable_codex(paths: &KedvioPaths) -> Result<(), KedvioError> {
    enable_selected(paths, "codex")
}

/// Enables the optimizer instructions for Codex using the specified adapter.
pub fn enable_codex_with(paths: &KedvioPaths, adapter: &CodexAdapter) -> Result<(), KedvioError> {
    let was_enabled = adapter.read_managed_instructions().is_some_and(|body| {
        crate::clients::instructions::tool_instructions(&body, "optimizer", None).is_some()
            || body.trim() == CODEX_OPTIMIZER_INSTRUCTIONS.trim()
    });
    adapter.write_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)?;
    if let Err(error) = crate::config::atomic_write(&paths.optimizer_enabled, b"enabled\n") {
        if !was_enabled {
            let _ = adapter.remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS);
        }
        return Err(error.into());
    }
    Ok(())
}

fn disable(paths: &KedvioPaths) -> Result<(), KedvioError> {
    // Clearing the marker stops the Claude Code hook even if a removal below fails.
    match std::fs::remove_file(&paths.optimizer_enabled) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    let base_dirs = directories::BaseDirs::new()
        .ok_or_else(|| KedvioError::Other("could not resolve user home directory".into()))?;
    let home = base_dirs.home_dir();
    // An agent that holds nothing of ours counts as off, however its files are set up. These
    // reads follow symlinks, so guidance or a hook in a linked settings file is still found.
    let holds = |path: &str, ours: &str| match std::fs::read(home.join(path)) {
        Ok(text) => Ok(String::from_utf8_lossy(&text).contains(ours)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(KedvioError::Io(error)),
    };
    let claude = || {
        if optimizer_receipt_path(paths).exists()
            || holds(".claude/settings.json", "optimize-hook")?
        {
            let adapter = ClaudeCodeAdapter::new(home.to_path_buf(), paths.receipts.clone());
            disable_with(paths, &adapter, &optimizer_hook_spec_for(paths)?)?;
        }
        Ok(())
    };
    let codex = || {
        if holds(".codex/AGENTS.md", CODEX_OPTIMIZER_INSTRUCTIONS.trim())?
            || holds(".codex/AGENTS.md", "KEDVIO TOOL optimizer")?
        {
            CodexAdapter::new(home.to_path_buf(), paths.receipts.clone())
                .remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)?;
        }
        Ok(())
    };
    let opencode = || {
        OpenCodeAdapter::new(home.to_path_buf(), paths.receipts.clone())
            .remove_plugin(&opencode_optimizer_plugin_addon())
    };
    let results: [(&str, Result<(), KedvioError>); 3] = [
        ("claude", claude()),
        ("codex", codex()),
        ("opencode", opencode()),
    ];
    let failures: Vec<_> = results
        .into_iter()
        .filter_map(|(client, result)| {
            let name = crate::clients::display_names(&[client.to_string()]);
            result.err().map(|error| format!("{name}: {error}"))
        })
        .collect();
    if failures.is_empty() {
        Ok(())
    } else {
        Err(KedvioError::Other(format!(
            "output optimization could not be removed everywhere. {}",
            failures.join(". ")
        )))
    }
}

/// Enables the optimizer hook using the specified adapter and hook specification.
pub fn enable_with(
    paths: &KedvioPaths,
    adapter: &ClaudeCodeAdapter,
    hook: &HookSpec,
) -> Result<(), KedvioError> {
    adapter.install_hook(hook)?;
    if !hook_registration_matches(paths, adapter, hook) {
        let _ = std::fs::remove_file(&paths.optimizer_enabled);
        return Err(KedvioError::Other(
            "Claude Code preserved a customized or missing optimizer hook; the optimizer remains disabled and its receipt was retained for inspection".into(),
        ));
    }
    if let Err(error) = crate::config::atomic_write(&paths.optimizer_enabled, b"enabled\n") {
        let _ = adapter.remove_hook(hook);
        return Err(error.into());
    }
    Ok(())
}

fn hook_registration_matches(
    paths: &KedvioPaths,
    adapter: &ClaudeCodeAdapter,
    hook: &HookSpec,
) -> bool {
    let desired_hook = {
        let mut command = serde_json::json!({
            "type": "command",
            "command": hook.command,
        });
        if let Some(timeout) = hook.timeout {
            command["timeout"] = serde_json::json!(timeout);
        }
        serde_json::json!({
            "matcher": hook.matcher,
            "hooks": [command],
        })
    };
    let Ok(receipt_text) = std::fs::read_to_string(optimizer_receipt_path(paths)) else {
        return false;
    };
    let Ok(receipt) = serde_json::from_str::<serde_json::Value>(&receipt_text) else {
        return false;
    };
    if receipt.get("event").and_then(serde_json::Value::as_str) != Some(&hook.event)
        || receipt.get("entry") != Some(&desired_hook)
    {
        return false;
    }

    let settings_path = adapter
        .managed_files()
        .into_iter()
        .find(|path| path.file_name().is_some_and(|name| name == "settings.json"));
    let Some(settings_path) = settings_path else {
        return false;
    };
    let Ok(settings_text) = std::fs::read_to_string(settings_path) else {
        return false;
    };
    let Ok(settings) = serde_json::from_str::<serde_json::Value>(&settings_text) else {
        return false;
    };
    settings
        .get("hooks")
        .and_then(|hooks| hooks.get(&hook.event))
        .and_then(serde_json::Value::as_array)
        .is_some_and(|entries| entries.contains(&desired_hook))
}

/// Disables the optimizer hook using the specified adapter and hook specification.
pub fn disable_with(
    paths: &KedvioPaths,
    adapter: &dyn ClientAdapter,
    hook: &HookSpec,
) -> Result<(), KedvioError> {
    let marker_result = match std::fs::remove_file(&paths.optimizer_enabled) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(KedvioError::Io(error)),
    };
    let hook_result = adapter.remove_hook(hook);
    let receipt_result = if optimizer_receipt_path(paths).exists() {
        Err(KedvioError::Other(
            "optimizer marker cleared, but its Claude Code hook could not be confirmed removed; its receipt was retained for manual inspection".into(),
        ))
    } else {
        Ok(())
    };
    marker_result.and(hook_result).and(receipt_result)
}

/// Disables the optimizer and removes its managed client hooks/plugins during full uninstall.
pub fn uninstall(paths: &KedvioPaths, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
    let opencode_result = adapters
        .iter()
        .find(|adapter| adapter.id() == "opencode")
        .map_or(Ok(()), |adapter| {
            adapter.remove_plugin(&opencode_optimizer_plugin_addon())
        });
    let codex_result = adapters
        .iter()
        .find(|adapter| adapter.id() == "codex")
        .map_or(Ok(()), |adapter| {
            adapter.remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)
        });

    let hook = optimizer_hook_spec_for(paths)?;
    let Some(adapter) = adapters.iter().find(|adapter| adapter.id() == "claude") else {
        let marker_result = match std::fs::remove_file(&paths.optimizer_enabled) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(KedvioError::Io(error)),
        };
        let receipt = optimizer_receipt_path(paths);
        let hook_result = if receipt.exists() {
            Err(KedvioError::Other(
                "Claude Code adapter is required to remove the optimizer hook".into(),
            ))
        } else {
            Ok(())
        };
        return opencode_result
            .and(codex_result)
            .and(marker_result)
            .and(hook_result);
    };
    let hook_result = disable_with(paths, *adapter, &hook);
    opencode_result.and(codex_result).and(hook_result)
}

/// Returns the hook specification for the Claude Code output optimizer.
///
/// # Errors
///
/// Returns [`KedvioError`] if resolving the current executable fails.
pub fn optimizer_hook_spec() -> Result<HookSpec, KedvioError> {
    optimizer_hook_spec_for(&KedvioPaths::new()?)
}

/// Builds a hook command bound to the selected state root and executable.
///
/// # Errors
/// Fails if the running executable cannot be resolved.
pub fn optimizer_hook_spec_for(paths: &KedvioPaths) -> Result<HookSpec, KedvioError> {
    let executable = std::env::current_exe().map_err(|error| {
        KedvioError::Other(format!("could not resolve Kedvio executable: {error}"))
    })?;
    let executable = shell_quote(
        executable
            .to_str()
            .ok_or_else(|| KedvioError::Other("client executable requires a UTF-8 path".into()))?,
    );
    Ok(HookSpec {
        id: HOOK_ID.into(),
        name: "Kedvio experimental output optimizer".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        client: "claude".into(),
        matcher: "Bash".into(),
        event: "PostToolUse".into(),
        command: format!(
            "env KEDVIO_ROOT={} {executable} optimize-hook",
            shell_quote(paths.root.to_str().ok_or_else(|| KedvioError::Other(
                "client state root requires a UTF-8 path".into()
            ))?)
        ),
        timeout: Some(2),
    })
}

pub(crate) fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn enable_then_disable_codex_managed_instructions() {
        let directory = tempfile::tempdir().expect("tempdir");
        let client_home = directory.path().join("home");
        let paths = KedvioPaths::from_root(directory.path().join("kedvio"));
        let adapter = CodexAdapter::new(client_home.clone(), paths.receipts.clone());

        enable_codex_with(&paths, &adapter).expect("enable codex");
        assert!(paths.optimizer_enabled.is_file());
        let instructions = adapter.read_managed_instructions();
        assert!(instructions.is_some());
        assert!(instructions.unwrap().contains("outline"));

        adapter
            .remove_tool_instructions("optimizer", CODEX_OPTIMIZER_INSTRUCTIONS)
            .expect("remove instructions");
        assert!(adapter.read_managed_instructions().is_none());
    }

    #[test]
    fn shell_quotes_executable_paths() {
        assert_eq!(shell_quote("/tmp/kedvio"), "'/tmp/kedvio'");
        assert_eq!(
            shell_quote("/tmp/user's/kedvio"),
            "'/tmp/user'\\''s/kedvio'"
        );
    }

    #[test]
    fn enable_then_disable_restores_the_direct_client_path() {
        let directory = tempfile::tempdir().expect("tempdir");
        let client_home = directory.path().join("home");
        let paths = KedvioPaths::from_root(directory.path().join("kedvio"));
        let adapter = ClaudeCodeAdapter::new(client_home.clone(), paths.receipts.clone());
        let hook = HookSpec {
            id: HOOK_ID.into(),
            name: "Optimizer".into(),
            version: "0.1.0".into(),
            client: "claude".into(),
            matcher: "Bash".into(),
            event: "PostToolUse".into(),
            command: "kedvio optimize-hook".into(),
            timeout: Some(2),
        };

        enable_with(&paths, &adapter, &hook).expect("enable");
        assert!(paths.optimizer_enabled.is_file());
        let settings_path = client_home.join(".claude/settings.json");
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&settings_path).expect("settings after enable"))
                .expect("settings JSON");
        assert_eq!(settings["hooks"]["PostToolUse"][0]["matcher"], "Bash");

        disable_with(&paths, &adapter, &hook).expect("disable");
        assert!(!paths.optimizer_enabled.exists());
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(settings_path).expect("settings after disable"))
                .expect("settings JSON");
        assert!(settings["hooks"].get("PostToolUse").is_none());
    }

    #[test]
    fn disable_reports_and_retains_receipt_for_a_modified_hook() {
        let directory = tempfile::tempdir().expect("tempdir");
        let client_home = directory.path().join("home");
        let paths = KedvioPaths::from_root(directory.path().join("kedvio"));
        let adapter = ClaudeCodeAdapter::new(client_home.clone(), paths.receipts.clone());
        let hook = HookSpec {
            id: HOOK_ID.into(),
            name: "Optimizer".into(),
            version: "0.1.0".into(),
            client: "claude".into(),
            matcher: "Bash".into(),
            event: "PostToolUse".into(),
            command: "kedvio optimize-hook".into(),
            timeout: Some(2),
        };
        enable_with(&paths, &adapter, &hook).expect("enable");

        let settings_path = client_home.join(".claude/settings.json");
        let mut settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&settings_path).expect("settings"))
                .expect("settings JSON");
        settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"] =
            serde_json::Value::String("customized-kedvio-command".into());
        std::fs::write(
            &settings_path,
            serde_json::to_vec(&settings).expect("serialize settings"),
        )
        .expect("customize hook");

        let result = disable_with(&paths, &adapter, &hook);

        assert!(result.is_err(), "customized hook must be reported");
        assert!(!paths.optimizer_enabled.exists());
        assert!(optimizer_receipt_path(&paths).exists());
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(settings_path).expect("settings after disable"))
                .expect("settings JSON");
        assert_eq!(
            settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"], "customized-kedvio-command",
            "cleanup must preserve user edits"
        );
    }

    #[test]
    fn enable_keeps_optimizer_disabled_when_existing_hook_was_modified() {
        let directory = tempfile::tempdir().expect("tempdir");
        let client_home = directory.path().join("home");
        let paths = KedvioPaths::from_root(directory.path().join("kedvio"));
        let adapter = ClaudeCodeAdapter::new(client_home.clone(), paths.receipts.clone());
        let hook = HookSpec {
            id: HOOK_ID.into(),
            name: "Optimizer".into(),
            version: "0.1.0".into(),
            client: "claude".into(),
            matcher: "Bash".into(),
            event: "PostToolUse".into(),
            command: "kedvio optimize-hook".into(),
            timeout: Some(2),
        };
        enable_with(&paths, &adapter, &hook).expect("initial enable");
        let settings_path = client_home.join(".claude/settings.json");
        let mut settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&settings_path).expect("settings"))
                .expect("settings JSON");
        settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"] =
            serde_json::Value::String("customized-kedvio-command".into());
        std::fs::write(
            &settings_path,
            serde_json::to_vec(&settings).expect("serialize settings"),
        )
        .expect("customize hook");

        let result = enable_with(&paths, &adapter, &hook);

        assert!(
            result.is_err(),
            "customized hook must not enable the optimizer"
        );
        assert!(!paths.optimizer_enabled.exists());
        assert!(optimizer_receipt_path(&paths).exists());
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(settings_path).expect("settings after enable"))
                .expect("settings JSON");
        assert_eq!(
            settings["hooks"]["PostToolUse"][0]["hooks"][0]["command"], "customized-kedvio-command",
            "enable must preserve user edits"
        );
    }
}
