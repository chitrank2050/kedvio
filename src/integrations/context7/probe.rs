//! Bounded stdio verification; server output is never copied into diagnostics.

use crate::{catalog::schema::McpEntry, core::error::KedvioError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

const FRAME_LIMIT: usize = 1024 * 1024;

/// Successful protocol verification, distinguishing discovery from an online lookup.
#[derive(Debug, Serialize, Deserialize)]
pub struct ProbeReport {
    /// Initialization completed with a recognized protocol version.
    pub mcp_connected: bool,
    /// Both required documentation tools were advertised.
    pub tools_available: bool,
    /// None means online access was not requested; Some(true) means both tool calls succeeded.
    pub documentation_lookup: Option<bool>,
}

fn failed(message: &str) -> KedvioError {
    KedvioError::Other(message.into())
}

/// Verifies a configured stdio entry with bounded time/output and unconditional child cleanup.
/// Online mode sends only a fixed public Rust documentation query, never project contents.
pub async fn check(
    entry: &McpEntry,
    online: bool,
    deadline: Duration,
) -> Result<ProbeReport, KedvioError> {
    let mut command = tokio::process::Command::new(&entry.command);
    command
        .args(&entry.args)
        .envs(&entry.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(unix)]
    {
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|_| {
        failed("Context7 process could not start; verify the configured executable")
    })?;
    let pid = child.id();
    let result = tokio::time::timeout(deadline, async {
        let mut input = child.stdin.take().ok_or_else(|| failed("Context7 stdin unavailable"))?;
        let mut output = BufReader::new(child.stdout.take().ok_or_else(|| failed("Context7 stdout unavailable"))?);
        let mut bytes = 0;
        let initialize = exchange(&mut input, &mut output, &mut bytes, 1, "initialize", json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"kedvio-check","version":env!("CARGO_PKG_VERSION")}})).await?;
        let version = initialize.get("protocolVersion").and_then(Value::as_str).unwrap_or_default();
        if !["2025-11-25","2025-06-18","2025-03-26","2024-11-05"].contains(&version) || !initialize.pointer("/capabilities/tools").is_some_and(Value::is_object) {
            return Err(failed("Context7 initialization returned an unsupported protocol or no tools capability"));
        }
        input.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n").await?;
        input.flush().await?;
        let listed = exchange(&mut input, &mut output, &mut bytes, 2, "tools/list", json!({})).await?;
        let tools = listed.get("tools").and_then(Value::as_array).ok_or_else(|| failed("Context7 tool discovery failed"))?;
        for name in ["resolve-library-id", "query-docs"] {
            if !tools.iter().any(|t| t.get("name").and_then(Value::as_str) == Some(name)) { return Err(failed("Context7 does not advertise the required documentation tools")); }
        }
        if online {
            let resolved = exchange(&mut input, &mut output, &mut bytes, 3, "tools/call", json!({"name":"resolve-library-id","arguments":{"libraryName":"rust","query":"Rust Option type documentation"}})).await?;
            let text = tool_text(&resolved)?;
            let pattern = regex::Regex::new(r"(?m)^\s*-?\s*(?:Context7-compatible library ID|Library ID):\s*(/[A-Za-z0-9_./-]+)\s*$").map_err(|_| failed("Context7 lookup validation unavailable"))?;
            let id = pattern.captures(&text).and_then(|c| c.get(1)).map(|m| m.as_str()).ok_or_else(|| failed("Context7 connected, but library lookup returned no usable library; check authentication, quota or network"))?;
            let docs = exchange(&mut input, &mut output, &mut bytes, 4, "tools/call", json!({"name":"query-docs","arguments":{"libraryId":id,"query":"Rust Option type documentation"}})).await?;
            let text = tool_text(&docs)?;
            if !text.contains("Source:") && !text.contains("###") { return Err(failed("Context7 connected, but returned no recognizable documentation; check authentication, quota or network")); }
        }
        Ok(ProbeReport { mcp_connected:true, tools_available:true, documentation_lookup:online.then_some(true) })
    }).await;
    // Kill the isolated process group before reaping its leader, including on success.
    #[cfg(unix)]
    if let Some(pid) = pid {
        let _ = std::process::Command::new("/bin/kill")
            .args(["-KILL", &format!("-{pid}")])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
    match result {
        Ok(Ok(report)) => Ok(report),
        Ok(Err(error)) => match error {
            KedvioError::Other(_) => Err(error),
            _ => Err(failed(
                "Context7 protocol I/O failed; raw server output suppressed",
            )),
        },
        Err(_) => Err(failed(
            "Context7 verification timed out; process stopped. Check startup, network and authentication",
        )),
    }
}

fn tool_text(value: &Value) -> Result<String, KedvioError> {
    if value.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(failed(
            "Context7 documentation tool failed; check authentication, quota or network (server details suppressed)",
        ));
    }
    let text = value
        .get("content")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.get("text").and_then(Value::as_str))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let lower = text.to_ascii_lowercase();
    if text.is_empty()
        || [
            "invalid api key",
            "unauthorized",
            "rate limit",
            "quota exceeded",
            "error fetching",
        ]
        .iter()
        .any(|s| lower.contains(s))
    {
        return Err(failed(
            "Context7 documentation access failed; check authentication, quota or network (server details suppressed)",
        ));
    }
    Ok(text)
}

async fn exchange(
    input: &mut tokio::process::ChildStdin,
    output: &mut BufReader<tokio::process::ChildStdout>,
    total: &mut usize,
    id: u64,
    method: &str,
    params: Value,
) -> Result<Value, KedvioError> {
    let mut request =
        serde_json::to_vec(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .map_err(|_| failed("Cannot encode Context7 probe"))?;
    request.push(b'\n');
    input.write_all(&request).await?;
    input.flush().await?;
    for _ in 0..32 {
        let mut line = Vec::new();
        loop {
            let buffer = output.fill_buf().await?;
            if buffer.is_empty() {
                return Err(failed("Context7 exited before completing its MCP response"));
            }
            let length = buffer
                .iter()
                .position(|b| *b == b'\n')
                .map_or(buffer.len(), |n| n + 1);
            if line.len() + length > FRAME_LIMIT || *total + length > FRAME_LIMIT * 8 {
                return Err(failed(
                    "Context7 response exceeded the verification output limit",
                ));
            }
            let complete = buffer[length - 1] == b'\n';
            line.extend_from_slice(&buffer[..length]);
            *total += length;
            output.consume(length);
            if complete {
                break;
            }
        }
        let response: Value = serde_json::from_slice(&line)
            .map_err(|_| failed("Context7 wrote invalid MCP JSON; raw server output suppressed"))?;
        if response.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            return Err(failed("Context7 returned an invalid JSON-RPC envelope"));
        }
        if response.get("id").is_none() {
            continue;
        }
        if response.get("id").and_then(Value::as_u64) != Some(id) {
            return Err(failed("Context7 returned an unexpected response ID"));
        }
        if response.get("error").is_some() {
            return Err(failed(
                "Context7 rejected the MCP request; server details suppressed",
            ));
        }
        return response
            .get("result")
            .cloned()
            .ok_or_else(|| failed("Context7 MCP result missing"));
    }
    Err(failed(
        "Context7 sent too many notifications during verification",
    ))
}
