//! Explicit, session-owned stdio MCP service with scoped read-only tools.
mod access;
mod transport;
mod worker;
use crate::core::{error::KedvioError, paths::KedvioPaths};
use rmcp::{RoleServer, ServerHandler, ServiceExt, model::*, service::RequestContext};
use std::{borrow::Cow, path::PathBuf, sync::Arc};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

const INPUT_BYTES: usize = 64 * 1024;
const OUTPUT_BYTES: usize = 2 * 1024 * 1024;
const PROTOCOL: &str = "2025-11-25";
/// Controlled failures never render source paths, content or worker arguments.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Access did not match explicit grants or safe file requirements.
    #[error("access denied by workspace/artifact policy")]
    Access,
    /// A fixed work, file, frame or encoded output limit was exceeded.
    #[error("MCP work or output limit exceeded; request a narrower path")]
    Limit,
    /// The request or source encoding is unsupported.
    #[error("invalid or unsupported MCP input")]
    Invalid,
    /// A granted artifact failed integrity verification.
    #[error("artifact integrity verification failed")]
    Integrity,
    /// Final logical output failed the supported credential-pattern check.
    #[error("MCP credential verification failed")]
    Redaction,
    /// No additional worker is admitted.
    #[error("MCP tool busy; retry after the active call completes")]
    Busy,
    /// Work was explicitly cancelled, timed out or lost its parent session.
    #[error("MCP tool cancelled or timed out; a narrower path takes less time")]
    Cancelled,
    /// A controlled service/worker operation failed.
    #[error("MCP service unavailable")]
    Unavailable,
    /// Client-launched MCP uses readable/writable pipes, not terminal/file streams.
    #[error("MCP stdin and stdout must be client-owned pipes or Unix streams")]
    Transport,
    /// The existing heuristic token budget could not be met.
    #[error("estimated token budget exceeded")]
    Budget,
}
struct State {
    roots: Vec<access::Grant>,
    artifacts: Option<access::Grant>,
    reserved: access::Reserved,
    artifact_ids: Vec<String>,
    pool: worker::Pool,
    stop: CancellationToken,
    active: transport::Active,
    permit: Arc<Semaphore>,
    verbose: bool,
    paths: KedvioPaths,
}
#[derive(Clone)]
struct Handler(Arc<State>);
impl ServerHandler for Handler {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_protocol_version(ProtocolVersion::V_2025_11_25)
            .with_server_info(Implementation::new("kedvio", env!("CARGO_PKG_VERSION")))
            .with_instructions("Read-only scoped tools. Root indices follow explicit startup grants. No source writes, network or shell. Token budgets are heuristic; lexical outlines and import maps are approximate.")
    }
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Owned(vec![ProtocolVersion::V_2025_11_25])
    }
    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, rmcp::ErrorData> {
        if request.and_then(|p| p.cursor).is_some() {
            return Err(rmcp::ErrorData::invalid_params(
                "pagination cursor unsupported",
                None,
            ));
        }
        Ok(ListToolsResult::with_all_items(self.tools()))
    }
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, rmcp::ErrorData> {
        if !self.tools().iter().any(|t| t.name == request.name) {
            return Err(rmcp::ErrorData::invalid_params("unknown tool", None));
        }
        let operation =
            worker::Operation::parse(&request.name, request.arguments.unwrap_or_default())
                .map_err(|_| rmcp::ErrorData::invalid_params("invalid tool arguments", None))?;
        let id = serde_json::json!(context.id).to_string();
        let cancellation = self.0.active.lock().await.get(&id).cloned();
        let result = self
            .execute(operation, cancellation.unwrap_or(context.ct))
            .await;
        let result = match result {
            Ok((text, outlined_bytes)) => {
                if let Some(input_bytes) = outlined_bytes {
                    let name = context
                        .peer
                        .peer_info()
                        .map(|info| info.client_info.name.to_lowercase())
                        .unwrap_or_default();
                    let client = ["claude", "codex", "opencode"]
                        .into_iter()
                        .find(|client| name.contains(client))
                        .map(String::from);
                    let (paths, output_bytes) = (self.0.paths.clone(), text.len() as u64);
                    // The answer doesn't wait for the ledger's lock.
                    tokio::task::spawn_blocking(move || {
                        crate::commands::outline::record(&paths, client, input_bytes, output_bytes);
                    });
                }
                CallToolResult::success(vec![ContentBlock::text(text)])
            }
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        };
        Ok(result.into())
    }
}
impl Handler {
    fn tools(&self) -> Vec<Tool> {
        let root = serde_json::json!({"type":"integer","minimum":0,"maximum":self.0.roots.len().saturating_sub(1)});
        let path = serde_json::json!({"type":"string","maxLength":4096,"description":"Relative path within the selected approved root; absolute paths and parent components are rejected."});
        let budget = serde_json::json!({"type":"integer","minimum":1,"maximum":16000});
        let schema = |properties: serde_json::Value, required: serde_json::Value| {
            serde_json::json!({"type":"object","properties":properties,"required":required,"additionalProperties":false})
                .as_object().cloned().unwrap_or_default()
        };
        let mut tools = vec![
            Tool::new(
                "kedvio_outline",
                "Redacted lexical declaration outline for one scoped source file.",
                schema(
                    serde_json::json!({"root":root,"path":path}),
                    serde_json::json!(["path"]),
                ),
            ),
            Tool::new(
                "kedvio_pack",
                "Redacted workspace context bundle with a heuristic token budget.",
                schema(
                    serde_json::json!({"root":root,"path":path,"max_tokens":budget,"format":{"type":"string","enum":["xml","markdown","json"]}}),
                    serde_json::json!([]),
                ),
            ),
            Tool::new(
                "kedvio_map",
                "Approximate workspace import map and file PageRank; not compiler-resolved calls. Leaves out source files over 1 MiB.",
                schema(
                    serde_json::json!({"root":root,"path":path,"max_tokens":budget}),
                    serde_json::json!([]),
                ),
            ),
        ];
        if !self.0.artifact_ids.is_empty() {
            tools.push(Tool::new(
                "kedvio_expand",
                "Read a separately granted exact artifact; never lists or resolves prefixes.",
                schema(
                    serde_json::json!({"artifact_id":{"type":"string","pattern":"^[0-9a-f]{64}$"}}),
                    serde_json::json!(["artifact_id"]),
                ),
            ));
        }
        tools
    }
    async fn execute(
        &self,
        operation: worker::Operation,
        cancellation: CancellationToken,
    ) -> Result<(String, Option<u64>), Error> {
        let _permit = self
            .0
            .permit
            .clone()
            .try_acquire_owned()
            .map_err(|_| Error::Busy)?;
        if cancellation.is_cancelled() || self.0.stop.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let identity = match operation.root() {
            Some(index) => Some(
                self.0
                    .roots
                    .get(index)
                    .ok_or(Error::Access)?
                    .identity
                    .clone(),
            ),
            None => None,
        };
        if let worker::Operation::Expand { artifact_id } = &operation {
            if !self.0.artifact_ids.contains(artifact_id) {
                return Err(Error::Access);
            }
        }
        let order = worker::Order {
            root: identity,
            reserved: self.0.reserved.clone(),
            artifact_store: self.0.artifacts.as_ref().map(|g| g.identity.clone()),
            operation,
        };
        self.0
            .pool
            .run(order, cancellation, self.0.stop.clone(), self.0.verbose)
            .await
    }
}
/// Runs an explicitly granted MCP stdio session. No client configuration is changed.
pub async fn run(
    paths: &KedvioPaths,
    roots: &[PathBuf],
    artifact_ids: &[String],
    verbose: bool,
) -> Result<(), KedvioError> {
    run_inner(paths, roots, artifact_ids, verbose)
        .await
        .map_err(|e| KedvioError::Other(e.to_string()))
}
async fn run_inner(
    paths: &KedvioPaths,
    roots: &[PathBuf],
    artifact_ids: &[String],
    verbose: bool,
) -> Result<(), Error> {
    if roots.is_empty()
        || roots.len() > 8
        || artifact_ids.len() > 64
        || artifact_ids.iter().any(|id| !worker::valid_id(id))
    {
        return Err(Error::Access);
    }
    let roots = roots
        .iter()
        .map(|p| access::Grant::open(p))
        .collect::<Result<Vec<_>, _>>()?;
    let artifacts = if paths.artifacts.try_exists().map_err(|_| Error::Access)? {
        let grant = access::Grant::open(&paths.artifacts)?;
        grant.owned_store()?;
        Some(grant)
    } else {
        None
    };
    if !artifact_ids.is_empty() && artifacts.is_none() {
        return Err(Error::Access);
    }
    let reserved = access::Reserved::new(&paths.artifacts, artifacts.as_ref())?;
    let stop = CancellationToken::new();
    let active = transport::Active::default();
    let state = Arc::new(State {
        roots,
        artifacts,
        reserved,
        artifact_ids: artifact_ids.to_vec(),
        pool: worker::Pool::default(),
        stop: stop.clone(),
        active: active.clone(),
        permit: Arc::new(Semaphore::new(1)),
        verbose,
        paths: paths.clone(),
    });
    let transport = transport::Bounded::new(stop.clone(), active).map_err(|_| Error::Transport)?;
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| Error::Unavailable)?;
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .map_err(|_| Error::Unavailable)?;
    let initialize = Handler(state.clone()).serve_with_ct(transport, stop.clone());
    let service = tokio::select! {
        result = tokio::time::timeout(std::time::Duration::from_secs(5), initialize) => result.map_err(|_| Error::Cancelled)?.map_err(|_| Error::Invalid)?,
        _ = terminate.recv() => { stop.cancel(); return Ok(()); },
        _ = interrupt.recv() => { stop.cancel(); return Ok(()); },
    };
    tokio::select! {
        _ = service.waiting() => (),
        // A transport deadline is authoritative. Do not wait for SDK response
        // draining when the peer has stopped reading its output pipe.
        _ = stop.cancelled() => (),
        _ = terminate.recv() => (),
        _ = interrupt.recv() => (),
    }
    stop.cancel();
    state.pool.shutdown().await;
    Ok(())
}
/// Internal worker entry point; reads only a bounded parent-generated work order.
pub fn worker() -> Result<(), KedvioError> {
    worker::entry().map_err(|e| KedvioError::Other(e.to_string()))
}
