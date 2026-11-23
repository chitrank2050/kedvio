//! Passive inspection; never invokes clients, providers or mutation paths.

use super::models::{ConfigurationStatus, Consent, Inspection, Integration};
use crate::core::{error::KedvioError, paths::KedvioPaths};
use std::path::Path;

/// Inspects managed state without creating directories or launching clients.
///
/// # Errors
/// Returns an error when the running executable cannot be identified.
pub fn inspect(paths: &KedvioPaths, home: &Path) -> Result<Inspection, KedvioError> {
    let mut integrations: Vec<Integration> = [
        ("claude", "output_hook"),
        ("codex", "managed_guidance"),
        ("opencode", "output_plugin"),
    ]
    .into_iter()
    .map(|(client, mechanism)| Integration {
        client: client.into(),
        mechanism: mechanism.into(),
        status: ConfigurationStatus::NotConfigured,
        enabled: None,
        reconfigurable: false,
        reason: "No managed configuration found".into(),
        activity: None,
        supported_actions: vec![],
    })
    .collect();
    let enabled = match super::read::bounded(&paths.root, Path::new("optimizer.enabled")) {
        Ok(None) => Some(false),
        Ok(Some(bytes)) if bytes == b"enabled\n" => Some(true),
        _ => None,
    };
    for integration in &mut integrations {
        integration.enabled = enabled;
    }
    let (status, reason, reconfigurable) = super::mechanisms::claude(paths, home);
    integrations[0].status = status;
    integrations[0].reason = reason.into();
    integrations[0].reconfigurable = reconfigurable;
    let (status, reason, reconfigurable) = super::mechanisms::opencode(paths, home);
    integrations[2].status = status;
    integrations[2].reason = reason.into();
    integrations[2].reconfigurable = reconfigurable;
    let (status, reason) = guidance(home);
    integrations[1].status = status;
    integrations[1].reason = reason.into();
    #[cfg(unix)]
    for item in &mut integrations {
        item.supported_actions = match item.status {
            ConfigurationStatus::NotConfigured => vec!["enable-optimizer".into()],
            ConfigurationStatus::Drifted if item.reconfigurable => {
                vec!["enable-optimizer".into(), "disable-optimizer".into()]
            }
            ConfigurationStatus::Configured => {
                vec!["enable-optimizer".into(), "disable-optimizer".into()]
            }
            _ => vec![],
        };
    }
    #[cfg(unix)]
    integrations.extend(super::mcp::inspect(paths, home));
    Ok(Inspection {
        schema: 1,
        core_version: env!("CARGO_PKG_VERSION").into(),
        executable: std::env::current_exe()?,
        root: paths.root.clone(),
        management_schema: if cfg!(unix) { Some(1) } else { None },
        management_actions: if cfg!(unix) {
            let mut actions = vec![
                "install-core",
                "link-terminal",
                "setup-client",
                "query-tools",
                "query-outline",
                "query-map",
                "query-learn-preview",
                "query-benchmark",
                "apply-learned-rules",
                "query-measurement-settings",
                "query-storage",
                "query-artifact",
                "set-output-recording",
                "enable-transcript-accounting",
                "disable-transcript-accounting",
                "refresh-transcript-accounting",
                "reset-measurements",
                "prune-measurements",
                "prune-artifacts",
                "install-tool",
                "update-tool",
                "update-all",
                "repair-tool",
                "rollback-tool",
                "remove-tool",
                "remove-all-managed",
            ];
            if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
                actions.push("install-release");
            }
            actions.into_iter().map(String::from).collect()
        } else {
            vec![]
        },
        #[cfg(unix)]
        operations: super::apply::recent(paths, home).ok(),
        cache_schema: 1,
        integrations,
        consent: Consent {
            ordinary: ordinary_consent(paths).into(),
            claude: transcript_consent(paths, "transcripts-claude/snapshot.json", "claude").into(),
            codex: transcript_consent(paths, "transcripts/snapshot.json", "codex").into(),
        },
    })
}

fn guidance(home: &Path) -> (ConfigurationStatus, &'static str) {
    use ConfigurationStatus::*;
    let bytes = match super::read::bounded(home, Path::new(".codex/AGENTS.md")) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return (NotConfigured, "No managed guidance found"),
        Err(_) => return (Unavailable, "Guidance could not be safely inspected"),
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return (Unavailable, "Guidance encoding is unavailable");
    };
    use crate::clients::instructions::{
        MANAGED_BEGIN_PREFIX, MANAGED_END_PREFIX, read_managed_instructions, tool_instructions,
        update_tool_instructions,
    };
    use crate::commands::optimize::CODEX_OPTIMIZER_INSTRUCTIONS as EXPECTED;

    if text.matches(MANAGED_BEGIN_PREFIX).count() > 1
        || text.matches(MANAGED_END_PREFIX).count() > 1
    {
        return (Drifted, "Managed guidance blocks are ambiguous");
    }
    let Some(body) = read_managed_instructions(text) else {
        return if text.contains(MANAGED_BEGIN_PREFIX) || text.contains(MANAGED_END_PREFIX) {
            (Drifted, "Managed guidance block is incomplete")
        } else {
            (NotConfigured, "No managed guidance found")
        };
    };
    if update_tool_instructions(&body, "optimizer", EXPECTED, true).is_err() {
        return (
            Drifted,
            "Optimizer guidance differs; user content preserved",
        );
    }
    if tool_instructions(&body, "optimizer", None).is_some() || body.trim() == EXPECTED.trim() {
        (
            Configured,
            "Managed guidance matches; agent use is not observed",
        )
    } else if body.trim().is_empty() || body.contains("<!-- BEGIN KEDVIO TOOL ") {
        (NotConfigured, "No optimizer guidance found")
    } else {
        (Drifted, "Managed guidance differs; user content preserved")
    }
}

fn ordinary_consent(paths: &KedvioPaths) -> &'static str {
    match super::read::bounded(&paths.root, Path::new("metrics.enabled")) {
        Ok(None) => "not_enabled",
        Ok(Some(bytes)) if bytes == b"enabled\n" => "enabled",
        _ => "unavailable",
    }
}

fn transcript_consent(paths: &KedvioPaths, relative: &str, client: &str) -> &'static str {
    let bytes = match super::read::bounded(&paths.root, Path::new(relative)) {
        Ok(None) => return "not_enabled",
        Ok(Some(bytes)) => bytes,
        Err(_) => return "unavailable",
    };
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return "unavailable";
    };
    if value.get("schema").and_then(serde_json::Value::as_u64) != Some(1)
        || value
            .get("client")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("codex")
            != client
    {
        return "unavailable";
    }
    match value.get("enabled").and_then(serde_json::Value::as_bool) {
        Some(true) => "enabled",
        Some(false) => "disabled",
        None => "unavailable",
    }
}
