//! Command-line interface definition and dispatch.

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

/// Preset names for `setup` and `plan`. The renamed `conservative` is accepted but hidden from help.
fn preset_parser() -> clap::builder::PossibleValuesParser {
    use clap::builder::PossibleValue;
    clap::builder::PossibleValuesParser::new(
        crate::commands::plan::PRESETS
            .iter()
            .map(|name| PossibleValue::new(*name))
            .chain([PossibleValue::new(crate::commands::plan::RENAMED_FOCUSED_PRESET).hide(true)]),
    )
}

/// Local-first tool manager for AI coding agents.
#[derive(Parser, Debug)]
#[command(
    name = "kedvio",
    version,
    about = "Set up tools for AI coding agents, shorten command output and measure local usage."
)]
pub struct Cli {
    /// Print debug messages. In MCP mode, print only worker process IDs.
    #[arg(long, global = true)]
    pub verbose: bool,

    /// The subcommand to execute.
    #[command(subcommand)]
    pub command: Command,
}

/// Available subcommands.
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Run an explicitly scoped, client-launched stdio MCP session.
    #[cfg(unix)]
    Serve {
        /// Required acknowledgement of stdio MCP mode.
        #[arg(long, required = true)]
        mcp: bool,
        /// Approved workspace roots, in root-index order. No implicit cwd grant.
        #[arg(long="root", required=true, action=clap::ArgAction::Append)]
        roots: Vec<PathBuf>,
        /// Full IDs of saved outputs the server may show.
        #[arg(long="artifact-id", action=clap::ArgAction::Append)]
        artifact_ids: Vec<String>,
    },
    /// Internal session-owned bounded worker; not a client-facing tool.
    #[cfg(unix)]
    #[command(hide = true)]
    McpWorker,

    /// Select and install explicitly chosen catalogue tools.
    Setup {
        /// Exact catalogue tool IDs; repeat or separate with commas.
        #[arg(long, value_delimiter = ',', conflicts_with = "preset")]
        tools: Vec<String>,
        /// Catalogue preset for compatible clients.
        #[arg(long, value_parser = preset_parser(), conflicts_with = "tools")]
        preset: Option<String>,
        /// Target a specific client: `claude`, `codex` or `opencode`.
        #[arg(short, long)]
        client: Option<String>,
        /// Automatically compact MCP tool schemas to minimize base token usage.
        #[arg(long)]
        compact: bool,
        /// Show what would be done without making changes.
        #[arg(long)]
        dry_run: bool,
        /// Skip confirmation prompts.
        #[arg(short, long)]
        yes: bool,
        /// Emit machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Show status of installed tools and client configs.
    Status {
        /// Emit machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Inspect core capabilities and managed integration configuration without probing clients.
    Inspect {
        /// Emit versioned content-free JSON.
        #[arg(long)]
        json: bool,
    },
    /// Review and apply core-owned management plans.
    #[cfg(unix)]
    Manage {
        /// Explicit management operation.
        #[command(subcommand)]
        command: ManagementCommand,
    },
    /// Run opt-in local performance benchmarks.
    Benchmark,
    /// Diagnose environment issues.
    Doctor {
        /// Emit machine-readable output.
        #[arg(long)]
        json: bool,
    },
    /// Repair missing or broken installations and settings.
    Repair {
        /// Skip confirmation prompts.
        #[arg(short, long)]
        yes: bool,
        /// Show what would be done without making changes.
        #[arg(long)]
        dry_run: bool,
        /// Repair only this tool (e.g. `rtk`); other tools are left untouched.
        #[arg(long)]
        tool: Option<String>,
    },
    /// Update installed tools.
    Update {
        /// Target a specific tool (default: all).
        tool: Option<String>,
        /// Only check GitHub for a newer Kedvio CLI release; changes nothing.
        #[arg(short, long)]
        check: bool,
    },
    /// Roll back a tool to its previous version.
    Rollback {
        /// Tool to roll back. You can omit the name if only one tool has multiple installed versions.
        tool: Option<String>,
    },
    /// Show aggregate local token-savings metrics.
    Savings {
        /// Report observed prompt-cache usage separately from compression savings.
        #[cfg(unix)]
        #[arg(long, conflicts_with_all = ["source", "tool", "category", "since", "until", "include_rtk", "include_rtk_commands", "cost_per_million", "watch"])]
        cache: bool,
        /// Explicit source root for one bounded refresh; otherwise read snapshots only.
        #[cfg(unix)]
        #[arg(long, requires_all = ["cache", "client"])]
        cache_root: Option<PathBuf>,
        /// Offline USD pricing assumptions for all selected observations (requires --client).
        #[cfg(unix)]
        #[arg(long, requires_all = ["cache", "client"])]
        cache_pricing: Option<PathBuf>,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
        /// Filter by metrics source.
        #[arg(long)]
        source: Option<String>,
        /// Filter by client.
        #[arg(long)]
        client: Option<String>,
        /// Filter by tool identifier.
        #[arg(long)]
        tool: Option<String>,
        /// Filter by command category.
        #[arg(long)]
        category: Option<String>,
        /// Include events at or after this ISO-8601 timestamp.
        #[arg(long)]
        since: Option<String>,
        /// Include events at or before this ISO-8601 timestamp.
        #[arg(long)]
        until: Option<String>,
        /// Include RTK's global aggregate summary (estimated; independent of Kedvio filters).
        #[arg(long)]
        include_rtk: bool,
        /// Read RTK's local command history read-only and list its commands within --since/--until,
        /// labelled by program and subcommand only; arguments and paths are never shown or stored.
        #[arg(long, conflicts_with = "watch")]
        include_rtk_commands: bool,
        /// List price in USD per million input tokens (default: $3.00 for Claude Sonnet).
        #[arg(long, default_value = "3.0")]
        cost_per_million: f64,
        /// Continuously watch live savings in the interactive terminal dashboard.
        #[arg(long, short, conflicts_with_all = ["json", "source", "client", "tool", "category", "since", "until"])]
        watch: bool,
    },
    /// Estimate where your agents' money goes, at list prices.
    #[cfg(unix)]
    Bill {
        /// Only this agent; otherwise Claude Code and Codex, separately.
        #[arg(long, value_enum)]
        client: Option<crate::metrics::transcripts::Client>,
        /// Only replies at or after this RFC 3339 time.
        #[arg(long)]
        since: Option<String>,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Manage opt-in local metrics recording and stored events.
    Metrics {
        /// Metrics action.
        #[command(subcommand)]
        command: MetricsCommand,
    },
    /// Manage the experimental, opt-in output optimizer for Claude Code, OpenCode and Codex.
    Optimize {
        /// Optimizer action.
        #[command(subcommand)]
        command: OptimizeCommand,
    },
    /// Inspect, enable, or disable managed MCP servers and addons.
    #[command(alias = "addon")]
    Mcp {
        /// MCP action.
        #[command(subcommand)]
        command: McpCommand,
    },
    /// Show the original output of a command Kedvio shortened.
    Expand {
        /// Saved output ID or its first few characters, shown with the shortened output.
        id: String,
        /// Only print the first N lines.
        #[arg(long)]
        head: Option<usize>,
        /// Only print the last N lines.
        #[arg(long)]
        tail: Option<usize>,
        /// Show details about the saved output instead of its contents.
        #[arg(long)]
        meta: bool,
    },
    /// Inspect or remove saved outputs.
    Artifacts {
        /// What to do with saved outputs.
        #[command(subcommand)]
        command: ArtifactsCommand,
    },
    /// Suggest rules for your agent's instruction file from recent Git commits and saved command outputs.
    Learn {
        /// Target instruction file (default: autodetect AGENTS.md or CLAUDE.md).
        #[arg(long)]
        target: Option<String>,
        /// Number of git commits to analyze (default: 20).
        #[arg(long, default_value = "20")]
        commits: usize,
        /// Automatically apply suggested rules without interactive confirmation.
        #[arg(long, short = 'y')]
        yes: bool,
        /// Only preview suggested rules without modifying instruction files.
        #[arg(long)]
        dry_run: bool,
    },
    /// Rank workspace modules by verified imports and emit a compact architectural digest.
    Map {
        /// Workspace directory.
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Maximum estimated tokens in the complete digest.
        #[arg(long, default_value_t = 500)]
        max_tokens: usize,
        /// Emit a bounded JSON digest.
        #[arg(long)]
        json: bool,
        /// Prioritize a workspace-relative source file and immediate import neighbors.
        #[arg(long)]
        focus: Vec<PathBuf>,
        /// Maximum source-file bytes; larger files are omitted.
        #[arg(long, default_value_t = 1_048_576)]
        max_file_size: u64,
    },
    /// Bundle workspace text with targeted redaction and an estimated token budget.
    Pack {
        /// Workspace directory.
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Destination file; default is stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Maximum estimated tokens in the complete serialized document.
        #[arg(long)]
        max_tokens: Option<usize>,
        /// Bundle serialization format.
        #[arg(long, value_enum, default_value = "xml")]
        format: crate::commands::pack::PackFormat,
        /// Maximum bytes per file; larger files receive skip markers.
        #[arg(long, default_value_t = 1_048_576)]
        max_file_size: u64,
        /// Include matching gitignore-style patterns; repeat to select several patterns.
        #[arg(long)]
        include: Vec<String>,
        /// Exclude matching patterns after workspace ignores and explicit inclusion.
        #[arg(long)]
        exclude: Vec<String>,
        /// Select tracked worktree files changed since a local commit (Git root only).
        #[arg(long)]
        changed_since: Option<String>,
        /// Print a schema-1 selection manifest without exporting source content.
        #[arg(long)]
        explain: bool,
        /// Disable targeted credential masking.
        #[arg(long)]
        no_redact: bool,
    },
    /// Generate a compact symbol outline (types, functions, classes, signatures) with line numbers.
    Outline {
        /// Source file to outline.
        path: PathBuf,
        /// Only show type, struct, enum, Rust trait and interface declarations.
        #[arg(long)]
        types_only: bool,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Launch the interactive terminal dashboard for live context savings telemetry.
    Dashboard {
        /// Compatibility flag. Dashboard includes installed RTK automatically.
        #[arg(long, hide = true)]
        include_rtk: bool,
        /// Refresh interval in milliseconds (default 1000, minimum 100).
        #[arg(long, default_value = "1000")]
        interval_ms: u64,
        /// Estimated cost in USD per million input tokens (default: $3.00).
        #[arg(long, default_value = "3.0")]
        cost_per_million: f64,
    },
    /// Internal hook entry point; invoked by Claude Code.
    #[command(hide = true)]
    OptimizeHook,
    /// Internal hook entry point recording MCP tool calls; invoked by Claude Code and Codex.
    #[command(hide = true)]
    ToolCallHook {
        /// Client whose hook invoked this command.
        #[arg(long)]
        client: String,
    },
    /// Internal bounded scalar-table encoder shared with the OpenCode plugin.
    #[command(hide = true)]
    EncodeToon,
    /// Record one aggregate hook event.
    #[command(hide = true)]
    MetricsRecord {
        /// Metrics producer.
        #[arg(long)]
        source: String,
        /// Tool identifier.
        #[arg(long)]
        tool: String,
        /// Client identifier.
        #[arg(long, default_value = "claude")]
        client: String,
        /// Coarse command category.
        #[arg(long, default_value = "other")]
        category: String,
        /// Input byte count.
        #[arg(long)]
        input_bytes: u64,
        /// Output byte count.
        #[arg(long)]
        output_bytes: u64,
        /// Whether processing fell open.
        #[arg(long, default_value_t = false)]
        failed_open: bool,
    },
    /// Remove all kedvio-managed tools and configs.
    Uninstall {
        /// Keep Kedvio's data: caches, saved outputs, usage history and the saved Context7 key.
        #[arg(long)]
        keep_cache: bool,
        /// Show what would be done without making changes.
        #[arg(long)]
        dry_run: bool,
        /// Skip confirmation prompts.
        #[arg(short, long)]
        yes: bool,
        /// Also remove the kedvio executable binary itself.
        #[arg(long)]
        purge: bool,
    },
    /// List detected AI coding clients.
    Clients,
    /// Print Kedvio's license and those of the libraries built into it.
    Licenses,
    /// List the tools available in Kedvio's catalogue.
    Tools {
        /// Print the tool list as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Preview a catalogue preset without changing configuration.
    Plan {
        /// Catalogue preset to preview.
        #[arg(long, default_value = "recommended", value_parser = preset_parser())]
        preset: String,
        /// Target a specific client: `claude`, `codex` or `opencode`.
        #[arg(short, long)]
        client: Option<String>,
        /// Emit machine-readable output.
        #[arg(long)]
        json: bool,
    },
}

/// User-facing metrics recording and ledger actions.
#[derive(Subcommand, Debug)]
pub enum MetricsCommand {
    /// Manage separately opted-in provider transcript accounting.
    #[cfg(unix)]
    Transcripts {
        /// Client whose independent consent and state will be used.
        #[arg(long, value_enum, default_value = "codex", global = true)]
        client: crate::metrics::transcripts::Client,
        /// Explicit transcript action; ordinary metrics consent is unrelated.
        #[command(subcommand)]
        command: TranscriptCommand,
    },
    /// Record MCP tool calls (server, tool, response size, duration) through client hooks.
    ToolCalls {
        /// Tool-call recording action.
        #[command(subcommand)]
        command: ToolCallsCommand,
    },
    /// Show whether recording is enabled and the stored event count.
    Status,
    /// Enable local aggregate metrics recording.
    Enable,
    /// Disable local aggregate metrics recording without deleting stored events.
    Disable,
    /// Delete stored events while preserving the recording preference.
    Reset {
        /// Skip the confirmation prompt.
        #[arg(short, long)]
        yes: bool,
        /// Delete Kedvio metrics events and reset RTK token statistics.
        #[arg(long)]
        all: bool,
    },
    /// Delete events older than the specified UTC timestamp.
    Prune {
        /// Delete events before an RFC 3339 timestamp.
        #[arg(long)]
        before: String,
        /// Skip the confirmation prompt.
        #[arg(short, long)]
        yes: bool,
    },
}

/// Tool-call recording hooks per client.
#[derive(Subcommand, Debug)]
pub enum ToolCallsCommand {
    /// Add the recording hook to a client.
    Enable {
        /// Client to record from: `claude` or `codex`.
        #[arg(long)]
        client: String,
    },
    /// Remove the recording hook from one client, or from all when omitted.
    Disable {
        /// Client to stop recording from.
        #[arg(long)]
        client: Option<String>,
    },
    /// Show which clients record tool calls.
    Status {
        /// Emit JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Separate transcript consent, bounded refresh and aggregate inspection.
#[cfg(unix)]
#[derive(Subcommand, Debug)]
pub enum TranscriptCommand {
    /// Grant consent to one explicit source root and history choice.
    Enable {
        /// Root containing the selected client's supported JSONL files.
        #[arg(long)]
        root: PathBuf,
        /// Include existing history or baseline it without importing counts.
        #[arg(long, value_enum)]
        history: crate::metrics::transcripts::History,
    },
    /// Read aggregate state without opening sources.
    Status {
        /// Emit content-free counts and coverage JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show per-response context use and compactions without opening sources.
    Timeline {
        /// Only responses and compactions at or after this RFC 3339 time.
        #[arg(long)]
        since: Option<String>,
        /// Emit the content-free timeline as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Scan a bounded fair slice while separate consent is enabled.
    Refresh {
        /// The same source root explicitly selected at enable time.
        #[arg(long)]
        root: PathBuf,
        /// Keep reading until nothing is left. Without it, one run reads at most four files.
        #[arg(long)]
        all: bool,
        /// Emit content-free counts and coverage JSON.
        #[arg(long)]
        json: bool,
    },
    /// Stop source reads while preserving counts and checkpoints.
    Disable,
    /// Delete transcript-derived state only; never source logs or RTK metrics.
    Reset {
        /// Confirm deletion in non-interactive use.
        #[arg(short, long)]
        yes: bool,
    },
}

/// Explicit enable, disable, and status actions for output optimization.
#[derive(Subcommand, Debug)]
pub enum OptimizeCommand {
    /// Show whether the output optimizer adapter or steering is enabled.
    Status,
    /// Enable output optimization for a supported client (`claude`, `opencode`, or `codex`).
    Enable {
        /// Target client (`claude`, `opencode`, or `codex`).
        #[arg(long)]
        client: String,
    },
    /// Disable selected owned optimization, or all mechanisms when no client is supplied.
    Disable {
        /// Only remove this client’s verified managed mechanism.
        #[arg(long)]
        client: Option<String>,
    },
}

/// Reviewed management actions supported by this core.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum ManagementAction {
    /// Apply only selected rules from an authenticated generated preview.
    ApplyLearnedRules,
    /// Remove selected saved outputs and keep recovery copies.
    PruneArtifacts,
    /// Enable separately consented provider accounting.
    EnableTranscriptAccounting,
    /// Stop provider ingestion while preserving counts.
    DisableTranscriptAccounting,
    /// Refresh an explicitly consented transcript source.
    RefreshTranscriptAccounting,
    /// Reset the selected set of measurements.
    ResetMeasurements,
    /// Prune output observations before a supplied cutoff.
    PruneMeasurements,
    /// Change only local output recording consent after review.
    SetOutputRecording,
    /// Remove owned selected-client integrations; retain the CLI and data.
    RemoveAllManaged,
    /// Install one catalogue tool for the selected clients.
    InstallTool,
    /// Update a tool Kedvio manages to its catalogue version.
    UpdateTool,
    /// Review updates for all eligible installed tools.
    UpdateAll,
    /// Repair a tool Kedvio manages.
    RepairTool,
    /// Switch to a version Kedvio kept and recorded.
    RollbackTool,
    /// Remove selected owned tool registrations.
    RemoveTool,
    /// Install the exact explicitly resolved official release.
    InstallRelease,
    /// Review catalogue installation and configuration for one CLI client.
    SetupClient,
    /// Configure the scoped Kedvio MCP server with explicit grants.
    ConnectMcp,
    /// Remove a verified owned Kedvio server registration.
    DisconnectMcp,
    /// Create a reviewed link in the selected home .local/bin.
    LinkTerminal,
    /// Install the reviewed running seed into the selected durable state root.
    InstallCore,
    /// Enable the selected optimizer mechanism.
    EnableOptimizer,
    /// Remove only the selected verified owned mechanism.
    DisableOptimizer,
}

/// Passive native report kinds.
#[cfg(unix)]
#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum ManagementQueryKind {
    /// Bounded lexical outline of an explicitly selected file.
    Outline,
    /// Approximate import-based map of an explicit workspace.
    Map,
    /// Generated guideline suggestions without instruction writes.
    LearnPreview,
    /// Explicit offline synthetic performance measurements.
    Benchmark,
    /// Preview the requested saved output.
    Artifact,
    /// Independent measurement consent and aggregate coverage.
    MeasurementSettings,
    /// Show how much space saved outputs use.
    Storage,
    /// Show the built-in catalogue and local registrations.
    Tools,
}

/// Explicit review arguments shared by the terminal and native management gateway.
#[cfg(unix)]
#[derive(clap::Args, Debug)]
pub struct ManagementPlanArgs {
    /// Requested operation.
    #[arg(long, value_enum)]
    pub action: ManagementAction,
    /// Authenticated generated guideline preview identifier.
    #[arg(long)]
    pub snapshot_id: Option<String>,
    /// Generated rule IDs selected for apply; no arbitrary rule text is accepted.
    #[arg(long = "rule-id")]
    pub rule_ids: Vec<String>,
    /// Explicit consent value for set-output-recording.
    #[arg(long, action = clap::ArgAction::Set)]
    pub enabled: Option<bool>,
    /// Explicit transcript source directory; never inferred from private sessions.
    #[arg(long)]
    pub source_root: Option<PathBuf>,
    /// Include existing history or baseline existing sources.
    #[arg(long, value_enum)]
    pub history: Option<crate::metrics::transcripts::History>,
    /// Measurements to clear with reset-measurements.
    #[arg(long, value_enum)]
    pub target: Option<crate::management::plan::MeasurementTarget>,
    /// Also reset verified RTK history, only with output reset.
    #[arg(long)]
    pub include_rtk: bool,
    /// Explicit cutoff for prune-measurements.
    #[arg(long)]
    pub before: Option<String>,
    /// Days to keep saved outputs.
    #[arg(long)]
    pub days: Option<u64>,
    /// Storage limit for saved outputs in MiB.
    #[arg(long)]
    pub max_mb: Option<u64>,
    /// Tool ID from the built-in catalogue.
    #[arg(long)]
    pub tool_id: Option<String>,
    /// Exact catalogue tools for setup-client; repeat or separate with commas.
    #[arg(long, value_delimiter = ',', conflicts_with = "preset")]
    pub tools: Vec<String>,
    /// Recommended bundle for reviewed setup-client.
    #[arg(long, value_parser = ["recommended"], conflicts_with = "tools")]
    pub preset: Option<String>,
    /// Explicit clients for tool lifecycle actions; repeat to select multiple.
    #[arg(long = "managed-client", value_enum)]
    pub clients: Vec<crate::management::plan::ManagedClient>,
    /// Explicit supported client.
    #[arg(long, value_enum)]
    pub client: Option<crate::management::plan::ManagedClient>,
    /// Trusted installed client CLI for reviewed native plugin setup.
    #[arg(long)]
    pub client_executable: Option<PathBuf>,
    /// Exact trusted running seed for install-core.
    #[arg(long)]
    pub seed: Option<PathBuf>,
    /// Opaque official release selection for install-release.
    #[arg(long)]
    pub selection_id: Option<String>,
    /// Packaged seed SHA-256 for install-core.
    #[arg(long)]
    pub expected_sha256: Option<String>,
    /// Explicit user-local terminal command destination.
    #[arg(long)]
    pub destination: Option<PathBuf>,
    /// Explicit read-only workspace grants for connect-mcp.
    #[arg(long = "workspace-root")]
    pub workspace_roots: Vec<PathBuf>,
    /// Full IDs of saved outputs to allow.
    #[arg(long = "artifact-id")]
    pub artifact_ids: Vec<String>,
    /// Emit versioned JSON.
    #[arg(long)]
    pub json: bool,
}

/// Review, apply, inspect or cancel a core-owned management operation.
#[cfg(unix)]
#[derive(Subcommand, Debug)]
pub enum ManagementCommand {
    /// Read bounded local reports without changing configuration or collecting data.
    Query {
        /// Explicit report kind.
        #[arg(long, value_enum)]
        kind: ManagementQueryKind,
        /// Full saved output ID or an unambiguous hexadecimal prefix of at least eight characters.
        #[arg(long)]
        artifact_id: Option<String>,
        /// Explicit source file for outline.
        #[arg(long)]
        path: Option<PathBuf>,
        /// Explicit workspace for map or learned-rule preview.
        #[arg(long)]
        workspace: Option<PathBuf>,
        /// Explicit instruction target within the selected workspace.
        #[arg(long)]
        target: Option<PathBuf>,
        /// Positive map budget, estimated using the existing heuristic.
        #[arg(long)]
        max_tokens: Option<usize>,
        /// Maximum recent commit subjects for learned-rule preview (at most 200).
        #[arg(long)]
        commit_count: Option<usize>,
        /// Emit versioned JSON.
        #[arg(long)]
        json: bool,
    },
    /// Resolve official release metadata without installing or changing client configuration.
    Release {
        /// Emit the versioned release selection or controlled error JSON.
        #[arg(long)]
        json: bool,
    },
    /// Generate a sanitized review plan without changing client configuration.
    Plan(Box<ManagementPlanArgs>),
    /// Apply a previously reviewed opaque plan ID.
    Apply {
        /// Reviewed plan identifier.
        #[arg(long)]
        id: String,
        /// Emit versioned JSON.
        #[arg(long)]
        json: bool,
    },
    /// Inspect progress without replaying configuration changes.
    Operation {
        /// Operation identifier.
        #[arg(long)]
        id: String,
        /// Emit versioned JSON.
        #[arg(long)]
        json: bool,
    },
    /// Request cancellation before the next uncommitted step.
    Cancel {
        /// Operation identifier.
        #[arg(long)]
        id: String,
        /// Emit versioned JSON.
        #[arg(long)]
        json: bool,
    },
}

/// Actions available under `kedvio mcp`.
#[derive(Subcommand, Debug)]
pub enum McpCommand {
    /// Configure the scoped Kedvio server for one explicitly selected client.
    #[cfg(unix)]
    Connect {
        /// Client: cursor, windsurf (legacy Cascade), devin, antigravity, vscode, claude-desktop, claude, codex or opencode.
        #[arg(long)]
        client: String,
        /// Explicit workspace roots; no implicit current-directory grant.
        #[arg(long="root", required=true, action=clap::ArgAction::Append)]
        roots: Vec<PathBuf>,
    },
    /// Remove only an unchanged Kedvio-managed scoped server entry.
    #[cfg(unix)]
    Disconnect {
        /// Target client identifier.
        #[arg(long)]
        client: String,
    },
    /// Verify a configured MCP command; Context7 optionally supports an online lookup.
    Check {
        /// MCP identifier: context7 or kedvio.
        tool: String,
        /// Configured client (default codex).
        #[arg(short, long, default_value = "codex")]
        client: String,
        /// Send a fixed public Rust documentation query to verify online access.
        #[arg(long)]
        online: bool,
    },
    /// Store a Context7 API key privately for a Kedvio-managed client entry.
    Auth {
        /// MCP identifier (currently context7).
        tool: String,
        /// Client: claude, codex or opencode.
        #[arg(short, long, default_value = "codex")]
        client: String,
        /// Read a key from bounded stdin instead of a masked interactive prompt.
        #[arg(long)]
        api_key_stdin: bool,
    },

    /// List configured MCP servers and their active status across clients.
    List {
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Enable an installed MCP server for one or all clients.
    Enable {
        /// Tool or MCP identifier (e.g. `serena`, `context7`, `codebase-memory`).
        tool: String,
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        #[arg(short, long)]
        client: Option<String>,
    },
    /// Disable an installed MCP server for one or all clients to conserve context tokens.
    Disable {
        /// Tool or MCP identifier (e.g. `serena`, `context7`, `codebase-memory`).
        tool: String,
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        #[arg(short, long)]
        client: Option<String>,
    },
    /// Compact tool metadata embedded directly in JSON or JSONC configuration.
    Compact {
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        #[arg(short, long)]
        client: Option<String>,
        /// Also remove embedded tool descriptions, in addition to parameter descriptions.
        #[arg(long)]
        aggressive: bool,
    },
    /// Restore original uncompacted MCP tool schemas from backup.
    Uncompact {
        /// Target a specific client (e.g. `claude`, `codex`, `opencode`).
        #[arg(short, long)]
        client: Option<String>,
    },
}

/// User-facing actions for inspecting and pruning stored artifacts.
#[derive(Subcommand, Debug)]
pub enum ArtifactsCommand {
    /// List saved tool outputs.
    List {
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
    },
    /// Remove saved outputs that exceed the age or storage limit.
    Prune {
        /// Maximum saved output age in days before pruning (default: your limit, 7 unless changed).
        #[arg(long)]
        days: Option<u64>,
        /// Maximum total space for saved outputs in MiB (default: your limit, 50 unless changed).
        #[arg(long)]
        max_mb: Option<u64>,
        /// Internal, used by the OpenCode plugin: prune only if that wasn't done in the last hour.
        #[arg(long, hide = true, conflicts_with_all = ["days", "max_mb"])]
        if_due: bool,
    },
    /// Show or change how long saved outputs are kept and how much space they may use.
    Limits {
        /// Days to keep an output, 1 to 90.
        #[arg(long)]
        days: Option<u64>,
        /// Megabytes to keep in total, 10 to 500.
        #[arg(long)]
        max_mb: Option<u64>,
    },
}

impl From<McpCommand> for crate::commands::mcp::McpAction {
    fn from(cmd: McpCommand) -> Self {
        match cmd {
            #[cfg(unix)]
            McpCommand::Connect { client, roots } => Self::Connect { client, roots },
            #[cfg(unix)]
            McpCommand::Disconnect { client } => Self::Disconnect { client },
            McpCommand::Check {
                tool,
                client,
                online,
            } => Self::Check {
                tool,
                client,
                online,
            },
            McpCommand::Auth {
                tool,
                client,
                api_key_stdin,
            } => Self::Auth {
                tool,
                client,
                api_key_stdin,
            },
            McpCommand::List { json } => Self::List { json },
            McpCommand::Enable { tool, client } => Self::Enable { tool, client },
            McpCommand::Disable { tool, client } => Self::Disable { tool, client },
            McpCommand::Compact { client, aggressive } => Self::Compact { client, aggressive },
            McpCommand::Uncompact { client } => Self::Uncompact { client },
        }
    }
}

/// Executes a parsed command, resolving default Kedvio paths.
pub fn run(cli: Cli) -> ExitCode {
    let paths = match crate::core::paths::KedvioPaths::new() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Failed to resolve kedvio paths: {e}");
            return ExitCode::FAILURE;
        }
    };
    run_with_paths(cli, &paths)
}

/// Executes a parsed command with explicit Kedvio paths.
pub fn run_with_paths(cli: Cli, paths: &crate::core::paths::KedvioPaths) -> ExitCode {
    #[cfg(unix)]
    if matches!(&cli.command, Command::McpWorker) {
        return match crate::commands::serve::worker() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    if matches!(&cli.command, Command::EncodeToon) {
        crate::optimizer::toon::encode_stdin();
        return ExitCode::SUCCESS;
    }
    if matches!(&cli.command, Command::OptimizeHook) {
        crate::commands::optimize::hook(paths);
        return ExitCode::SUCCESS;
    }
    if let Command::ToolCallHook { client } = &cli.command {
        crate::metrics::tool_calls::run_hook(paths, client, std::io::stdin().lock());
        return ExitCode::SUCCESS;
    }
    if let Command::MetricsRecord {
        source,
        tool,
        client,
        category,
        input_bytes,
        output_bytes,
        failed_open,
    } = &cli.command
    {
        return match crate::commands::metrics::record(
            paths,
            source,
            tool,
            client,
            category,
            *input_bytes,
            *output_bytes,
            *failed_open,
        ) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Error recording metrics: {error}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(unix)]
    let mcp_session = matches!(&cli.command, Command::Serve { .. });
    #[cfg(not(unix))]
    let mcp_session = false;
    let runtime = if mcp_session {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
    } else {
        tokio::runtime::Runtime::new()
    };
    let rt = match runtime {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Failed to initialize tokio runtime: {e}");
            return ExitCode::FAILURE;
        }
    };

    match cli.command {
        #[cfg(unix)]
        Command::Manage { command } => match crate::commands::manage::run(paths, command) {
            Ok(true) => ExitCode::SUCCESS,
            Ok(false) => ExitCode::FAILURE,
            Err(error) => {
                eprintln!("Management unavailable: {error}");
                ExitCode::FAILURE
            }
        },
        Command::Inspect { json } => match crate::commands::inspect::run(paths, json) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Inspection unavailable: {error}");
                ExitCode::FAILURE
            }
        },
        #[cfg(unix)]
        Command::Serve {
            mcp: _,
            roots,
            artifact_ids,
        } => {
            let result = rt.block_on(crate::commands::serve::run(
                paths,
                &roots,
                &artifact_ids,
                cli.verbose,
            ));
            // Bound teardown of session tasks after active workers are reaped.
            // Transport uses owned nonblocking pipes rather than stdio helpers.
            rt.shutdown_timeout(std::time::Duration::from_secs(1));
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("MCP session failed: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        #[cfg(unix)]
        Command::McpWorker => unreachable!("worker dispatched before runtime creation"),
        Command::Setup {
            tools,
            preset,
            client,
            compact,
            dry_run,
            yes,
            json,
        } => {
            if let Err(e) = rt.block_on(crate::commands::setup::run(
                paths,
                client.as_deref(),
                &tools,
                preset
                    .as_deref()
                    .map(crate::commands::plan::current_preset_name),
                dry_run,
                yes,
                json,
                compact,
            )) {
                eprintln!("Error during setup: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Plan {
            client,
            json,
            preset,
        } => {
            if let Err(e) = crate::commands::plan::run_for_preset(
                paths,
                client.as_deref(),
                crate::commands::plan::current_preset_name(&preset),
                json,
            ) {
                eprintln!("Error generating plan: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Status { json } => {
            if let Err(e) = crate::commands::status::run(paths, json) {
                eprintln!("Error checking status: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Benchmark => {
            if let Err(error) = crate::commands::benchmark::run() {
                eprintln!("Error running benchmarks: {error}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Licenses => {
            if let Err(e) = crate::commands::licenses::run() {
                eprintln!("Error printing licenses: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Clients => {
            if let Err(e) = crate::commands::clients::run(paths, false) {
                eprintln!("Error checking clients: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Tools { json } => {
            if let Err(e) = crate::commands::tools::run(paths, json) {
                eprintln!("Error listing tools: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Doctor { json } => {
            if let Err(e) = crate::commands::doctor::run(paths, json) {
                eprintln!("Error diagnosing environment: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Repair { yes, dry_run, tool } => {
            if let Err(e) = crate::commands::repair::run(paths, yes, dry_run, tool.as_deref()) {
                eprintln!("Error repairing environment: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Update { tool, check } => {
            if let Err(e) = rt.block_on(crate::commands::update::run(paths, tool.as_deref(), check))
            {
                eprintln!("Error during update: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Rollback { tool } => {
            if let Err(e) = crate::commands::rollback::run(paths, tool.as_deref()) {
                eprintln!("Error during rollback: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Savings {
            #[cfg(unix)]
            cache,
            #[cfg(unix)]
            cache_root,
            #[cfg(unix)]
            cache_pricing,
            json,
            source,
            client,
            tool,
            category,
            since,
            until,
            include_rtk,
            include_rtk_commands,
            cost_per_million,
            watch,
        } => {
            #[cfg(unix)]
            if cache {
                if let Err(e) = crate::commands::cache::run(
                    paths,
                    json,
                    client.as_deref(),
                    cache_root.as_deref(),
                    cache_pricing.as_deref(),
                ) {
                    eprintln!("Error reading cache report: {e}");
                    return ExitCode::FAILURE;
                }
                return ExitCode::SUCCESS;
            }
            if watch {
                if let Err(e) =
                    crate::dashboard::run_with_rtk(paths, 1000, cost_per_million, include_rtk)
                {
                    eprintln!("Error running dashboard: {e}");
                    return ExitCode::FAILURE;
                }
                return ExitCode::SUCCESS;
            }
            if let Err(e) = crate::commands::savings::run(
                paths,
                json,
                source.as_deref(),
                client.as_deref(),
                tool.as_deref(),
                category.as_deref(),
                since.as_deref(),
                until.as_deref(),
                include_rtk,
                include_rtk_commands,
                cost_per_million,
            ) {
                eprintln!("Error reading savings: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        #[cfg(unix)]
        Command::Bill {
            client,
            since,
            json,
        } => {
            if let Err(e) = crate::commands::bill::run(paths, client, since.as_deref(), json) {
                eprintln!("Error reading the bill check: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Dashboard {
            include_rtk: _,
            interval_ms,
            cost_per_million,
        } => {
            if let Err(e) = crate::dashboard::run(paths, interval_ms, cost_per_million) {
                eprintln!("Error running dashboard: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::MetricsRecord { .. } => {
            unreachable!("metrics recorder handled before runtime setup")
        }
        Command::Metrics { command } => {
            if let Err(e) = crate::commands::metrics::manage(paths, command) {
                eprintln!("Error managing metrics: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Optimize { command } => {
            if let Err(error) = crate::commands::optimize::run(paths, command) {
                eprintln!("Error managing optimizer: {error}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Mcp { command } => {
            if let Err(e) = crate::commands::mcp::run(paths, command.into()) {
                eprintln!("Error managing MCP servers: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Expand {
            id,
            head,
            tail,
            meta,
        } => {
            if let Err(e) = crate::commands::expand::run(paths, &id, head, tail, meta) {
                eprintln!("Could not show saved output: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Artifacts { command } => {
            let res = match command {
                ArtifactsCommand::List { json } => {
                    crate::commands::expand::list_artifacts(paths, json)
                }
                ArtifactsCommand::Prune { if_due: true, .. } => {
                    crate::state::artifacts::ArtifactStore::new(&paths.artifacts)
                        .prune_if_due()
                        .map(|_| ())
                }
                ArtifactsCommand::Prune { days, max_mb, .. } => {
                    crate::commands::expand::prune_artifacts(paths, days, max_mb)
                }
                ArtifactsCommand::Limits { days, max_mb } => {
                    crate::commands::expand::artifact_limits(paths, days, max_mb)
                }
            };
            if let Err(e) = res {
                eprintln!("Could not manage saved outputs: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Learn {
            target,
            commits,
            yes,
            dry_run,
        } => {
            if let Err(e) =
                crate::commands::learn::run(paths, target.as_deref(), commits, yes, dry_run)
            {
                eprintln!("Error running learn command: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::Map {
            dir,
            max_tokens,
            json,
            max_file_size,
            focus,
        } => {
            let options = crate::commands::map::MapOptions {
                dir,
                max_tokens,
                json,
                max_file_size,
            };
            match crate::commands::map::run_focused(&options, &focus) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Error generating module map: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Pack {
            dir,
            output,
            max_tokens,
            format,
            max_file_size,
            no_redact,
            include,
            exclude,
            changed_since,
            explain,
        } => {
            let options = crate::commands::pack::PackOptions {
                dir,
                output,
                max_tokens,
                format,
                max_file_size,
                no_redact,
            };
            let selection = crate::commands::pack::PackSelection {
                include,
                exclude,
                changed_since,
            };
            let result = if explain {
                crate::commands::pack::explain_selected(&options, &selection).and_then(|manifest| {
                    use std::io::Write;
                    std::io::stdout()
                        .lock()
                        .write_all(manifest.as_bytes())
                        .map_err(Into::into)
                })
            } else {
                crate::commands::pack::run_selected(paths, options, &selection)
            };
            match result {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Error packing workspace: {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Command::Outline {
            path,
            types_only,
            json,
        } => {
            if let Err(e) = crate::commands::outline::run(paths, &path, types_only, json) {
                eprintln!("Error generating outline: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Command::EncodeToon | Command::OptimizeHook | Command::ToolCallHook { .. } => {
            unreachable!("internal hook handled before runtime setup")
        }
        Command::Uninstall {
            keep_cache,
            dry_run,
            yes,
            purge,
        } => {
            if let Err(e) = crate::commands::uninstall::run(paths, keep_cache, dry_run, yes, purge)
            {
                eprintln!("Error during uninstall: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
    }
}
