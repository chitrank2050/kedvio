//! RTK (Rust Token Killer) tool integration.
//!
//! Installs `rtk` as a native binary with SHA-256 verification, staging isolation,
//! atomic symlink management (`tools/rtk/current`), Claude Code PreToolUse hook configuration,
//! Codex and OpenCode managed instructions (`AGENTS.md`), and shell profile PATH configuration.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;
use tracing::info;

use crate::clients::{Capability, ClientAdapter, HookSpec, ShellManager};
use crate::commands::rollback::version_order;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::download;
use crate::platform;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for RTK.
pub const RTK_TOOL_ID: &str = "rtk";

/// Default pinned version for RTK.
pub const DEFAULT_RTK_VERSION: &str = "1.4.0";

/// Binary name for RTK executable.
pub const DEFAULT_BINARY_NAME: &str = "rtk";

/// Default smoke test timeout in seconds.
pub const DEFAULT_SMOKE_TIMEOUT_SECS: u64 = 15;

/// More output than this from a version check is dropped.
const MAX_SMOKE_BYTES: u64 = 1024 * 1024;

/// Default prebuilt release archive URL for macOS Apple Silicon.
pub const DEFAULT_DOWNLOAD_URL: &str =
    "https://github.com/rtk-ai/rtk/releases/download/v1.4.0/rtk-oss-aarch64-apple-darwin.tar.gz";

/// Expected SHA-256 digest of the prebuilt release archive.
pub const DEFAULT_SHA256: &str =
    "sha256:a8914701b8b7406924b48f2427e819c79fc6e0a56c7f4ef871301cf4fe1b56cc";

/// Manages installation, updates, shell profile configuration, hooks, and removal of RTK.
#[derive(Debug, Clone)]
pub struct RtkIntegration {
    paths: KedvioPaths,
    shell_manager: ShellManager,
    version: String,
    url: String,
    sha256: String,
    switched_off: super::SwitchedOff,
}

impl RtkIntegration {
    /// Creates an RTK integration manager with default pinned release and checksum.
    pub fn new(paths: KedvioPaths, shell_manager: ShellManager) -> Self {
        Self {
            paths,
            shell_manager,
            version: DEFAULT_RTK_VERSION.to_string(),
            url: DEFAULT_DOWNLOAD_URL.to_string(),
            sha256: DEFAULT_SHA256.to_string(),
            switched_off: super::SwitchedOff::default(),
        }
    }

    /// Creates an RTK integration manager with custom archive parameters (useful for tests and updates).
    pub fn with_archive(
        paths: KedvioPaths,
        shell_manager: ShellManager,
        version: impl Into<String>,
        url: impl Into<String>,
        sha256: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            shell_manager,
            version: version.into(),
            url: url.into(),
            sha256: sha256.into(),
            switched_off: super::SwitchedOff::default(),
        }
    }

    /// Returns the root directory for RTK (`tools/rtk`).
    pub fn tool_dir(&self) -> PathBuf {
        self.paths.tools.join(RTK_TOOL_ID)
    }

    /// Returns the versions directory (`tools/rtk/versions`).
    pub fn versions_dir(&self) -> PathBuf {
        self.tool_dir().join("versions")
    }

    /// Returns the directory for this specific version (`tools/rtk/versions/<version>`).
    pub fn version_dir(&self) -> PathBuf {
        self.versions_dir().join(&self.version)
    }

    /// Returns the path to the `current` symlink (`tools/rtk/current`).
    pub fn current_symlink(&self) -> PathBuf {
        self.tool_dir().join("current")
    }

    /// Returns the path to the installed `rtk` binary via `current`.
    pub fn binary_path(&self) -> PathBuf {
        self.current_symlink().join(DEFAULT_BINARY_NAME)
    }

    /// Chooses what happens for clients where the user removed this tool's hook.
    pub fn with_switched_off(mut self, switched_off: super::SwitchedOff) -> Self {
        self.switched_off = switched_off;
        self
    }

    /// Returns the hooks directory (`tools/rtk/hooks`).
    pub fn hooks_dir(&self) -> PathBuf {
        self.tool_dir().join("hooks")
    }

    /// Returns the path to the generated PreToolUse hook script.
    pub fn hook_script_path(&self) -> PathBuf {
        self.hooks_dir().join("rtk-bash-filter.sh")
    }

    /// Returns the hook specification for Claude Code.
    pub fn hook_spec(&self) -> HookSpec {
        HookSpec {
            id: RTK_TOOL_ID.to_string(),
            name: "RTK Bash Output Filter".to_string(),
            version: self.version.clone(),
            client: "claude".to_string(),
            matcher: "Bash".to_string(),
            event: "PreToolUse".into(),
            timeout: None,
            command: format!(
                "bash '{}'",
                self.hook_script_path()
                    .display()
                    .to_string()
                    .replace('\'', "'\\''")
            ),
        }
    }

    /// Generates the content of the PreToolUse hook script.
    pub fn generate_hook_script(&self) -> String {
        let metrics_enabled_file = self.paths.metrics.with_extension("enabled");
        format!(
            r#"#!/bin/bash
# BEGIN KEDVIO MANAGED: rtk
# Claude Code sends tool input as JSON on stdin. Only rewrite; never execute it.
command -v jq >/dev/null 2>&1 || exit 0
METRICS_ENABLED_FILE=${{KEDVIO_METRICS_ENABLED_FILE:-{metrics_enabled_file}}}

# Metrics run asynchronously and each recorder attempt is killed after one
# second; accounting can never delay the client hook response.
record_metrics() {{
  [ -f "$METRICS_ENABLED_FILE" ] || return 0
  METRICS_BIN=${{KEDVIO_METRICS_BIN:-$(command -v kedvio 2>/dev/null || true)}}
  [ -x "$METRICS_BIN" ] || return 0
  FAILED_OPEN_FLAG=()
  [ "$3" = "true" ] && FAILED_OPEN_FLAG=(--failed-open)
  (
    run_recorder() {{
      "$METRICS_BIN" metrics-record "$@" >/dev/null 2>&1 &
      METRICS_PID=$!
      (
        sleep 1
        kill "$METRICS_PID" 2>/dev/null || true
      ) >/dev/null 2>&1 &
      WATCHDOG_PID=$!
      if wait "$METRICS_PID" 2>/dev/null; then
        METRICS_STATUS=0
      else
        METRICS_STATUS=$?
      fi
      kill "$WATCHDOG_PID" 2>/dev/null || true
      # 143 means the watchdog's SIGTERM ended it.
      [ "$METRICS_STATUS" -eq 143 ] && METRICS_STATUS=124
      return "$METRICS_STATUS"
    }}

    CATEGORY="${{4:-other}}"
    if ! run_recorder --source rtk --tool rtk --client "${{KEDVIO_CLIENT:-claude}}" --category "$CATEGORY" --input-bytes "$1" --output-bytes "$2" "${{FAILED_OPEN_FLAG[@]}}"; then
      if [ "$METRICS_STATUS" -eq 124 ]; then
        OUTCOME_CATEGORY=recorder_timeout
      else
        OUTCOME_CATEGORY=recorder_failure
      fi
      # Make one bounded, aggregate-only attempt to save why recording failed.
      run_recorder --source rtk --tool metrics-recorder --client "${{KEDVIO_CLIENT:-claude}}" --category "$OUTCOME_CATEGORY" --input-bytes 0 --output-bytes 0 --failed-open || true
    fi
  ) </dev/null >/dev/null 2>&1 &
}}

INPUT=$(cat)
CMD=$(printf '%s' "$INPUT" | jq -er 'select(.tool_name == "Bash") | .tool_input.command | select(type == "string")' 2>/dev/null) || exit 0
[ -n "$CMD" ] || exit 0
RTK_BIN=${{KEDVIO_RTK_BIN:-{bin_path}}}
[ -x "$RTK_BIN" ] || exit 0
# RTK returns 3 for valid rewrites that must retain native client approval.
REWRITE_STATUS=0
REWRITTEN=$("$RTK_BIN" rewrite "$CMD" 2>/dev/null) || REWRITE_STATUS=$?
case "$REWRITE_STATUS" in
  0|3) ;;
  *) exit 0 ;;
esac
[ -n "$REWRITTEN" ] && [ "$REWRITTEN" != "$CMD" ] || exit 0

ORIG_BYTES=$(printf '%s' "$CMD" | wc -c 2>/dev/null | tr -d ' ' || echo 0)
REWRITTEN_BYTES=$(printf '%s' "$REWRITTEN" | wc -c 2>/dev/null | tr -d ' ' || echo 0)

# Classify by the command's first word only; arguments are never recorded.
# Leading `cd … &&`, `NAME=value` assignments and sudo/env/time wrappers are skipped.
# Keep in step with `kedvio::metrics::command_category`.
HEAD_CMD=$CMD
CD_PREFIX='^[[:space:]]*cd[[:space:]]+[^;&|]*(&&|;)[[:space:]]*'
ASSIGN_PREFIX='^[[:space:]]*[A-Za-z_][A-Za-z0-9_]*=[^[:space:]]*[[:space:]]+'
WRAPPER_PREFIX='^[[:space:]]*(sudo|env|time|command|exec|nice)[[:space:]]+'
while [[ $HEAD_CMD =~ $CD_PREFIX ]] || [[ $HEAD_CMD =~ $ASSIGN_PREFIX ]] || [[ $HEAD_CMD =~ $WRAPPER_PREFIX ]]; do
  HEAD_CMD=${{HEAD_CMD:${{#BASH_REMATCH[0]}}}}
done
HEAD_CMD=${{HEAD_CMD#"${{HEAD_CMD%%[![:space:]]*}}"}}
CMD_WORD=${{HEAD_CMD%%[[:space:];&|]*}}
CMD_WORD=${{CMD_WORD##*/}}
case "$CMD_WORD" in
  git|gh) CMD_CATEGORY="git" ;;
  cargo|rustc|rustup) CMD_CATEGORY="cargo" ;;
  npm|npx|pnpm|pnpx|yarn|bun|bunx) CMD_CATEGORY="package-manager" ;;
  python|python3|pip|pip3|uv|uvx|pytest|poetry) CMD_CATEGORY="python" ;;
  swift|swiftc|xcodebuild|xcrun) CMD_CATEGORY="swift" ;;
  go) CMD_CATEGORY="go" ;;
  grep|rg|find|fd|ag) CMD_CATEGORY="search" ;;
  ls|cat|head|tail|tree|wc|sed|awk|du|stat) CMD_CATEGORY="files" ;;
  docker|docker-compose|podman|kubectl) CMD_CATEGORY="containers" ;;
  make|cmake|just|gradle|gradlew|mvn) CMD_CATEGORY="build" ;;
  *) CMD_CATEGORY="other" ;;
esac

record_metrics "$ORIG_BYTES" "$REWRITTEN_BYTES" false "$CMD_CATEGORY"

printf '%s' "$INPUT" | jq -c --arg cmd "$REWRITTEN" '{{hookSpecificOutput: {{hookEventName: "PreToolUse", updatedInput: (.tool_input + {{command: $cmd}})}}}}'
# END KEDVIO MANAGED: rtk
"#,
            bin_path = format_args!(
                "'{}'",
                self.binary_path()
                    .display()
                    .to_string()
                    .replace('\'', "'\\''")
            ),
            metrics_enabled_file = format_args!(
                "'{}'",
                metrics_enabled_file
                    .display()
                    .to_string()
                    .replace('\'', "'\\''")
            )
        )
    }

    /// Returns the contents of the smart wrapper script for the RTK binary.
    pub fn generate_wrapper_script() -> &'static str {
        r#"#!/bin/sh
# Keep RTK's own storage configuration; never redirect history to a shared file.

# Direct bypass for tools that RTK has no CLI parser for (prevents fatal unrecognized subcommand errors)
# and tools that manage their own compression (such as kedvio outline)
case "$1" in
    kedvio|node|sed|cat|python|python3|sh|bash|zsh|awk|grep|which|head|tail|agent-browser)
        exec "$@"
        ;;
esac

# Codex shell commands may read the installed opt-in marker while SQLite
# cannot create its journal in Application Support. Darwin supplies a
# private per-user temp directory shared with the ordinary dashboard.
if [ -n "${CODEX_THREAD_ID:-}" ] && [ -z "${RTK_DB_PATH+x}" ] &&
   [ -z "${KEDVIO_ROOT+x}" ] && [ -z "${XDG_DATA_HOME+x}" ] &&
   [ "$1" != gain ] && [ "$1" != init ] &&
   [ -f "$HOME/Library/Application Support/Kedvio/metrics.enabled" ] &&
   [ ! -w "$HOME/Library/Application Support/rtk" ]; then
    user_tmp=$(/usr/bin/getconf DARWIN_USER_TEMP_DIR 2>/dev/null) || user_tmp=
    if [ -n "$user_tmp" ] && [ ! -L "${user_tmp%/}" ] &&
       [ "$(/usr/bin/stat -f '%u:%Lp' "${user_tmp%/}" 2>/dev/null)" = "$(/usr/bin/id -u):700" ]; then
        private_dir="${user_tmp%/}/kedvio-rtk"
        (umask 077 && mkdir "$private_dir") 2>/dev/null || :
        if [ ! -L "$private_dir" ] &&
           [ "$(/usr/bin/stat -f '%u:%Lp' "$private_dir" 2>/dev/null)" = "$(/usr/bin/id -u):700" ] &&
           [ ! -L "$private_dir/history.db" ]; then
            export RTK_DB_PATH="$private_dir/history.db"
        fi
    fi
fi

# Auto-route package manager tool executions to RTK native filters:
# e.g., "rtk pnpm exec vitest ..." -> "rtk-bin vitest ..."
# e.g., "rtk npx vitest ..." -> "rtk-bin vitest ..."
if [ "$1" = "pnpm" ] && [ "$2" = "exec" ]; then
    shift 2
    case "$1" in
        vitest|tsc|prettier|lint|eslint|jest|playwright|cargo|pytest)
            exec "$(dirname "$0")/rtk-bin" "$@"
            ;;
        *)
            exec pnpm exec "$@"
            ;;
    esac
elif [ "$1" = "npx" ] || [ "$1" = "bunx" ]; then
    tool="$1"
    shift 1
    case "$1" in
        vitest|tsc|prettier|lint|eslint|jest|playwright|cargo|pytest)
            exec "$(dirname "$0")/rtk-bin" "$@"
            ;;
        *)
            exec "$tool" "$@"
            ;;
    esac
fi

exec "$(dirname "$0")/rtk-bin" "$@"
"#
    }

    /// Deploys the smart wrapper script and real binary into `version_dir`.
    pub fn deploy_wrapper(version_dir: &Path) -> Result<(), KedvioError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let version_binary = version_dir.join(DEFAULT_BINARY_NAME);
            let real_bin = version_dir.join("rtk-bin");

            if version_binary.is_file() && !real_bin.exists() {
                // Writing the wrapper after a failed move would destroy the only copy of RTK.
                fs::rename(&version_binary, &real_bin)?;
            }

            let wrapper = Self::generate_wrapper_script();
            fs::write(&version_binary, wrapper)?;
            fs::set_permissions(&version_binary, fs::Permissions::from_mode(0o755))?;
            if real_bin.exists() {
                let _ = fs::set_permissions(&real_bin, fs::Permissions::from_mode(0o755));
            }
        }
        platform::clear_quarantine(version_dir).ok();
        Ok(())
    }

    /// Content for Codex `~/.codex/RTK.md` managed by Kedvio.
    pub fn codex_rtk_md_content() -> &'static str {
        "# RTK (Rust Token Killer)\n\nPrefix verbose CLI commands with `rtk` to compress output tokens before processing:\n- Test runners: `rtk cargo test`, `rtk vitest`, `rtk pytest`, `rtk npm test`\n- Version control: `rtk git status`, `rtk git diff`, `rtk git log`\n- Build & inspection: `rtk cargo clippy`, `rtk ls src/`\n\nKeep the prefix inside chains: `rtk git add . && rtk git commit -m \"msg\"`.\n\nDo NOT prefix:\n- `kedvio outline`: Run `kedvio outline <path>` directly (lexical-structural outlines with approximate line spans; inspect source slices for implementation details).\n- Scripting & runtime commands: Run `node`, `python3`, `sed`, `cat`, `awk`, `sh`, `bash` directly without `rtk`.\n\n# Command output\n\nFiltering can drop details, including errors. Use `rtk proxy <cmd>` when exact output matters.\n\n## About RTK\n\n- `rtk gain` / `rtk gain --history` — token savings, overall and per command.\n- `rtk proxy <cmd>` — run a command unfiltered, still tracked.\n- `RTK_DISABLED=1 <cmd>` — skip RTK for one command.\n"
    }

    /// Returns the markdown text for managed instructions in `AGENTS.md`.
    pub fn managed_instructions(&self) -> &'static str {
        "When running verbose CLI commands (such as `cargo test`, `npm test`, `git status`, \
        `pytest`), prefix them with `rtk` (e.g. `rtk cargo test`) to compress and filter output \
        tokens before processing. Never prefix `node`, `sed`, `cat`, `python`, or `kedvio`.\n\n\
        To preserve context window and reduce prefill latency on local models:\n\
        - Before reading files, use `codebase-memory` or `serena` MCP tools to locate symbols and call sites.\n\
        - For files over 150 lines, inspect symbol outline with `kedvio outline <path>` before full file read.\n\
        - Never read whole files over 150 lines without specifying line slices (`StartLine`/`EndLine`).\n\
        - Filter command outputs and avoid broad repository-wide searches."
    }

    /// Installs RTK by downloading and verifying the release archive, extracting,
    /// configuring symlinks, deploying hooks, and writing managed instructions.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if download, verification, extraction, or client configuration fails.
    pub async fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        info!(
            version = %self.version,
            url = %self.url,
            "Downloading and verifying RTK release archive"
        );
        let archive_path =
            download::download_and_verify(&self.url, &self.sha256, &self.paths).await?;

        self.install_from_archive(&archive_path, adapters)
    }

    /// Every readable RTK receipt: this version's first, then the others from newest to oldest.
    fn recorded_receipts(&self) -> Vec<Receipt> {
        let mut receipts: Vec<Receipt> = Receipt::all(&self.paths.receipts, RTK_TOOL_ID)
            .into_iter()
            .flatten()
            .filter(|receipt: &Receipt| {
                receipt.tool == RTK_TOOL_ID && receipt.schema_version == RECEIPT_SCHEMA_VERSION
            })
            .collect();
        receipts.sort_by_cached_key(|receipt| {
            std::cmp::Reverse((
                receipt.version == self.version,
                version_order(&receipt.version),
            ))
        });
        receipts
    }

    /// Whether RTK's own file for `client` came from Kedvio, as far as the receipts can tell: one
    /// says so, or one is damaged.
    fn may_own_client_file(&self, client: &str, receipts: &[Receipt]) -> bool {
        Receipt::all(&self.paths.receipts, RTK_TOOL_ID)
            .iter()
            .any(Option::is_none)
            || receipts.iter().any(|receipt| {
                receipt.clients.get(client).is_some_and(|change| {
                    ["codex_guidance", "opencode_plugin"]
                        .iter()
                        .any(|key| change.entry_content.get(key).is_some())
                })
            })
    }

    /// The latest ownership record stored under `key` for `client` by any retained version, so
    /// files Kedvio created stay owned across updates, including one client at a time.
    fn recorded_ownership(&self, client: &str, key: &str) -> Option<serde_json::Value> {
        self.recorded_receipts()
            .iter()
            .filter(|receipt| receipt.version != self.version || receipt.checksum == self.sha256)
            .find_map(|receipt| receipt.clients.get(client)?.entry_content.get(key).cloned())
    }

    /// The RTK file Kedvio adds to `adapter`'s configuration, when the client has one.
    fn client_file(adapter: &dyn ClientAdapter) -> Option<PathBuf> {
        let name = match adapter.id() {
            "codex" => "RTK.md",
            "opencode" => "plugins/rtk.ts",
            _ => return None,
        };
        Some(adapter.instructions_file_path()?.parent()?.join(name))
    }

    /// The newest receipt that set RTK up for `client`, if its record is well formed.
    fn client_receipt(&self, client: &str) -> Option<Receipt> {
        self.recorded_receipts()
            .into_iter()
            .find(|receipt| receipt.clients.contains_key(client))
            .filter(|receipt| receipt.clients[client].entry_content.is_object())
    }

    /// Whether RTK was set up for this client but its Codex guidance or OpenCode plugin is gone.
    ///
    /// Any existing path counts as present, including a broken link the user manages.
    pub fn client_file_missing(&self, adapter: &dyn ClientAdapter) -> bool {
        let Some(file) = Self::client_file(adapter) else {
            return false;
        };
        let client_exists = adapter
            .instructions_file_path()
            .and_then(|path| path.parent().map(Path::is_dir))
            .unwrap_or(false);
        client_exists
            && matches!(
                fs::symlink_metadata(&file),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound
            )
            && self.client_receipt(adapter.id()).is_some()
    }

    /// Recreates a missing Codex `RTK.md` with its include line and records their ownership.
    ///
    /// Returns `false` without writing anything when the file exists or RTK was not installed
    /// for Codex.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the guidance or the receipt cannot be read or written.
    pub fn restore_codex_guidance(&self, adapter: &dyn ClientAdapter) -> Result<bool, KedvioError> {
        let (Some(agents), Some(rtk_md)) =
            (adapter.instructions_file_path(), Self::client_file(adapter))
        else {
            return Ok(false);
        };
        if !self.client_file_missing(adapter) {
            return Ok(false);
        }
        let prior = self.recorded_ownership(adapter.id(), "codex_guidance");
        let owned = Self::write_codex_guidance(&agents, &rtk_md, prior.as_ref())?;
        self.record_ownership(adapter.id(), "codex_guidance", owned)?;
        Ok(true)
    }

    /// Recreates a missing OpenCode plugin and records its ownership.
    ///
    /// Returns `false` without writing anything when the plugin exists, RTK was not installed
    /// for OpenCode, or the installed binary cannot generate the plugin.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the plugin or the receipt cannot be read or written.
    pub fn restore_opencode_plugin(
        &self,
        adapter: &dyn ClientAdapter,
    ) -> Result<bool, KedvioError> {
        let Some(plugin) = Self::client_file(adapter) else {
            return Ok(false);
        };
        if !self.client_file_missing(adapter) {
            return Ok(false);
        }
        let Some(generated) = Self::generate_opencode_plugin(&self.binary_path())? else {
            return Ok(false);
        };
        // Record ownership first: a hash without a file is harmless, an unrecorded file is not.
        self.record_ownership(
            adapter.id(),
            "opencode_plugin",
            json!({"sha256": download::checksum::sha256_bytes(generated.as_bytes())}),
        )?;
        crate::clients::context7_guidance::write_verified(
            &plugin,
            &generated,
            None,
            &plugin.with_extension("ts.kedvio-backup"),
        )?;
        Ok(true)
    }

    /// Stores `owned` under `key` in the newest receipt that set RTK up for `client`.
    fn record_ownership(
        &self,
        client: &str,
        key: &str,
        owned: serde_json::Value,
    ) -> Result<(), KedvioError> {
        let mut receipt = self
            .client_receipt(client)
            .ok_or_else(|| KedvioError::Other(format!("No RTK receipt for {client}")))?;
        if let Some(entry) = receipt
            .clients
            .get_mut(client)
            .and_then(|change| change.entry_content.as_object_mut())
        {
            entry.insert(key.to_string(), owned);
        }
        receipt.save(&self.paths.receipts)?;
        Ok(())
    }

    /// Generates RTK's OpenCode plugin in a throwaway home and returns its content.
    ///
    /// `rtk init` also registers hooks and guidance for other clients, creates a user filter
    /// template and opens its history database. None of that belongs to this installation, so
    /// only the plugin leaves the temporary directory.
    fn generate_opencode_plugin(binary: &Path) -> Result<Option<String>, KedvioError> {
        let private = tempfile::tempdir()?;
        let home = private.path();
        fs::create_dir_all(home.join(".claude"))?;
        fs::create_dir_all(home.join(".config/opencode"))?;
        let output = Command::new(binary)
            .env_clear()
            .env(
                "PATH",
                std::env::var_os("PATH").unwrap_or_else(|| "/usr/bin:/bin".into()),
            )
            .env("HOME", home)
            .env("CODEX_HOME", home.join(".codex"))
            .env("CLAUDE_CONFIG_DIR", home.join(".claude"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_CACHE_HOME", home.join(".cache"))
            .env("XDG_STATE_HOME", home.join(".local/state"))
            .env("TMPDIR", home)
            .env("RTK_DB_PATH", home.join("init.db"))
            .env("RTK_TELEMETRY_DISABLED", "1")
            .current_dir(home)
            .args(["init", "-g", "--opencode"])
            .output()?;
        if !output.status.success() {
            return Ok(None);
        }
        let plugin =
            crate::clients::context7_guidance::read(&home.join(".config/opencode/plugins/rtk.ts"))?;
        if plugin
            .as_ref()
            .is_some_and(|text| text.contains(home.to_string_lossy().as_ref()))
        {
            return Err(KedvioError::Other(
                "Native RTK guidance embeds temporary initialization state; refusing ownership"
                    .into(),
            ));
        }
        Ok(plugin)
    }

    /// Writes Codex `RTK.md` and its include line, returning the ownership record.
    ///
    /// An include line that `prior` already recorded as Kedvio's stays owned.
    fn write_codex_guidance(
        agents: &Path,
        rtk_md: &Path,
        prior: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, KedvioError> {
        let content = Self::codex_rtk_md_content();
        let previous = crate::clients::context7_guidance::read(agents)?;
        crate::clients::context7_guidance::write_verified(
            rtk_md,
            content,
            None,
            &rtk_md.with_extension("md.kedvio-backup"),
        )?;
        let include = format!("@{}", rtk_md.display());
        let text = previous.as_deref().unwrap_or_default();
        let added = !text.lines().any(|line| line.trim() == include);
        if added {
            if let Err(error) = crate::clients::context7_guidance::write_verified(
                agents,
                &crate::clients::instructions::append(text, &include),
                previous.as_deref(),
                &agents.with_extension("md.kedvio-backup"),
            ) {
                // Without a receipt, a retry would mistake the new file for the user's.
                let _ = fs::remove_file(rtk_md);
                return Err(error);
            }
        }
        let owned_before = prior.is_some_and(|prior| {
            prior["include_owned"] == json!(true) && prior["include"] == json!(include)
        });
        Ok(json!({
            "content": content,
            "include": include,
            "include_owned": added || owned_before,
        }))
    }

    /// Installs RTK directly from a local archive path.
    ///
    /// Extracts into staging, applies executable permissions, moves atomically into
    /// the version directory, creates the `current` symlink, runs smoke tests,
    /// deploys the hook script, configures clients, and adds to shell PATH.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if extraction, symlinking, health check, or client configuration fails.
    pub fn install_from_archive(
        &self,
        archive_path: &Path,
        adapters: &[&dyn ClientAdapter],
    ) -> Result<Receipt, KedvioError> {
        let staging_dir = download::staging::create_staging_dir(&self.paths, RTK_TOOL_ID)?;

        info!(
            archive = %archive_path.display(),
            staging = %staging_dir.display(),
            "Extracting RTK archive into staging directory"
        );
        download::extract_archive(archive_path, &staging_dir)?;

        // Find the rtk binary in the extracted contents
        let binary_in_staging =
            find_binary_in_dir(&staging_dir, DEFAULT_BINARY_NAME).ok_or_else(|| {
                KedvioError::Other(format!(
                    "Could not find binary '{DEFAULT_BINARY_NAME}' in extracted archive"
                ))
            })?;

        // Ensure binary is executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&binary_in_staging, fs::Permissions::from_mode(0o755))?;
        }

        // Clear Apple quarantine
        platform::clear_quarantine(&staging_dir).ok();

        // Prepare destination version directory
        let version_dir = self.version_dir();
        if let Some(parent) = version_dir.parent() {
            fs::create_dir_all(parent)?;
        }
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // Move staging directory into version directory
        if binary_in_staging.parent() != Some(&staging_dir) {
            let parent_folder = binary_in_staging
                .parent()
                .ok_or_else(|| KedvioError::Other("Invalid binary parent directory".into()))?;
            download::atomic_rename(parent_folder, &version_dir)?;
            download::staging::remove_staging_dir(&staging_dir);
        } else {
            download::atomic_rename(&staging_dir, &version_dir)?;
        }

        // Ensure binary in version dir has executable permissions and sandbox wrapper
        let version_binary = version_dir.join(DEFAULT_BINARY_NAME);
        #[cfg(unix)]
        {
            Self::deploy_wrapper(&version_dir)?;
        }
        platform::clear_quarantine(&version_dir).ok();

        // Atomically create or swap the `current` symlink
        create_atomic_symlink(&version_dir, &self.current_symlink())?;

        // Run smoke test / health check
        self.health_check()?;

        // Deploy hook script
        let hooks_dir = self.hooks_dir();
        fs::create_dir_all(&hooks_dir)?;
        let hook_script = self.hook_script_path();
        fs::write(&hook_script, self.generate_hook_script())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook_script, fs::Permissions::from_mode(0o755))?;
        }

        let mut client_changes = BTreeMap::new();
        let hook_spec = self.hook_spec();

        for adapter in adapters {
            let caps = adapter.capabilities();
            if caps.contains(&Capability::Hook) {
                info!(client = adapter.id(), "Installing RTK PreToolUse hook");
                self.switched_off.install_hook(*adapter, &hook_spec)?;

                let entry_value = serde_json::to_value(&hook_spec)
                    .map_err(|e| KedvioError::Other(e.to_string()))?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "hook".to_string(),
                        entry_name: RTK_TOOL_ID.to_string(),
                        entry_content: entry_value,
                    },
                );
            } else if caps.contains(&Capability::Instructions) {
                info!(
                    client = adapter.id(),
                    "Writing RTK managed instructions block"
                );
                adapter.write_tool_instructions("rtk", self.managed_instructions())?;

                let mut instruction_entry = json!({"instructions": self.managed_instructions()});
                if adapter.id() == "codex" {
                    if let Some(agents) = adapter.instructions_file_path() {
                        let codex = agents.parent().ok_or_else(|| {
                            KedvioError::Other("Missing Codex instructions directory".into())
                        })?;
                        let rtk_md = codex.join("RTK.md");
                        let before = crate::clients::context7_guidance::read(&rtk_md)?;
                        let prior = self.recorded_ownership(adapter.id(), "codex_guidance");
                        if before.is_none() {
                            instruction_entry["codex_guidance"] =
                                Self::write_codex_guidance(&agents, &rtk_md, prior.as_ref())?;
                        } else if let Some(mut owned) = prior {
                            // An edited copy is the user's; an unedited one follows this release.
                            let content = Self::codex_rtk_md_content();
                            if before.as_deref() == owned["content"].as_str()
                                && before.as_deref() != Some(content)
                            {
                                crate::clients::context7_guidance::write_verified(
                                    &rtk_md,
                                    content,
                                    before.as_deref(),
                                    &rtk_md.with_extension("md.kedvio-backup"),
                                )?;
                                owned["content"] = json!(content);
                            }
                            instruction_entry["codex_guidance"] = owned;
                        }
                    }
                } else if adapter.id() == "opencode" {
                    if let Some(agents) = adapter.instructions_file_path() {
                        let config = agents.parent().ok_or_else(|| {
                            KedvioError::Other("Missing OpenCode instructions directory".into())
                        })?;
                        let plugin = config.join("plugins/rtk.ts");
                        let before = crate::clients::context7_guidance::read(&plugin)?;
                        if before.is_none() {
                            if let Some(generated) =
                                Self::generate_opencode_plugin(&version_binary)?
                            {
                                crate::clients::context7_guidance::write_verified(
                                    &plugin,
                                    &generated,
                                    None,
                                    &plugin.with_extension("ts.kedvio-backup"),
                                )?;
                                instruction_entry["opencode_plugin"] = json!({"sha256": download::checksum::sha256_bytes(generated.as_bytes())});
                            }
                        } else if let Some(owned) =
                            self.recorded_ownership(adapter.id(), "opencode_plugin")
                        {
                            instruction_entry["opencode_plugin"] = owned;
                        }
                    }
                }

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "instructions".to_string(),
                        entry_name: RTK_TOOL_ID.to_string(),
                        entry_content: instruction_entry,
                    },
                );
            }
        }

        // Add to shell profile PATH
        info!(
            current_symlink = %self.current_symlink().display(),
            "Adding RTK to shell profiles PATH"
        );
        self.shell_manager
            .ensure_path_block(&self.current_symlink())?;

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: RTK_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: self.sha256.clone(),
            installed_at: current_timestamp(),
            paths: vec![self.tool_dir()],
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        receipt
            .save(&self.paths.receipts)
            .map_err(|e| KedvioError::Other(format!("Failed to save install receipt: {e}")))?;

        info!(
            tool = RTK_TOOL_ID,
            version = %self.version,
            "RTK installation completed successfully"
        );

        Ok(receipt)
    }

    /// Removes only unchanged Codex auxiliary guidance proven owned by this client receipt.
    pub fn remove_owned_codex_guidance(
        adapter: &dyn ClientAdapter,
        change: &ClientChange,
    ) -> Result<(), KedvioError> {
        let Some(owned) = change.entry_content.get("codex_guidance") else {
            return Ok(());
        };
        let Some(agents) = adapter.instructions_file_path() else {
            return Ok(());
        };
        if adapter.id() != "codex" {
            return Ok(());
        }
        let Some(codex) = agents.parent() else {
            return Ok(());
        };
        let rtk_md = codex.join("RTK.md");
        if rtk_md.is_symlink() {
            return Ok(());
        }
        let current = crate::clients::context7_guidance::read(&rtk_md)?;
        if current.is_some()
            && current.as_deref() != owned.get("content").and_then(serde_json::Value::as_str)
        {
            return Ok(());
        }
        if owned
            .get("include_owned")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            let expected = format!("@{}", rtk_md.display());
            if owned.get("include").and_then(serde_json::Value::as_str) == Some(expected.as_str()) {
                let backup = agents.with_extension("md.kedvio-backup");
                let agents = crate::clients::context7_guidance::resolved(&agents);
                let previous = crate::clients::context7_guidance::read(&agents)?;
                if let Some(text) = previous.as_deref()
                    && text.contains(&expected)
                {
                    // An edited line still includes the file, so both stay.
                    if !text.lines().any(|line| line.trim() == expected) {
                        return Ok(());
                    }
                    let mut updated = text.to_string();
                    let mut end = text.len();
                    for line in text.split_inclusive('\n').rev() {
                        let start = end - line.len();
                        if line.trim() == expected {
                            let stop = start + line.trim_end().len();
                            updated = crate::clients::instructions::cut(&updated, start, stop);
                        }
                        end = start;
                    }
                    crate::clients::context7_guidance::write_verified(
                        &agents,
                        &updated,
                        Some(text),
                        &backup,
                    )?;
                }
            }
        }
        if current.is_some() {
            crate::config::atomic_write(
                &rtk_md.with_extension("md.kedvio-backup"),
                current.as_deref().unwrap_or_default().as_bytes(),
            )?;
            fs::remove_file(rtk_md)?;
        }
        Ok(())
    }

    /// Removes an unchanged OpenCode native plugin only when this receipt proves ownership.
    pub fn remove_owned_opencode_plugin(
        adapter: &dyn ClientAdapter,
        change: &ClientChange,
    ) -> Result<(), KedvioError> {
        if adapter.id() != "opencode" {
            return Ok(());
        }
        let Some(expected) = change
            .entry_content
            .get("opencode_plugin")
            .and_then(|value| value.get("sha256"))
            .and_then(serde_json::Value::as_str)
        else {
            return Ok(());
        };
        let Some(agents) = adapter.instructions_file_path() else {
            return Ok(());
        };
        let Some(config) = agents.parent() else {
            return Ok(());
        };
        let plugin = config.join("plugins/rtk.ts");
        if plugin.is_symlink() {
            return Ok(());
        }
        let Some(current) = crate::clients::context7_guidance::read(&plugin)? else {
            return Ok(());
        };
        if download::checksum::sha256_bytes(current.as_bytes()) != expected {
            return Ok(());
        }
        let backup = plugin.with_extension("ts.kedvio-backup");
        crate::clients::context7_guidance::read(&backup)?;
        crate::config::atomic_write(&backup, current.as_bytes())?;
        if crate::clients::context7_guidance::read(&plugin)?.as_deref() != Some(current.as_str()) {
            return Err(KedvioError::ConfigRace {
                client: "RTK OpenCode plugin".into(),
            });
        }
        fs::remove_file(plugin)?;
        Ok(())
    }

    /// Uninstalls RTK: removes hooks and instructions across supported clients,
    /// removes shell profile PATH configuration, deletes the version directory and current symlink,
    /// and deletes the install receipt.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        info!(
            tool = RTK_TOOL_ID,
            version = %self.version,
            "Starting RTK uninstallation"
        );

        let hook_spec = self.hook_spec();

        // Every retained receipt counts: the installed version may predate the pinned one, and
        // clients may have been set up by different versions.
        let receipts = self.recorded_receipts();
        let kept = std::cell::Cell::new(false);
        super::remove_all(adapters.iter().map(|adapter| {
            let changes = receipts
                .iter()
                .filter_map(|receipt| receipt.clients.get(adapter.id()));
            super::remove_all(
                [
                    super::remove_hook(*adapter, &hook_spec),
                    super::remove_instructions(*adapter, RTK_TOOL_ID, self.managed_instructions()),
                ]
                .into_iter()
                .chain(changes.map(|change| {
                    Self::remove_owned_codex_guidance(*adapter, change)?;
                    Self::remove_owned_opencode_plugin(*adapter, change)
                })),
            )?;
            // Still there: edited, linked by the user, or its record is damaged.
            if let Some(file) = Self::client_file(*adapter)
                && file.exists()
                && self.may_own_client_file(adapter.id(), &receipts)
            {
                kept.set(true);
                crate::clients::context7_guidance::kept("RTK file", &file);
                if let Some(instructions) = super::instructions_file(*adapter)
                    && fs::read_to_string(&instructions)
                        .is_ok_and(|text| text.contains(&format!("@{}", file.display())))
                {
                    eprintln!("{} still includes it.", instructions.display());
                }
            } else {
                Receipt::forget_client(&self.paths.receipts, RTK_TOOL_ID, adapter.id())?;
            }
            Ok(())
        }))?;

        // Remove from shell profile PATH
        let _ = self
            .shell_manager
            .remove_path_block(&self.current_symlink());

        // Remove version directory
        let version_dir = self.version_dir();
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // If no other versions exist, clean up hooks dir, current symlink, and tool root
        let versions_dir = self.tool_dir().join("versions");
        let has_other_versions = match fs::read_dir(&versions_dir) {
            Ok(mut entries) => entries.next().is_some(),
            Err(_) => false,
        };

        if !has_other_versions {
            let _ = fs::remove_file(self.current_symlink());
            let _ = fs::remove_dir_all(self.hooks_dir());
            let _ = super::remove_tool_dir(&self.tool_dir());
        }

        // Remove receipt. If something was kept, a retry needs it to name that again.
        if !kept.get() {
            let _ = Receipt::remove(&self.paths.receipts, RTK_TOOL_ID, &self.version);
        }

        info!(
            tool = RTK_TOOL_ID,
            version = %self.version,
            "RTK uninstallation completed successfully"
        );

        Ok(())
    }

    /// Runs smoke test by executing `rtk --version` with a 15-second timeout.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        let symlink = self.current_symlink();
        let binary = self.binary_path();

        if !symlink.exists() {
            return Err(KedvioError::Other(format!(
                "RTK current symlink missing at {}",
                symlink.display()
            )));
        }

        if !binary.is_file() {
            return Err(KedvioError::Other(format!(
                "RTK binary missing at {}",
                binary.display()
            )));
        }

        let start = Instant::now();
        let timeout = Duration::from_secs(DEFAULT_SMOKE_TIMEOUT_SECS);

        let mut command = Command::new(&binary);
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut child = command
            .arg("--version")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| KedvioError::Other(format!("Failed to spawn RTK health check: {e}")))?;

        let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
            stop(&mut child);
            return Err(KedvioError::Other("RTK output unavailable".into()));
        };
        let stdout = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(
                &mut std::io::Read::take(stdout, MAX_SMOKE_BYTES),
                &mut bytes,
            )
            .map(|_| bytes)
        });
        let stderr = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(
                &mut std::io::Read::take(stderr, MAX_SMOKE_BYTES),
                &mut bytes,
            )
            .map(|_| bytes)
        });

        loop {
            match child.try_wait() {
                Ok(Some(status)) if stdout.is_finished() && stderr.is_finished() => {
                    let stdout = stdout
                        .join()
                        .map_err(|_| KedvioError::Other("Could not read RTK output".into()))??;
                    let stderr = stderr
                        .join()
                        .map_err(|_| KedvioError::Other("Could not read RTK errors".into()))??;
                    if !status.success() {
                        let stderr = String::from_utf8_lossy(&stderr);
                        return Err(KedvioError::Other(format!(
                            "RTK health check failed with status {status}: {stderr}"
                        )));
                    }

                    let stdout = String::from_utf8_lossy(&stdout).trim().to_string();
                    info!(version = stdout.as_str(), "RTK health check succeeded");
                    return Ok(stdout);
                }
                Ok(_) => {
                    if start.elapsed() >= timeout {
                        stop(&mut child);
                        return Err(KedvioError::Other(format!(
                            "RTK health check timed out after {}s",
                            DEFAULT_SMOKE_TIMEOUT_SECS
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => {
                    stop(&mut child);
                    return Err(KedvioError::Other(format!(
                        "Failed waiting on RTK process: {e}"
                    )));
                }
            }
        }
    }
}

/// Stops a health check and everything it started, so its output closes too.
fn stop(child: &mut std::process::Child) {
    #[cfg(unix)]
    crate::core::process_group::kill(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

/// Recursively searches for a binary named `target` within `dir`.
fn find_binary_in_dir(dir: &Path, target: &str) -> Option<PathBuf> {
    let direct = dir.join(target);
    if direct.is_file() {
        return Some(direct);
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_binary_in_dir(&path, target) {
                    return Some(found);
                }
            }
        }
    }

    None
}

/// Atomically creates or replaces a symlink pointing `link` to `target`.
#[cfg(unix)]
fn create_atomic_symlink(target: &Path, link: &Path) -> Result<(), KedvioError> {
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)?;
    }

    let tmp_link = link.with_extension("tmp");
    if tmp_link.exists() || fs::symlink_metadata(&tmp_link).is_ok() {
        let _ = fs::remove_file(&tmp_link);
    }

    std::os::unix::fs::symlink(target, &tmp_link)?;
    fs::rename(&tmp_link, link)?;
    platform::clear_quarantine(link).ok();

    Ok(())
}

#[cfg(not(unix))]
fn create_atomic_symlink(_target: &Path, _link: &Path) -> Result<(), KedvioError> {
    Ok(())
}

fn current_timestamp() -> String {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => format!("{}.{:03}Z", d.as_secs(), d.subsec_millis()),
        Err(_) => "1970-01-01T00:00:00Z".to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_install_keeps_the_rtk_program() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join(DEFAULT_BINARY_NAME);
        fs::write(&program, "the program").unwrap();
        let mode = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode));
        mode(0o555).unwrap();
        let result = RtkIntegration::deploy_wrapper(dir.path());
        mode(0o755).unwrap();
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&program).unwrap(), "the program");
    }

    /// Adds or removes the text of one tool in Codex's `AGENTS.md`.
    fn change(codex: &crate::clients::CodexAdapter, tool: usize, add: bool) {
        let agents = codex.instructions_file_path().unwrap();
        let rtk_md = agents.with_file_name("RTK.md");
        match (tool, add) {
            (0, true) => codex.write_tool_instructions("optimizer", "Optimize."),
            (0, false) => codex.remove_tool_instructions("optimizer", "Optimize."),
            (1, true) => codex.sync_mcp_guidance("context7"),
            (1, false) => codex.remove_mcp_entry("context7"),
            (_, true) => {
                codex.write_tool_instructions("rtk", "Use RTK.").unwrap();
                RtkIntegration::write_codex_guidance(&agents, &rtk_md, None).map(|_| ())
            }
            (_, false) => {
                codex.remove_tool_instructions("rtk", "Use RTK.").unwrap();
                let owned = json!({
                    "content": RtkIntegration::codex_rtk_md_content(),
                    "include": format!("@{}", rtk_md.display()),
                    "include_owned": true,
                });
                let change = ClientChange {
                    entry_type: "instructions".into(),
                    entry_name: "rtk".into(),
                    entry_content: json!({"codex_guidance": owned}),
                };
                RtkIntegration::remove_owned_codex_guidance(codex, &change)
            }
        }
        .unwrap();
    }

    fn restores(original: Option<&str>) {
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for (added, removed) in orders
            .iter()
            .flat_map(|a| orders.iter().map(move |r| (a, r)))
        {
            let temp = tempfile::TempDir::new().unwrap();
            let receipts = temp.path().join("receipts");
            let codex = crate::clients::CodexAdapter::new(temp.path().into(), receipts);
            let agents = codex.instructions_file_path().unwrap();
            fs::create_dir_all(agents.parent().unwrap()).unwrap();
            if let Some(original) = original {
                fs::write(&agents, original).unwrap();
            }
            added.iter().for_each(|tool| change(&codex, *tool, true));
            removed.iter().for_each(|tool| change(&codex, *tool, false));
            assert_eq!(
                fs::read_to_string(&agents).unwrap_or_default(),
                original.unwrap_or_default(),
                "{original:?}: added {added:?}, removed {removed:?}"
            );
        }
    }

    #[test]
    fn guidance_added_and_removed_in_any_order_restores_the_file() {
        std::thread::scope(|scope| {
            for original in [None, Some(""), Some("mine"), Some("# T\n\nmine\n## Next\n")] {
                scope.spawn(move || restores(original));
            }
        });
    }
}
