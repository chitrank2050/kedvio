//! Bounded local handshake against a receipt-verified executable; no source reads.
use crate::{catalog::schema::McpEntry, core::error::KedvioError};
use serde_json::{Value, json};
use std::{process::Stdio, time::Duration};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
fn failed() -> KedvioError {
    KedvioError::Other("Scoped MCP local verification failed; check executable, root permissions and configuration (raw output suppressed)".into())
}
pub(crate) fn check(entry: &McpEntry) -> Result<(), KedvioError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let result = runtime.block_on(run(entry));
    runtime.shutdown_timeout(Duration::from_secs(1));
    result
}
async fn run(entry: &McpEntry) -> Result<(), KedvioError> {
    let mut child = tokio::process::Command::new(&entry.command)
        .args(&entry.args)
        .envs(&entry.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| failed())?;
    let result=tokio::time::timeout(Duration::from_secs(5), async {
        let mut input=child.stdin.take().ok_or_else(failed)?;
        let mut output=BufReader::new(child.stdout.take().ok_or_else(failed)?);
        input.write_all(format!("{}\n", json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"kedvio-connect","version":env!("CARGO_PKG_VERSION")}}})).as_bytes()).await?;
        let init=response(&mut output,1).await?;
        if init["protocolVersion"]!="2025-11-25" || init["serverInfo"]["name"]!="kedvio" || !init["capabilities"]["tools"].is_object() { return Err(failed()); }
        input.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{}}\n").await?;
        let list=response(&mut output,2).await?;
        let tools=list["tools"].as_array().ok_or_else(failed)?;
        if tools.len() != if entry.args.iter().any(|arg| arg == "--artifact-id") { 4 } else { 3 } || list.get("nextCursor").is_some() || ["kedvio_outline","kedvio_pack","kedvio_map"].iter().any(|name| !tools.iter().any(|t|t["name"]==*name)) { return Err(failed()); }
        drop(input);
        if !child.wait().await?.success() { return Err(failed()); }
        Ok(())
    }).await;
    if child.try_wait()?.is_none() {
        child.start_kill()?;
        tokio::time::timeout(Duration::from_secs(1), child.wait())
            .await
            .map_err(|_| failed())??;
    }
    match result {
        Ok(Ok(())) => Ok(()),
        _ => Err(failed()),
    }
}
async fn response(
    output: &mut BufReader<tokio::process::ChildStdout>,
    id: u64,
) -> Result<Value, KedvioError> {
    let mut frame = Vec::new();
    loop {
        let available = output.fill_buf().await?;
        if available.is_empty() {
            return Err(failed());
        }
        let used = available
            .iter()
            .position(|b| *b == b'\n')
            .map_or(available.len(), |n| n + 1);
        if frame.len() + used > 64 * 1024 {
            return Err(failed());
        }
        frame.extend_from_slice(&available[..used]);
        output.consume(used);
        if frame.last() == Some(&b'\n') {
            break;
        }
    }
    let value: Value = serde_json::from_slice(&frame).map_err(|_| failed())?;
    if value["jsonrpc"] != "2.0" || value["id"] != id || value.get("error").is_some() {
        return Err(failed());
    }
    value.get("result").cloned().ok_or_else(failed)
}
