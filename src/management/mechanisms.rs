//! Compares supported registrations with expected managed content.

use super::{models::ConfigurationStatus, read};
use crate::core::paths::KedvioPaths;
use serde_json::Value;
use std::path::Path;
type State = (ConfigurationStatus, &'static str);

pub(super) fn claude(paths: &KedvioPaths, home: &Path) -> State {
    use ConfigurationStatus::*;
    let receipt = json(
        &paths.receipts,
        "claude_code_hook_kedvio-output-optimizer.json",
    );
    let settings = json(home, ".claude/settings.json");
    let (receipt, settings) = match (receipt, settings) {
        (Ok(receipt), Ok(settings)) => (receipt, settings),
        _ => {
            return (
                Unavailable,
                "Hook registration could not be safely inspected",
            );
        }
    };
    if receipt.is_none() && settings.is_none() {
        return (NotConfigured, "No managed hook found");
    }
    let Ok(hook) = crate::commands::optimize::optimizer_hook_spec() else {
        return (Unavailable, "Expected hook could not be resolved");
    };
    let mut command = serde_json::json!({"type":"command", "command":hook.command});
    if let Some(timeout) = hook.timeout {
        command["timeout"] = timeout.into();
    }
    let expected = serde_json::json!({"matcher":hook.matcher,"hooks":[command]});
    let registered = settings
        .as_ref()
        .and_then(|v| v.get("hooks"))
        .and_then(|v| v.get(&hook.event))
        .and_then(Value::as_array)
        .is_some_and(|v| v.contains(&expected));
    let owned = receipt.as_ref().is_some_and(|v| {
        v.get("event").and_then(Value::as_str) == Some(&hook.event)
            && v.get("entry") == Some(&expected)
    });
    if registered && owned {
        (
            Configured,
            "Owned Bash hook registration matches; execution is not observed",
        )
    } else if receipt.is_some() || registered {
        (Drifted, "Hook registration and owned receipt differ")
    } else {
        (NotConfigured, "No owned optimizer hook found")
    }
}

pub(super) fn opencode(paths: &KedvioPaths, home: &Path) -> State {
    use ConfigurationStatus::*;
    let receipt = json(
        &paths.receipts,
        "opencode_plugin_kedvio-output-optimizer.json",
    );
    let source = read::bounded(
        home,
        Path::new(".config/opencode/plugins/kedvio-output-optimizer.js"),
    );
    let (receipt, source) = match (receipt, source) {
        (Ok(receipt), Ok(source)) => (receipt, source),
        _ => {
            return (
                Unavailable,
                "Plugin registration could not be safely inspected",
            );
        }
    };
    match (receipt, source) {
        (None, None) => (NotConfigured, "No managed output plugin found"),
        (Some(receipt), Some(source))
            if source == crate::clients::opencode::OPENCODE_OPTIMIZER_PLUGIN_JS.as_bytes()
                && serde_json::to_value(
                    crate::commands::optimize::opencode_optimizer_plugin_addon(),
                )
                .ok()
                .as_ref()
                    == Some(&receipt) =>
        {
            (
                Configured,
                "Owned output plugin matches; execution is not observed",
            )
        }
        _ => (Drifted, "Output plugin and owned receipt differ"),
    }
}

fn json(base: &Path, path: &str) -> Result<Option<Value>, ()> {
    read::bounded(base, Path::new(path))
        .map_err(|_| ())?
        .map(|bytes| serde_json::from_slice(&bytes).map_err(|_| ()))
        .transpose()
}
