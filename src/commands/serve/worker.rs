//! One session-owned worker isolates synchronous work and can be killed and reaped.
use super::{
    Error, INPUT_BYTES, OUTPUT_BYTES,
    access::{self, Grant, Identity},
};
use crate::commands::{map, outline, pack};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Child,
    sync::Mutex,
};
use tokio_util::sync::CancellationToken;

#[derive(Serialize, Deserialize)]
#[serde(tag = "tool", deny_unknown_fields)]
pub(super) enum Operation {
    Outline {
        #[serde(default)]
        root: usize,
        path: String,
    },
    Pack {
        #[serde(default)]
        root: usize,
        #[serde(default)]
        path: String,
        #[serde(default = "pack_budget")]
        max_tokens: usize,
        #[serde(default = "xml")]
        format: String,
    },
    Map {
        #[serde(default)]
        root: usize,
        #[serde(default)]
        path: String,
        #[serde(default = "map_budget")]
        max_tokens: usize,
    },
    Expand {
        artifact_id: String,
    },
}
fn pack_budget() -> usize {
    16000
}
fn map_budget() -> usize {
    500
}
fn xml() -> String {
    "xml".into()
}
impl Operation {
    pub fn parse(
        name: &str,
        mut args: serde_json::Map<String, serde_json::Value>,
    ) -> Result<Self, Error> {
        let tool = match name {
            "kedvio_outline" => "Outline",
            "kedvio_pack" => "Pack",
            "kedvio_map" => "Map",
            "kedvio_expand" => "Expand",
            _ => return Err(Error::Invalid),
        };
        if args.contains_key("tool") {
            return Err(Error::Invalid);
        }
        args.insert("tool".into(), tool.into());
        let operation: Self = serde_json::from_value(args.into()).map_err(|_| Error::Invalid)?;
        match &operation {
            Self::Pack {
                max_tokens, format, ..
            } if *max_tokens == 0
                || *max_tokens > 16000
                || !["xml", "markdown", "json"].contains(&format.as_str()) =>
            {
                return Err(Error::Invalid);
            }
            Self::Map { max_tokens, .. } if *max_tokens == 0 || *max_tokens > 16000 => {
                return Err(Error::Invalid);
            }
            Self::Expand { artifact_id } if !valid_id(artifact_id) => return Err(Error::Invalid),
            _ => (),
        }
        Ok(operation)
    }
    pub fn root(&self) -> Option<usize> {
        match self {
            Self::Outline { root, .. } | Self::Pack { root, .. } | Self::Map { root, .. } => {
                Some(*root)
            }
            Self::Expand { .. } => None,
        }
    }
}
pub(super) fn valid_id(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Order {
    pub reserved: access::Reserved,
    pub root: Option<Identity>,
    pub artifact_store: Option<Identity>,
    pub operation: Operation,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    success: bool,
    text: String,
    /// Size of the file an outline was made from.
    #[serde(default)]
    outlined_bytes: Option<u64>,
}
#[derive(Default)]
pub(super) struct Pool {
    child: Mutex<Option<Child>>,
}
impl Pool {
    pub async fn shutdown(&self) {
        let mut slot = self.child.lock().await;
        if let Some(child) = slot.as_mut() {
            retire(child).await;
        }
        slot.take();
    }
    pub async fn run(
        &self,
        order: Order,
        cancellation: CancellationToken,
        stop: CancellationToken,
        verbose: bool,
    ) -> Result<(String, Option<u64>), Error> {
        let bytes = serde_json::to_vec(&order).map_err(|_| Error::Invalid)?;
        if bytes.len() > INPUT_BYTES {
            return Err(Error::Limit);
        }
        let mut slot = self.child.lock().await;
        if let Some(child) = slot.as_mut() {
            retire(child).await;
        }
        *slot = Some(
            tokio::process::Command::new(std::env::current_exe().map_err(|_| Error::Unavailable)?)
                .arg("mcp-worker")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .map_err(|_| Error::Unavailable)?,
        );
        let child = slot.as_mut().ok_or(Error::Unavailable)?;
        if verbose {
            announce(child.id().unwrap_or(0));
        }
        let mut input = child.stdin.take().ok_or(Error::Unavailable)?;
        let output = child.stdout.take().ok_or(Error::Unavailable)?;
        let collect = async {
            input
                .write_all(&bytes)
                .await
                .map_err(|_| Error::Unavailable)?;
            drop(input);
            let mut bytes = Vec::new();
            output
                .take(OUTPUT_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .await
                .map_err(|_| Error::Unavailable)?;
            if bytes.len() > OUTPUT_BYTES {
                return Err(Error::Limit);
            }
            let status = child.wait().await.map_err(|_| Error::Unavailable)?;
            if !status.success() {
                return Err(Error::Unavailable);
            }
            let reply: Reply = serde_json::from_slice(&bytes).map_err(|_| Error::Unavailable)?;
            if reply.success {
                Ok((reply.text, reply.outlined_bytes))
            } else {
                Err(match reply.text.as_str() {
                    "access" => Error::Access,
                    "limit" => Error::Limit,
                    "budget" => Error::Budget,
                    "integrity" => Error::Integrity,
                    "redaction" => Error::Redaction,
                    _ => Error::Invalid,
                })
            }
        };
        let result = tokio::select! {
            value = tokio::time::timeout(Duration::from_secs(10), collect) => value.map_err(|_| Error::Cancelled).and_then(|v| v),
            _ = cancellation.cancelled() => Err(Error::Cancelled),
            _ = stop.cancelled() => Err(Error::Cancelled),
        };
        if let Some(child) = slot.as_mut() {
            retire(child).await;
        }
        slot.take();
        result
    }
}
async fn retire(child: &mut Child) {
    let _ = child.start_kill();
    let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
}
pub(super) fn entry() -> Result<(), Error> {
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Invalid)?;
    if bytes.len() > INPUT_BYTES {
        return Err(Error::Limit);
    }
    let order: Order = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
    let result = execute(order);
    let reply = match result {
        Ok((text, outlined_bytes)) => Reply {
            success: true,
            text,
            outlined_bytes,
        },
        Err(error) => Reply {
            success: false,
            text: match error {
                Error::Access => "access",
                Error::Limit => "limit",
                Error::Budget => "budget",
                Error::Integrity => "integrity",
                Error::Redaction => "redaction",
                _ => "invalid",
            }
            .into(),
            outlined_bytes: None,
        },
    };
    let mut bytes = serde_json::to_vec(&reply).map_err(|_| Error::Invalid)?;
    if bytes.len() > OUTPUT_BYTES - 1024 {
        bytes = serde_json::to_vec(&Reply {
            success: false,
            text: "limit".into(),
            outlined_bytes: None,
        })
        .map_err(|_| Error::Invalid)?;
    }
    std::io::stdout()
        .write_all(&bytes)
        .map_err(|_| Error::Unavailable)
}
fn execute(order: Order) -> Result<(String, Option<u64>), Error> {
    let mut outlined_bytes = None;
    let grant = order.root.as_ref().map(Grant::reopen).transpose()?;
    let source = || grant.as_ref().ok_or(Error::Access);
    // Pack verifies logical file values before serialization. Reinterpreting its
    // escaped container as source can mistake escaped quotes for assignments.
    let pack_values_verified = matches!(&order.operation, Operation::Pack { .. });
    let source_operation = matches!(
        &order.operation,
        Operation::Outline { .. } | Operation::Map { .. }
    );
    let map_budget = match &order.operation {
        Operation::Map { max_tokens, .. } => Some(*max_tokens),
        _ => None,
    };
    let text = match order.operation {
        Operation::Outline { path, .. } => {
            let content = access::text(source()?, &path, &order.reserved)?;
            outlined_bytes = Some(content.len() as u64);
            let path = pack::redact_credentials(&path).map_err(|_| Error::Invalid)?;
            outline::extract_outline(&path, &content).render_text()
        }
        Operation::Pack {
            path,
            max_tokens,
            format,
            ..
        } => {
            let format = match format.as_str() {
                "xml" => pack::PackFormat::Xml,
                "markdown" => pack::PackFormat::Markdown,
                "json" => pack::PackFormat::Json,
                _ => return Err(Error::Invalid),
            };
            pack::build_from_files(
                access::collect(source()?, &path, false, &order.reserved)?,
                Some(max_tokens),
                format,
                true,
            )
            .map_err(builder_error)?
        }
        Operation::Map {
            path, max_tokens, ..
        } => map::digest_from_files(
            access::collect(source()?, &path, true, &order.reserved)?,
            max_tokens,
            false,
        )
        .map_err(builder_error)?,
        Operation::Expand { artifact_id } => {
            if !valid_id(&artifact_id) {
                return Err(Error::Access);
            }
            access::artifact(
                &Grant::reopen(order.artifact_store.as_ref().ok_or(Error::Access)?)?,
                &artifact_id,
            )?
        }
    };
    if text.len() > 512 * 1024 {
        return Err(Error::Limit);
    }
    let text = if source_operation {
        // Joining comments into one line can pair their apostrophes around code, which then
        // reads as text. Return what screening leaves, provided that it is final.
        let screened = pack::redact_source_credentials(&text).map_err(|_| Error::Invalid)?;
        if screened.len() > 512 * 1024 {
            return Err(Error::Limit);
        }
        if map_budget.is_some_and(|budget| pack::estimate_tokens(&screened) > budget) {
            return Err(Error::Budget);
        }
        screened
    } else {
        text
    };
    let screened = if source_operation {
        pack::redact_source_credentials(&text)
    } else if pack_values_verified {
        Ok(text.clone())
    } else {
        pack::redact_credentials(&text)
    }
    .map_err(|_| Error::Invalid)?;
    if screened != text {
        return Err(Error::Redaction);
    }
    Ok((text, outlined_bytes))
}
fn builder_error(error: crate::core::error::KedvioError) -> Error {
    match error {
        crate::core::error::KedvioError::TokenBudgetExceeded { .. } => Error::Budget,
        _ => Error::Invalid,
    }
}

fn announce(pid: u32) {
    // Optional diagnostics must never block work or shutdown if stderr is full.
    let bytes = format!("MCP worker started pid={pid}\n");
    let stderr = std::io::stderr();
    if let Ok(flags) = rustix::fs::fcntl_getfl(&stderr) {
        if rustix::fs::fcntl_setfl(&stderr, flags | rustix::fs::OFlags::NONBLOCK).is_ok() {
            let _ = rustix::io::write(&stderr, bytes.as_bytes());
            let _ = rustix::fs::fcntl_setfl(&stderr, flags);
        }
    }
}
