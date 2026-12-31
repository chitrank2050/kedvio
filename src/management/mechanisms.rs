//! Compares supported registrations with expected managed content.

use super::{models::ConfigurationStatus, read};
use crate::core::paths::KedvioPaths;
use serde_json::Value;
use std::path::Path;
type State = (ConfigurationStatus, &'static str, bool);

pub(super) fn claude(paths: &KedvioPaths, home: &Path) -> State {
    use ConfigurationStatus::*;
    let receipt = json(
        &paths.receipts,
        "claude_code_hook_kedvio-output-optimizer.json",
    );
    let settings = parsed(read::in_home(home, Path::new(".claude/settings.json")));
    let (receipt, settings) = match (receipt, settings) {
        (Ok(receipt), Ok(settings)) => (receipt, settings),
        _ => {
            return (
                Unavailable,
                "Hook registration could not be safely inspected",
                false,
            );
        }
    };
    if receipt.is_none() && settings.is_none() {
        return (NotConfigured, "No managed hook found", false);
    }
    let Ok(hook) = crate::commands::optimize::optimizer_hook_spec_for(paths) else {
        return (Unavailable, "Expected hook could not be resolved", false);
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
            false,
        )
    } else if receipt.as_ref().is_some_and(|r| {
        r.get("event").and_then(Value::as_str) == Some("PostToolUse")
            && r.get("entry").is_some_and(|entry| {
                settings
                    .as_ref()
                    .and_then(|v| v.get("hooks"))
                    .and_then(|v| v.get("PostToolUse"))
                    .and_then(Value::as_array)
                    .is_some_and(|entries| entries.contains(entry))
            })
    }) {
        (
            Drifted,
            "Owned hook requires explicit rebinding to the selected core",
            true,
        )
    } else if receipt.is_some() || registered {
        (Drifted, "Hook registration and owned receipt differ", false)
    } else {
        (NotConfigured, "No owned optimizer hook found", false)
    }
}

pub(super) fn opencode(paths: &KedvioPaths, home: &Path) -> State {
    use ConfigurationStatus::*;
    let receipt = json(
        &paths.receipts,
        "opencode_plugin_kedvio-output-optimizer.json",
    );
    let source = read::in_home(
        home,
        Path::new(".config/opencode/plugins/kedvio-output-optimizer.js"),
    );
    let (receipt, source) = match (receipt, source) {
        (Ok(r), Ok(s)) => (r, s),
        _ => {
            return (
                Unavailable,
                "Plugin registration could not be safely inspected",
                false,
            );
        }
    };
    let (receipt, source) = match (receipt, source) {
        (None, None) => return (NotConfigured, "No managed output plugin found", false),
        (Some(r), Some(s)) => (r, s),
        _ => return (Drifted, "Output plugin and owned receipt differ", false),
    };
    let Ok(expected) = crate::commands::optimize::opencode_optimizer_plugin_addon_for(paths) else {
        return (
            Unavailable,
            "Expected plugin bindings are unavailable",
            false,
        );
    };
    if source == expected.plugin_ref.as_deref().unwrap_or("").as_bytes()
        && serde_json::to_value(&expected).ok().as_ref() == Some(&receipt)
    {
        return (
            Configured,
            "Owned output plugin matches the selected core; execution is not observed",
            false,
        );
    }
    let owned = receipt.get("id").and_then(Value::as_str) == Some("kedvio-output-optimizer")
        && receipt.get("client").and_then(Value::as_str) == Some("opencode")
        && receipt
            .get("plugin_ref")
            .and_then(Value::as_str)
            .is_some_and(|body| body.as_bytes() == source);
    (
        Drifted,
        if owned {
            "Owned plugin requires explicit rebinding to the selected core"
        } else {
            "Output plugin and owned receipt differ"
        },
        owned,
    )
}

fn json(base: &Path, path: &str) -> Result<Option<Value>, ()> {
    parsed(read::bounded(base, Path::new(path)))
}

fn parsed(read: std::io::Result<Option<Vec<u8>>>) -> Result<Option<Value>, ()> {
    read.map_err(|_| ())?
        .map(|bytes| serde_json::from_slice(&bytes).map_err(|_| ()))
        .transpose()
}
