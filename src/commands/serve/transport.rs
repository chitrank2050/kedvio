//! Cancellation-safe JSONL framing around official SDK message types and lifecycle.
use super::{INPUT_BYTES, OUTPUT_BYTES, PROTOCOL};
use rmcp::{
    RoleServer,
    service::{RxJsonRpcMessage, TxJsonRpcMessage},
    transport::Transport,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    net::unix::pipe::{Receiver as PipeReader, Sender as PipeWriter},
    sync::Mutex,
};
use tokio_util::sync::CancellationToken;

type Input = Box<dyn AsyncRead + Unpin + Send + Sync>;
type Output = Box<dyn AsyncWrite + Unpin + Send + Sync>;
/// Admitted requests by ID. A slot is freed only in `Transport::send`, once the handler has
/// returned, so a cancelled request keeps counting until its worker is gone.
pub(super) type Active = Arc<Mutex<BTreeMap<String, CancellationToken>>>;

struct Reader {
    read: BufReader<Input>,
    write: Arc<Mutex<Output>>,
    active: Active,
    partial: Vec<u8>,
    discarding: bool,
    phase: u8,
    stop: CancellationToken,
}
impl Reader {
    async fn reject(&self, id: Value, code: i32, message: &'static str) -> bool {
        write(
            self.write.clone(),
            json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}),
            self.stop.clone(),
        )
        .await
        .is_ok()
    }
    async fn frame(&mut self) -> Option<Result<Vec<u8>, ()>> {
        loop {
            let buffer = match self.read.fill_buf().await {
                Ok(b) => b,
                Err(_) => {
                    self.stop.cancel();
                    return None;
                }
            };
            if buffer.is_empty() {
                self.stop.cancel();
                return None;
            }
            let newline = buffer.iter().position(|b| *b == b'\n');
            let count = newline.map_or(buffer.len(), |i| i + 1);
            if !self.discarding {
                if self.partial.len().saturating_add(count) > INPUT_BYTES {
                    self.partial.clear();
                    self.discarding = true;
                } else {
                    self.partial.extend_from_slice(&buffer[..count]);
                }
            }
            self.read.consume(count);
            if newline.is_some() {
                if self.discarding {
                    self.discarding = false;
                    return Some(Err(()));
                }
                return Some(Ok(std::mem::take(&mut self.partial)));
            }
        }
    }
}
pub(super) struct Bounded {
    write: Arc<Mutex<Output>>,
    active: Active,
    stop: CancellationToken,
    incoming: tokio::sync::mpsc::Receiver<RxJsonRpcMessage<RoleServer>>,
}
impl Bounded {
    pub fn new(stop: CancellationToken, active: Active) -> Result<Self, io::Error> {
        // Node/libuv clients use Unix socket pairs for stdio; other launchers use
        // FIFOs. Both stay owned and nonblocking, without global stdio locks.
        let input = input(rustix::io::dup(std::io::stdin())?)?;
        let output = output(rustix::io::dup(std::io::stdout())?)?;
        let write = Arc::new(Mutex::new(output));
        let (sender, incoming) = tokio::sync::mpsc::channel(8);
        let mut reader = Reader {
            read: BufReader::with_capacity(8192, input),
            write: write.clone(),
            active: active.clone(),
            partial: Vec::new(),
            discarding: false,
            phase: 0,
            stop: stop.clone(),
        };
        let cancelled = stop.clone();
        // SDK receive futures may be dropped on every outgoing message. Keep the
        // entire decode/admission/rejection transaction in one owned reader task;
        // only mpsc::Receiver::recv is exposed as the cancellation-safe boundary.
        tokio::spawn(async move {
            loop {
                let message = tokio::select! { _ = cancelled.cancelled()=>break, message=reader.next_message()=>match message {Some(m)=>m,None=>break} };
                tokio::select! { _=cancelled.cancelled()=>break, result=sender.send(message)=>if result.is_err(){break;} }
            }
        });
        Ok(Self {
            write,
            active,
            stop,
            incoming,
        })
    }
}
impl Drop for Bounded {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}
impl Reader {
    async fn next_message(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        loop {
            let frame = self.frame().await?;
            let bytes = match frame {
                Ok(b) => b,
                Err(()) => {
                    if !self
                        .reject(Value::Null, -32600, "input frame exceeds 64 KiB")
                        .await
                    {
                        return None;
                    }
                    continue;
                }
            };
            let value: Value = match serde_json::from_slice(&bytes) {
                Ok(v) => v,
                Err(_) => {
                    if !self.reject(Value::Null, -32700, "invalid JSON").await {
                        return None;
                    }
                    continue;
                }
            };
            let is_notification =
                value.get("id").is_none() && value.get("method").is_some_and(Value::is_string);
            let id = value.get("id").cloned().unwrap_or(Value::Null);
            let valid_id = id.as_i64().is_some() || id.as_str().is_some_and(|s| s.len() <= 128);
            if value.get("jsonrpc") != Some(&json!("2.0"))
                || !value.is_object()
                || (!is_notification && !valid_id)
            {
                if !is_notification
                    && !self
                        .reject(Value::Null, -32600, "invalid JSON-RPC envelope")
                        .await
                {
                    return None;
                }
                continue;
            }
            let method = value.get("method").and_then(Value::as_str).unwrap_or("");
            if self.phase == 0 && method != "initialize" {
                if !is_notification && !self.reject(id, -32002, "initialize required").await {
                    return None;
                }
                continue;
            }
            if self.phase == 1 && method != "notifications/initialized" {
                if !is_notification
                    && !self
                        .reject(id, -32002, "initialized notification required")
                        .await
                {
                    return None;
                }
                continue;
            }
            if method == "initialize" {
                if self.phase != 0
                    || is_notification
                    || value
                        .pointer("/params/protocolVersion")
                        .and_then(Value::as_str)
                        != Some(PROTOCOL)
                {
                    if !is_notification
                        && !self
                            .reject(id, -32602, "supported protocol is 2025-11-25")
                            .await
                    {
                        return None;
                    }
                    continue;
                }
            }
            if method == "notifications/initialized" {
                if !is_notification {
                    if !self
                        .reject(id, -32600, "initialized must be a notification")
                        .await
                    {
                        return None;
                    }
                    continue;
                }
                if self.phase != 1 {
                    continue;
                }
            }
            // The SDK never answers a request it saw cancelled, which would keep the slot for good.
            // Cancel the work here instead and let its answer free the slot unsent.
            if is_notification && method == "notifications/cancelled" {
                if let Some(id) = value.pointer("/params/requestId") {
                    if let Some(request) = self.active.lock().await.get(&id.to_string()) {
                        request.cancel();
                    }
                }
                continue;
            }
            let parsed: RxJsonRpcMessage<RoleServer> = match serde_json::from_value(value.clone()) {
                Ok(p) => p,
                Err(_) => {
                    if !is_notification
                        && !self.reject(id, -32602, "invalid request parameters").await
                    {
                        return None;
                    }
                    continue;
                }
            };
            // No server-initiated requests are made by this service. Orphan peer
            // responses are not new requests and must not consume admission slots.
            if matches!(
                parsed,
                rmcp::model::JsonRpcMessage::Response(_) | rmcp::model::JsonRpcMessage::Error(_)
            ) {
                continue;
            }
            if !is_notification {
                let key = id.to_string();
                let mut active = self.active.lock().await;
                if active.contains_key(&key) || active.len() >= 8 {
                    let duplicate = active.contains_key(&key);
                    drop(active);
                    if !self
                        .reject(
                            if duplicate { Value::Null } else { id },
                            -32000,
                            "request admission limit or duplicate id",
                        )
                        .await
                    {
                        return None;
                    }
                    continue;
                }
                active.insert(key, CancellationToken::new());
            }
            if method == "initialize" {
                self.phase = 1;
            } else if method == "notifications/initialized" {
                self.phase = 2;
            }
            return Some(parsed);
        }
    }
}
impl Transport<RoleServer> for Bounded {
    type Error = io::Error;
    fn send(
        &mut self,
        item: TxJsonRpcMessage<RoleServer>,
    ) -> impl std::future::Future<Output = Result<(), io::Error>> + Send + 'static {
        let writer = self.write.clone();
        let active = self.active.clone();
        let stop = self.stop.clone();
        async move {
            let mut value =
                serde_json::to_value(item).map_err(|_| io::Error::other("MCP encoding failed"))?;
            if value.get("error").is_some() && value.get("id").is_none() {
                value["id"] = Value::Null;
            }
            let id = value.get("id").map(Value::to_string);
            // Admission and completion are atomic with respect to incoming IDs.
            // Keep the slot until the entire frame has been written, and prevent
            // an already-delivered response from racing its final slot release.
            let mut admitted = active.lock().await;
            let cancelled = id
                .as_ref()
                .and_then(|id| admitted.get(id))
                .is_some_and(CancellationToken::is_cancelled);
            let result = if cancelled {
                Ok(())
            } else {
                write(writer, value, stop).await
            };
            if let Some(id) = id {
                admitted.remove(&id);
            }
            result
        }
    }
    async fn receive(&mut self) -> Option<RxJsonRpcMessage<RoleServer>> {
        self.incoming.recv().await
    }
    async fn close(&mut self) -> Result<(), io::Error> {
        self.stop.cancel();
        Ok(())
    }
}
async fn write(
    writer: Arc<Mutex<Output>>,
    mut value: Value,
    stop: CancellationToken,
) -> Result<(), io::Error> {
    let mut bytes =
        serde_json::to_vec(&value).map_err(|_| io::Error::other("MCP encoding failed"))?;
    if bytes.len() + 1 > OUTPUT_BYTES {
        value = json!({"jsonrpc":"2.0","id":value.get("id").cloned().unwrap_or(Value::Null),"error":{"code":-32000,"message":"encoded response limit exceeded"}});
        bytes = serde_json::to_vec(&value).map_err(|_| io::Error::other("MCP encoding failed"))?;
    }
    bytes.push(b'\n');
    let output = async {
        let mut writer = writer.lock().await;
        writer.write_all(&bytes).await?;
        writer.flush().await
    };
    let result = tokio::time::timeout(Duration::from_secs(1), output)
        .await
        .map_err(|_| io::Error::other("MCP output deadline exceeded"))
        .and_then(|v| v);
    if result.is_err() {
        stop.cancel();
    }
    result
}

fn endpoint(
    fd: std::os::fd::OwnedFd,
) -> io::Result<Result<std::os::unix::net::UnixStream, std::os::fd::OwnedFd>> {
    use std::os::unix::fs::FileTypeExt;
    let file = std::fs::File::from(fd);
    let kind = file.metadata()?.file_type();
    let fd = std::os::fd::OwnedFd::from(file);
    if kind.is_fifo() {
        return Ok(Err(fd));
    }
    if !kind.is_socket() {
        return Err(io::Error::other(
            "MCP stdio must be client-owned pipes or Unix streams",
        ));
    }
    if rustix::net::sockopt::socket_type(&fd)? != rustix::net::SocketType::STREAM {
        return Err(io::Error::other("MCP socket stdio must be a stream"));
    }
    let stream = std::os::unix::net::UnixStream::from(fd);
    stream.peer_addr()?; // Reject non-Unix socket descriptors before registering them.
    stream.set_nonblocking(true)?;
    Ok(Ok(stream))
}
fn input(fd: std::os::fd::OwnedFd) -> io::Result<Input> {
    Ok(match endpoint(fd)? {
        Ok(stream) => Box::new(tokio::net::UnixStream::from_std(stream)?),
        Err(fd) => Box::new(PipeReader::from_owned_fd(fd)?),
    })
}
fn output(fd: std::os::fd::OwnedFd) -> io::Result<Output> {
    Ok(match endpoint(fd)? {
        Ok(stream) => Box::new(tokio::net::UnixStream::from_std(stream)?),
        Err(fd) => Box::new(PipeWriter::from_owned_fd(fd)?),
    })
}
