//! Context7 verification and private credential onboarding through client adapters.

use super::McpClientAdapters;
use crate::{
    clients::{ClientAdapter, normalize_client_id},
    core::{error::KedvioError, paths::KedvioPaths},
};

fn client_adapter<'a>(
    adapters: &'a McpClientAdapters,
    tool: &str,
    client: &str,
) -> Result<&'a dyn ClientAdapter, KedvioError> {
    if tool != "context7" {
        return Err(KedvioError::Other(
            "This verification/authentication command currently supports context7 only".into(),
        ));
    }
    match normalize_client_id(client).as_str() {
        "codex" => Ok(&adapters.codex),
        "claude" => Ok(&adapters.claude),
        "opencode" => Ok(&adapters.opencode),
        _ => Err(KedvioError::Other("Unsupported Context7 client".into())),
    }
}

pub(super) fn check(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    tool: &str,
    client: &str,
    online: bool,
) -> Result<(), KedvioError> {
    let adapter = client_adapter(adapters, tool, client)?;
    if adapter.id() == "opencode" && adapters.opencode.is_mcp_enabled(tool)? == Some(false) {
        return Err(KedvioError::Other(
            "Context7 is disabled for OpenCode; enable it before checking connectivity".into(),
        ));
    }
    let entry = adapter.read_mcp_entry(tool)?.ok_or_else(|| {
        KedvioError::Other("Context7 is not configured for this client; run kedvio setup".into())
    })?;
    let integration = crate::integrations::Context7Integration::new(
        paths.clone(),
        crate::runtime::NodeRuntime::new(paths.clone()),
    );
    println!(
        "Managed installation: {}",
        if integration.health_check().is_ok() {
            "local runtime/script present"
        } else {
            "not present; checking the existing client entry"
        }
    );
    println!(
        "{} guidance: {}",
        adapter.name(),
        if adapter.verify_mcp_guidance(tool)? {
            "present (managed or external)".to_string()
        } else {
            format!(
                "missing; run kedvio mcp enable context7 --client {}",
                adapter.id()
            )
        }
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let report = runtime.block_on(crate::integrations::context7::probe::check(
        &entry,
        online,
        std::time::Duration::from_secs(if online { 30 } else { 8 }),
    ))?;
    println!("MCP connection: verified");
    println!("Documentation tools: verified");
    println!(
        "Documentation lookup: {}",
        if report.documentation_lookup == Some(true) {
            "verified (fixed public Rust query)"
        } else {
            "not checked; use --online"
        }
    );
    Ok(())
}

pub(super) fn auth(
    paths: &KedvioPaths,
    adapters: &McpClientAdapters,
    tool: &str,
    client: &str,
    api_key_stdin: bool,
) -> Result<(), KedvioError> {
    use std::io::{IsTerminal, Read};
    let adapter = client_adapter(adapters, tool, client)?;
    adapter.verify_mcp_entry(tool).map_err(|_| KedvioError::Other("Context7 entry is external, customized or missing; preserving it. Authentication changes require a Kedvio-owned entry".into()))?;
    let key = if api_key_stdin {
        let mut text = String::new();
        std::io::stdin()
            .take(4097)
            .read_to_string(&mut text)
            .map_err(|_| KedvioError::Other("Cannot read Context7 credential from stdin".into()))?;
        if text.len() > 4096 {
            return Err(KedvioError::Other(
                "Context7 credential exceeds input limit".into(),
            ));
        }
        text
    } else {
        if !std::io::stdin().is_terminal() {
            return Err(KedvioError::Other("Use --api-key-stdin for noninteractive input; credentials are never accepted as arguments".into()));
        }
        eprintln!(
            "Create an API key after signing in at https://context7.com/dashboard. Kedvio does not sign in or create accounts for you."
        );
        dialoguer::Password::new()
            .with_prompt("Context7 API key")
            .interact()
            .map_err(|_| {
                KedvioError::Other("Context7 authentication prompt cancelled or unavailable".into())
            })?
    };
    crate::integrations::context7::auth::configure(paths, adapter, &key)?;
    println!(
        "Context7 credential stored privately; no key was written to client config or install receipts. Restart the client to reload it, then run kedvio mcp check context7 --client {} --online.",
        adapter.id()
    );
    Ok(())
}
