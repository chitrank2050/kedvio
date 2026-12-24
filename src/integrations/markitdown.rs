//! MarkItDown tool integration.
//!
//! Installs `markitdown` into a dedicated isolated Python virtual environment,
//! deploys a PreToolUse hook for Claude Code, manages instructions for Codex in
//! `AGENTS.md`, and configures shell profiles to place `markitdown` on `PATH`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::json;
use tracing::info;

use crate::clients::shell::ShellManager;
use crate::clients::{Capability, ClientAdapter, HookSpec};
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::platform;
use crate::runtime::PythonRuntime;
use crate::state::receipt::{ClientChange, RECEIPT_SCHEMA_VERSION, Receipt};

/// Catalog identifier for MarkItDown.
pub const MARKITDOWN_TOOL_ID: &str = "markitdown";

/// Default pinned version for MarkItDown.
pub const DEFAULT_MARKITDOWN_VERSION: &str = "0.1.10";

/// Default pip requirement for MarkItDown. Without the extras it cannot read Office or PDF files.
pub const DEFAULT_MARKITDOWN_PACKAGE: &str = "markitdown[docx,pdf,pptx,xlsx]";

/// Default smoke test timeout in seconds (Gatekeeper cold start allowance).
pub const DEFAULT_SMOKE_TIMEOUT_SECS: u64 = 60;

/// Managed instructions injected into agent instruction files (e.g. `AGENTS.md`).
pub const MARKITDOWN_MANAGED_INSTRUCTIONS: &str = "## Document Conversion (Kedvio-managed)\nFor PDF, DOCX, PPTX, XLSX files: run `markitdown <path>` to convert to\nMarkdown before reading. The `markitdown` command is on PATH.\n";

/// Manages installation, updates, hooks, instructions, and removal of MarkItDown.
#[derive(Debug, Clone)]
pub struct MarkItDownIntegration {
    paths: KedvioPaths,
    python_runtime: PythonRuntime,
    shell_manager: ShellManager,
    version: String,
    package: String,
    switched_off: super::SwitchedOff,
}

impl MarkItDownIntegration {
    /// Creates a MarkItDown integration manager with default pinned package and version.
    pub fn new(
        paths: KedvioPaths,
        python_runtime: PythonRuntime,
        shell_manager: ShellManager,
    ) -> Self {
        Self {
            paths,
            python_runtime,
            shell_manager,
            version: DEFAULT_MARKITDOWN_VERSION.to_string(),
            package: DEFAULT_MARKITDOWN_PACKAGE.to_string(),
            switched_off: super::SwitchedOff::default(),
        }
    }

    /// Creates a MarkItDown integration manager with a specific version.
    pub fn with_version(
        paths: KedvioPaths,
        python_runtime: PythonRuntime,
        shell_manager: ShellManager,
        version: impl Into<String>,
    ) -> Self {
        Self {
            paths,
            python_runtime,
            shell_manager,
            version: version.into(),
            package: DEFAULT_MARKITDOWN_PACKAGE.to_string(),
            switched_off: super::SwitchedOff::default(),
        }
    }

    /// Returns the root directory for MarkItDown (`tools/markitdown`).
    pub fn tool_dir(&self) -> PathBuf {
        self.paths.tools.join(MARKITDOWN_TOOL_ID)
    }

    /// Returns the directory for this specific version (`tools/markitdown/versions/<version>`).
    pub fn version_dir(&self) -> PathBuf {
        self.tool_dir().join("versions").join(&self.version)
    }

    /// Returns the virtual environment directory for this specific version.
    pub fn venv_dir(&self) -> PathBuf {
        self.version_dir().join("venv")
    }

    /// Returns the path to the `current` symlink (`tools/markitdown/current`).
    pub fn current_symlink(&self) -> PathBuf {
        self.tool_dir().join("current")
    }

    /// Returns the virtual environment directory resolved via the `current` symlink.
    pub fn current_venv_dir(&self) -> PathBuf {
        self.current_symlink().join("venv")
    }

    /// Returns the path to the installed `markitdown` binary via `current`.
    pub fn markitdown_bin(&self) -> PathBuf {
        self.current_venv_dir().join("bin").join("markitdown")
    }

    /// Returns the directory containing tool binaries for PATH exports.
    pub fn venv_bin_dir(&self) -> PathBuf {
        self.current_venv_dir().join("bin")
    }

    /// Chooses what happens for clients where the user removed this tool's hook.
    pub fn with_switched_off(mut self, switched_off: super::SwitchedOff) -> Self {
        self.switched_off = switched_off;
        self
    }

    /// Returns the hooks directory (`tools/markitdown/hooks`).
    pub fn hooks_dir(&self) -> PathBuf {
        self.tool_dir().join("hooks")
    }

    /// Returns the path to the generated PreToolUse hook script.
    pub fn hook_script_path(&self) -> PathBuf {
        self.hooks_dir().join("markitdown-pretooluse.sh")
    }

    /// Returns the hook specification for Claude Code.
    pub fn hook_spec(&self) -> HookSpec {
        HookSpec {
            id: MARKITDOWN_TOOL_ID.to_string(),
            name: "MarkItDown".to_string(),
            version: self.version.clone(),
            client: "claude".to_string(),
            matcher: "Read".to_string(),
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

    /// Returns the managed instruction block content for Codex and other instruction-capable agents.
    pub fn managed_instructions(&self) -> &'static str {
        MARKITDOWN_MANAGED_INSTRUCTIONS
    }

    /// Generates the content of the PreToolUse hook script.
    pub fn generate_hook_script(&self) -> String {
        let bin_path = self.markitdown_bin();
        let cache_dir = self.paths.cache.join("markitdown");
        let metrics_enabled_file = self.paths.metrics.with_extension("enabled");

        format!(
            r#"#!/bin/bash
# BEGIN KEDVIO MANAGED: markitdown
# Intercepts document reads for Claude Code, converting to markdown via MarkItDown.
# Fast path: non-document files exit without running conversion or accounting.

command -v jq >/dev/null 2>&1 || exit 0
# Converted documents are private to this user.
umask 077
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

    if ! run_recorder --source markitdown --tool markitdown --client "${{KEDVIO_CLIENT:-claude}}" --category document --input-bytes "$1" --output-bytes "$2" "${{FAILED_OPEN_FLAG[@]}}"; then
      if [ "$METRICS_STATUS" -eq 124 ]; then
        OUTCOME_CATEGORY=recorder_timeout
      else
        OUTCOME_CATEGORY=recorder_failure
      fi
      # Make one bounded, aggregate-only attempt to save why recording failed.
      run_recorder --source markitdown --tool metrics-recorder --client "${{KEDVIO_CLIENT:-claude}}" --category "$OUTCOME_CATEGORY" --input-bytes 0 --output-bytes 0 --failed-open || true
    fi
  ) </dev/null >/dev/null 2>&1 &
}}

INPUT=$(</dev/stdin)
FILE=$(jq -er 'select(.tool_name == "Read") | .tool_input.file_path | select(type == "string")' <<< "$INPUT" 2>/dev/null) || exit 0
if [ -z "$FILE" ]; then
  exit 0
fi

EXT="${{FILE##*.}}"
case "$EXT" in
  pdf|docx|pptx|xlsx|PDF|DOCX|PPTX|XLSX)
    ;;
  *)
    exit 0
    ;;
esac

# Locate markitdown executable
MARKITDOWN=${{KEDVIO_MARKITDOWN_BIN:-{bin_path}}}
if [ ! -x "$MARKITDOWN" ]; then
  echo "kedvio: warning: markitdown binary not found or not executable at $MARKITDOWN" >&2
  exit 0
fi

# Determine cache directory
CACHE_DIR=${{KEDVIO_CACHE_DIR:-{cache_dir}}}
mkdir -p "$CACHE_DIR" 2>/dev/null

# MarkItDown version for cache key
MARKITDOWN_VER="${{KEDVIO_MARKITDOWN_VERSION:-{version}}}"

# Fail-open if file cannot be read or is a directory
if [ -d "$FILE" ] || [ ! -r "$FILE" ]; then
  exit 0
fi

# Resolve absolute path
ABS_PATH=$(cd "$(dirname "$FILE")" 2>/dev/null && pwd)/$(basename "$FILE")

# Extract size and modification time using the host platform's stat syntax.
case "$(uname -s 2>/dev/null)" in
  Darwin)
    STAT_INFO=$(stat -f "%z_%m" "$FILE" 2>/dev/null || echo "0_0")
    ;;
  *)
    STAT_INFO=$(stat -c "%s_%Y" "$FILE" 2>/dev/null || echo "0_0")
    ;;
esac

RAW_KEY="${{ABS_PATH}}:${{STAT_INFO}}:${{MARKITDOWN_VER}}"
if command -v shasum >/dev/null 2>&1; then
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | shasum -a 256 | awk '{{print $1}}')
elif command -v md5 >/dev/null 2>&1; then
  CACHE_KEY=$(md5 -q -s "$RAW_KEY")
elif command -v sha256sum >/dev/null 2>&1; then
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | sha256sum | awk '{{print $1}}')
else
  CACHE_KEY=$(printf "%s" "$RAW_KEY" | tr '/: ' '____')
fi

CACHE_FILE="$CACHE_DIR/${{CACHE_KEY}}.md"

# Cache hit
if [ -f "$CACHE_FILE" ]; then
  INPUT_BYTES=$(wc -c < "$FILE" 2>/dev/null || echo 0)
  OUTPUT_BYTES=$(wc -c < "$CACHE_FILE" 2>/dev/null || echo 0)
  record_metrics "$INPUT_BYTES" "$OUTPUT_BYTES" false
  printf '%s' "$INPUT" | jq -c --arg file "$CACHE_FILE" '{{hookSpecificOutput: {{hookEventName: "PreToolUse", updatedInput: (.tool_input + {{file_path: $file}})}}}}'
  exit 0
fi

# Convert via markitdown with fail-open fallback
TEMP_OUTPUT="$CACHE_DIR/tmp_${{CACHE_KEY}}_$$.md"
if "$MARKITDOWN" "$FILE" > "$TEMP_OUTPUT" 2>/dev/null; then
  mv -f "$TEMP_OUTPUT" "$CACHE_FILE"
  INPUT_BYTES=$(wc -c < "$FILE" 2>/dev/null || echo 0)
  OUTPUT_BYTES=$(wc -c < "$CACHE_FILE" 2>/dev/null || echo 0)
  record_metrics "$INPUT_BYTES" "$OUTPUT_BYTES" false
  printf '%s' "$INPUT" | jq -c --arg file "$CACHE_FILE" '{{hookSpecificOutput: {{hookEventName: "PreToolUse", updatedInput: (.tool_input + {{file_path: $file}})}}}}'
else
  rm -f "$TEMP_OUTPUT"
  INPUT_BYTES=$(wc -c < "$FILE" 2>/dev/null || echo 0)
  record_metrics "$INPUT_BYTES" 0 true
  echo "kedvio: warning: markitdown conversion failed for $FILE; passing original file through" >&2
fi
# END KEDVIO MANAGED: markitdown
"#,
            bin_path = format_args!(
                "'{}'",
                bin_path.display().to_string().replace('\'', "'\\''")
            ),
            cache_dir = format_args!(
                "'{}'",
                cache_dir.display().to_string().replace('\'', "'\\''")
            ),
            metrics_enabled_file = format_args!(
                "'{}'",
                metrics_enabled_file
                    .display()
                    .to_string()
                    .replace('\'', "'\\''")
            ),
            version = self.version
        )
    }

    /// Installs MarkItDown into an isolated virtual environment, configures the PreToolUse
    /// hook on Claude Code, registers managed instructions on Codex, adds MarkItDown to the
    /// shell PATH via managed block, and saves an install receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if runtime installation, virtualenv setup, pip install,
    /// symlink creation, or client configuration fails.
    pub async fn install(&self, adapters: &[&dyn ClientAdapter]) -> Result<Receipt, KedvioError> {
        info!(
            version = %self.version,
            "Ensuring managed Python runtime is installed"
        );
        self.python_runtime.ensure_installed().await?;

        let venv_dir = self.venv_dir();
        info!(
            venv = %venv_dir.display(),
            "Creating isolated virtual environment for MarkItDown"
        );
        self.python_runtime.create_venv_at(&venv_dir)?;

        info!(
            package = %self.package,
            version = %self.version,
            venv = %venv_dir.display(),
            "Installing MarkItDown via pip into virtual environment"
        );
        self.python_runtime
            .pip_install_in_venv(&venv_dir, &self.package, &self.version)?;

        // Atomically create or swap current symlink
        create_atomic_symlink(&self.version_dir(), &self.current_symlink())?;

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
                info!(
                    client = adapter.id(),
                    "Installing MarkItDown PreToolUse hook"
                );
                self.switched_off.install_hook(*adapter, &hook_spec)?;

                let entry_value = serde_json::to_value(&hook_spec)
                    .map_err(|e| KedvioError::Other(e.to_string()))?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "hook".to_string(),
                        entry_name: MARKITDOWN_TOOL_ID.to_string(),
                        entry_content: entry_value,
                    },
                );
            } else if caps.contains(&Capability::Instructions) {
                info!(
                    client = adapter.id(),
                    "Writing MarkItDown managed instructions block"
                );
                adapter.write_tool_instructions("markitdown", self.managed_instructions())?;

                client_changes.insert(
                    adapter.id().to_string(),
                    ClientChange {
                        entry_type: "instructions".to_string(),
                        entry_name: MARKITDOWN_TOOL_ID.to_string(),
                        entry_content: json!({
                            "instructions": self.managed_instructions(),
                        }),
                    },
                );
            }
        }

        // Add to shell profile PATH
        info!(
            bin_dir = %self.venv_bin_dir().display(),
            "Adding MarkItDown to shell profiles PATH"
        );
        self.shell_manager.ensure_path_block(&self.venv_bin_dir())?;

        let receipt = Receipt {
            schema_version: RECEIPT_SCHEMA_VERSION,
            tool: MARKITDOWN_TOOL_ID.to_string(),
            version: self.version.clone(),
            checksum: format!("pip:{}=={}", self.package, self.version),
            installed_at: current_timestamp(),
            paths: vec![self.tool_dir()],
            clients: client_changes,
            extra: BTreeMap::new(),
        };

        receipt
            .save(&self.paths.receipts)
            .map_err(|e| KedvioError::Other(format!("Failed to save install receipt: {e}")))?;

        info!(
            tool = MARKITDOWN_TOOL_ID,
            version = %self.version,
            "MarkItDown installation completed successfully"
        );

        Ok(receipt)
    }

    /// Uninstalls MarkItDown: removes hooks and instructions across supported clients,
    /// removes PATH entries from shell profiles, removes install receipts, and deletes
    /// the tool version directory.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if client config updates or file deletions fail.
    pub fn uninstall(&self, adapters: &[&dyn ClientAdapter]) -> Result<(), KedvioError> {
        let receipt = Receipt::load(&self.paths.receipts, MARKITDOWN_TOOL_ID, &self.version).ok();

        let hook_spec = self.hook_spec();

        for adapter in adapters {
            if let Some(r) = &receipt {
                if let Some(change) = r.clients.get(adapter.id()) {
                    match change.entry_type.as_str() {
                        "hook" => {
                            info!(client = adapter.id(), "Removing MarkItDown hook");
                            super::remove_hook(*adapter, &hook_spec)?;
                        }
                        "instructions" => {
                            info!(client = adapter.id(), "Removing MarkItDown instructions");
                            let _ = adapter.remove_tool_instructions(
                                "markitdown",
                                self.managed_instructions(),
                            );
                        }
                        _ => {}
                    }
                    continue;
                }
            }

            // Fallback if receipt not present
            let caps = adapter.capabilities();
            if caps.contains(&Capability::Hook) {
                super::remove_hook(*adapter, &hook_spec)?;
            }
            if caps.contains(&Capability::Instructions) {
                let _ = adapter.remove_tool_instructions("markitdown", self.managed_instructions());
            }
        }

        // Remove from shell profile PATH
        let _ = self.shell_manager.remove_path_block(&self.venv_bin_dir());

        // Remove install receipt
        let _ = Receipt::remove(&self.paths.receipts, MARKITDOWN_TOOL_ID, &self.version);

        // Remove version directory
        let version_dir = self.version_dir();
        if version_dir.exists() {
            fs::remove_dir_all(&version_dir)?;
        }

        // Remove symlink and hooks directory if no other versions remain
        let versions_dir = self.tool_dir().join("versions");
        let has_other_versions = match fs::read_dir(&versions_dir) {
            Ok(mut entries) => entries.next().is_some(),
            Err(_) => false,
        };

        if !has_other_versions {
            let _ = fs::remove_file(self.current_symlink());
            let _ = fs::remove_dir_all(self.hooks_dir());
            let _ = fs::remove_dir_all(self.tool_dir());
        }

        info!(
            tool = MARKITDOWN_TOOL_ID,
            version = %self.version,
            "MarkItDown uninstalled successfully"
        );

        Ok(())
    }

    /// Performs a health check / smoke test on the MarkItDown installation.
    ///
    /// Executes `markitdown --version` using the installed binary with a 60-second timeout.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if the binary is missing, times out, or returns a non-zero exit code.
    pub fn health_check(&self) -> Result<String, KedvioError> {
        let symlink = self.current_symlink();
        if !symlink.exists() && fs::symlink_metadata(&symlink).is_err() {
            return Err(KedvioError::Other(format!(
                "MarkItDown current symlink missing at {}",
                symlink.display()
            )));
        }

        let bin = self.markitdown_bin();
        if !bin.is_file() {
            return Err(KedvioError::Other(format!(
                "MarkItDown binary not found at {}",
                bin.display()
            )));
        }

        let start = Instant::now();
        let timeout = Duration::from_secs(DEFAULT_SMOKE_TIMEOUT_SECS);

        let mut child = Command::new(&bin)
            .arg("--version")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;

        loop {
            match child.try_wait()? {
                Some(status) => {
                    if status.success() {
                        return Ok(format!("MarkItDown responsive at {}", bin.display()));
                    }
                    return Err(KedvioError::Other(format!(
                        "MarkItDown health check failed with exit code: {:?}",
                        status.code()
                    )));
                }
                None => {
                    if start.elapsed() > timeout {
                        let _ = child.kill();
                        let _ = child.wait();
                        return Err(KedvioError::Other(format!(
                            "MarkItDown health check timed out after {DEFAULT_SMOKE_TIMEOUT_SECS} seconds"
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        }
    }

    /// Updates MarkItDown to a new version: installs new package into parallel venv,
    /// runs health check, atomically swaps the `current` symlink, updates clients and receipt.
    ///
    /// # Errors
    ///
    /// Returns [`KedvioError`] if installation or verification fails.
    pub async fn update(
        &self,
        new_version: &str,
        adapters: &[&dyn ClientAdapter],
    ) -> Result<Receipt, KedvioError> {
        let new_integration = Self::with_version(
            self.paths.clone(),
            self.python_runtime.clone(),
            self.shell_manager.clone(),
            new_version,
        );

        let new_venv = new_integration.venv_dir();
        self.python_runtime.create_venv_at(&new_venv)?;
        self.python_runtime
            .pip_install_in_venv(&new_venv, &self.package, new_version)?;

        // Atomically swap current symlink
        create_atomic_symlink(&new_integration.version_dir(), &self.current_symlink())?;

        // Verify functionality
        new_integration.health_check()?;

        // Deploy updated hook script pointing to new version
        let hook_script = self.hook_script_path();
        fs::write(&hook_script, new_integration.generate_hook_script())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&hook_script, fs::Permissions::from_mode(0o755))?;
        }

        // Install new configuration and receipt
        let new_receipt = new_integration.install(adapters).await?;

        if self.version != new_version {
            let _ = Receipt::remove(&self.paths.receipts, MARKITDOWN_TOOL_ID, &self.version);
        }

        info!(
            from = %self.version,
            to = %new_version,
            "MarkItDown updated successfully"
        );

        Ok(new_receipt)
    }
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
