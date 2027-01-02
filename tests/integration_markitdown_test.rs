//! Tests for MarkItDown tool integration.
//!
//! Validates virtual environment setup, atomic symlinks, PreToolUse hook
//! installation on Claude Code, managed instructions on Codex, shell profile PATH
//! updates, fast path execution, disk caching, fail-open behavior, health checks,
//! updates, and clean uninstallation.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::time::Instant;

use kedvio::clients::shell::ShellManager;
use kedvio::clients::{ClaudeCodeAdapter, ClientAdapter, CodexAdapter};
use kedvio::core::paths::KedvioPaths;
use kedvio::integrations::MarkItDownIntegration;
use kedvio::runtime::PythonRuntime;
use kedvio::state::receipt::Receipt;
use tempfile::TempDir;

/// Sets up a mock Python runtime, mock python/pip binaries, mock shell profiles,
/// and returns the configured environment.
fn setup_env(temp: &TempDir) -> (KedvioPaths, PythonRuntime, ShellManager) {
    let root = temp.path().join("kedvio_root");
    let paths = KedvioPaths::from_root(root);
    paths.ensure_dirs().unwrap();

    let runtime = PythonRuntime::new(paths.clone());

    // Create mock python and pip in runtime bin
    let bin_dir = runtime.runtime_dir().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();

    let python_path = runtime.python_path();
    let pip_path = runtime.pip_path();

    // Mock python script: handles -V, -m venv, and -m pip install
    let python_script = r##"#!/bin/sh
if [ "$1" = "-V" ] || [ "$1" = "--version" ]; then
    echo "Python 3.12.8"
    exit 0
fi
[ "$1" = "-I" ] && shift
if [ "$1" = "-m" ] && [ "$2" = "venv" ]; then
    DEST="$3"
    mkdir -p "$DEST/bin"
    # Create mock python in the venv
    cp "$0" "$DEST/bin/python3"
    chmod +x "$DEST/bin/python3"
    # Create mock pip in the venv
    cat << 'EOF' > "$DEST/bin/pip"
#!/bin/sh
echo "pip mock ok"
exit 0
EOF
    chmod +x "$DEST/bin/pip"
    exit 0
fi
if [ "$1" = "-m" ] && [ "$2" = "pip" ]; then
    # Mock pip install in venv: create mock markitdown binary
    VENV_DIR=$(dirname $(dirname "$0"))
    if [ "$3" = "install" ]; then
        BIN="$VENV_DIR/bin/markitdown"
        cat << 'EOF' > "$BIN"
#!/bin/sh
if [ "$1" = "--version" ]; then
    echo "markitdown 0.1.10"
    exit 0
fi
echo "# Converted Document"
echo "Content from $1"
exit 0
EOF
        chmod +x "$BIN"
        exit 0
    fi
fi
exit 0
"##;

    fs::write(&python_path, python_script).unwrap();
    fs::write(&pip_path, python_script).unwrap();
    fs::set_permissions(&python_path, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&pip_path, fs::Permissions::from_mode(0o755)).unwrap();

    // Mock shell profile
    let shell_profile = temp.path().join(".zshrc");
    fs::write(&shell_profile, "# user zshrc\n").unwrap();
    let shell_manager = ShellManager::with_targets(vec![shell_profile]);

    (paths, runtime, shell_manager)
}

fn setup_client_adapters(temp: &TempDir, paths: &KedvioPaths) -> (ClaudeCodeAdapter, CodexAdapter) {
    let claude_home = temp.path().join("claude_home");
    let codex_home = temp.path().join("codex_home");

    fs::create_dir_all(&claude_home).unwrap();
    fs::create_dir_all(&codex_home).unwrap();

    let claude = ClaudeCodeAdapter::new(claude_home, paths.receipts.clone());
    let codex = CodexAdapter::new(codex_home, paths.receipts.clone());

    (claude, codex)
}

#[test]
fn markitdown_paths_derivation() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell);

    assert_eq!(integration.tool_dir(), paths.tools.join("markitdown"));
    assert_eq!(
        integration.version_dir(),
        paths.tools.join("markitdown/versions/0.1.10")
    );
    assert_eq!(
        integration.venv_dir(),
        paths.tools.join("markitdown/versions/0.1.10/venv")
    );
    assert_eq!(
        integration.current_symlink(),
        paths.tools.join("markitdown/current")
    );
    assert_eq!(
        integration.markitdown_bin(),
        paths.tools.join("markitdown/current/venv/bin/markitdown")
    );
    assert_eq!(
        integration.venv_bin_dir(),
        paths.tools.join("markitdown/current/venv/bin")
    );
    assert_eq!(
        integration.hook_script_path(),
        paths
            .tools
            .join("markitdown/hooks/markitdown-pretooluse.sh")
    );
}

#[tokio::test]
async fn markitdown_install_and_receipt() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell.clone());

    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    let receipt = integration.install(&adapters).await.unwrap();

    // Verify venv and symlink
    assert!(integration.version_dir().exists());
    assert!(integration.venv_dir().join("bin/markitdown").is_file());
    assert!(integration.current_symlink().exists());
    assert!(integration.markitdown_bin().is_file());

    // Verify hook script deployed
    assert!(integration.hook_script_path().is_file());

    // Verify Claude Code hook installation
    let claude_settings = temp.path().join("claude_home/.claude/settings.json");
    assert!(claude_settings.is_file());
    let settings_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&claude_settings).unwrap()).unwrap();
    let hooks = &settings_json["hooks"]["PreToolUse"];
    assert!(hooks.is_array());
    let last_hook = hooks.as_array().unwrap().last().unwrap();
    assert_eq!(last_hook["matcher"], "Read");
    assert!(
        last_hook["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .contains("markitdown")
    );

    // Verify Codex managed instructions block
    let codex_agents = temp.path().join("codex_home/.codex/AGENTS.md");
    assert!(codex_agents.is_file());
    let agents_content = fs::read_to_string(&codex_agents).unwrap();
    assert!(agents_content.contains("BEGIN KEDVIO MANAGED"));
    assert!(agents_content.contains("Document Conversion (Kedvio-managed)"));
    assert!(agents_content.contains("END KEDVIO MANAGED"));

    // Verify shell profile contains PATH block
    let profile = shell.targets().first().unwrap();
    let profile_content = fs::read_to_string(profile).unwrap();
    assert!(profile_content.contains("BEGIN KEDVIO MANAGED"));
    assert!(profile_content.contains(&integration.venv_bin_dir().to_string_lossy().to_string()));

    // Verify Receipt
    assert_eq!(receipt.tool, "markitdown");
    assert_eq!(receipt.version, "0.1.10");
    assert_eq!(receipt.clients.len(), 2);
    assert_eq!(receipt.clients["claude"].entry_type, "hook");
    assert_eq!(receipt.clients["codex"].entry_type, "instructions");

    // Verify receipt saved to disk
    let loaded = Receipt::load(&paths.receipts, "markitdown", "0.1.10").unwrap();
    assert_eq!(loaded.tool, "markitdown");
    assert_eq!(loaded.clients["claude"].entry_type, "hook");
    assert_eq!(loaded.clients["codex"].entry_type, "instructions");
}

fn execute_hook_with_json(
    script: &std::path::Path,
    file_path: &std::path::Path,
) -> std::process::Output {
    execute_hook_with_metrics_bin(script, file_path, None)
}

fn execute_hook_with_metrics_bin(
    script: &std::path::Path,
    file_path: &std::path::Path,
    metrics_bin: Option<&std::path::Path>,
) -> std::process::Output {
    use std::io::Write;
    let mut command = Command::new(script);
    command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(metrics_bin) = metrics_bin {
        command.env("KEDVIO_METRICS_BIN", metrics_bin);
    }
    let mut child = command.spawn().unwrap();
    let payload = serde_json::json!({
        "tool_name": "Read",
        "tool_input": {
            "file_path": file_path.to_str().unwrap()
        }
    });
    let payload_bytes = serde_json::to_vec(&payload).unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(&payload_bytes)
        .unwrap();
    child.wait_with_output().unwrap()
}

#[tokio::test]
async fn markitdown_hook_fast_path_and_cache() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    let hook_script = integration.hook_script_path();
    assert!(hook_script.is_file());

    // Test 1: Fast path on non-document file (.rs or .txt)
    let non_doc = temp.path().join("source.rs");
    let non_doc_content = "fn main() { println!(\"fast path\"); }\n";
    fs::write(&non_doc, non_doc_content).unwrap();

    // Warm up process spawn
    let _ = execute_hook_with_json(&hook_script, &non_doc);

    let start = Instant::now();
    let output = execute_hook_with_json(&hook_script, &non_doc);
    let elapsed = start.elapsed();

    assert!(output.status.success());
    assert!(
        output.stdout.is_empty(),
        "Fast path on non-document file exits 0 without rewrite"
    );
    // Non-document files exit immediately via shell pattern match (<500ms even under parallel test contention)
    assert!(
        elapsed.as_millis() < 500,
        "Fast path took {}ms (expected <500ms)",
        elapsed.as_millis()
    );

    // Test 2: Document conversion on PDF / PPTX
    let doc_file = temp.path().join("presentation.pptx");
    fs::write(&doc_file, "binary dummy pptx data").unwrap();

    let output = execute_hook_with_json(&hook_script, &doc_file);

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("hookSpecificOutput"));
    let resp: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    let converted_path = resp["hookSpecificOutput"]["updatedInput"]["file_path"]
        .as_str()
        .unwrap();
    let converted_content = fs::read_to_string(converted_path).unwrap();
    assert!(converted_content.contains("# Converted Document"));
    assert!(converted_content.contains("Content from"));

    // Verify cache file was created under cache/markitdown/
    let cache_dir = paths.cache.join("markitdown");
    assert!(cache_dir.is_dir());
    let cache_files: Vec<_> = fs::read_dir(&cache_dir).unwrap().collect();
    assert_eq!(cache_files.len(), 1, "Cache file must exist");

    // Test 3: Cache hit - overwrite mock binary to verify cache is used
    let markitdown_bin = integration.markitdown_bin();
    fs::write(
        &markitdown_bin,
        "#!/bin/sh\necho 'ERROR SHOULD NOT RUN'\nexit 1\n",
    )
    .unwrap();

    let cached_output = execute_hook_with_json(&hook_script, &doc_file);

    assert!(cached_output.status.success());
    let cached_stdout = String::from_utf8_lossy(&cached_output.stdout);
    assert!(cached_stdout.contains("hookSpecificOutput"));
}

#[tokio::test]
async fn markitdown_accounting_is_opt_in_and_cannot_delay_hook_output() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);
    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    let document = temp.path().join("accounting.pdf");
    fs::write(&document, "%PDF test input").unwrap();
    let recorder = temp.path().join("metrics-recorder");
    let log = temp.path().join("metrics-args");
    fs::write(
        &recorder,
        format!("#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&recorder, fs::Permissions::from_mode(0o755)).unwrap();

    let disabled =
        execute_hook_with_metrics_bin(&integration.hook_script_path(), &document, Some(&recorder));
    assert!(disabled.status.success());
    assert!(
        !log.exists(),
        "default-off metrics must not invoke the recorder"
    );

    fs::write(paths.metrics.with_extension("enabled"), b"enabled").unwrap();
    let enabled =
        execute_hook_with_metrics_bin(&integration.hook_script_path(), &document, Some(&recorder));
    assert!(enabled.status.success());
    let stdout = String::from_utf8_lossy(&enabled.stdout);
    assert!(stdout.contains("hookSpecificOutput"));
    for _ in 0..100 {
        if log.exists() && fs::read_to_string(&log).is_ok_and(|contents| !contents.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let arguments = fs::read_to_string(&log).unwrap();
    assert!(arguments.contains("metrics-record --source markitdown --tool markitdown"));
    assert!(arguments.contains("--client claude --category document"));
    assert!(
        !arguments.contains(&document.display().to_string()),
        "aggregate recorder arguments must not include the source path"
    );

    let markitdown_bin = integration.markitdown_bin();
    fs::write(&markitdown_bin, "#!/bin/sh\nexit 1\n").unwrap();
    fs::write(&log, "").unwrap();
    let failed_document = temp.path().join("failed-conversion.pdf");
    fs::write(&failed_document, "%PDF failed conversion").unwrap();
    let failed = execute_hook_with_metrics_bin(
        &integration.hook_script_path(),
        &failed_document,
        Some(&recorder),
    );
    assert!(failed.status.success());
    assert!(
        failed.stdout.is_empty(),
        "failed conversion must preserve client input"
    );
    for _ in 0..100 {
        if log.exists() && fs::read_to_string(&log).is_ok_and(|contents| !contents.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        fs::read_to_string(&log).unwrap().contains("--failed-open"),
        "opted-in accounting should record conversion fail-open"
    );

    fs::write(
        &recorder,
        format!(
            "#!/bin/sh\ncase \"$*\" in *--category\\ recorder_failure*) printf '%s\\n' \"$*\" >> '{}'; exit 0 ;; *) exit 7 ;; esac\n",
            log.display()
        ),
    )
    .unwrap();
    fs::write(&log, "").unwrap();
    let failed_recording =
        execute_hook_with_metrics_bin(&integration.hook_script_path(), &document, Some(&recorder));
    assert!(failed_recording.status.success());
    assert!(
        String::from_utf8_lossy(&failed_recording.stdout).contains("hookSpecificOutput"),
        "recorder failure must preserve the successful conversion path"
    );
    for _ in 0..200 {
        if fs::read_to_string(&log).is_ok_and(|contents| !contents.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        fs::read_to_string(&log)
            .unwrap()
            .contains("--category recorder_failure"),
        "a failed recorder should trigger an aggregate failure outcome"
    );

    let pid_file = temp.path().join("recorder-pid");
    fs::write(
        &recorder,
        format!(
            "#!/bin/sh\ncase \"$*\" in *--category\\ recorder_timeout*) printf '%s\\n' \"$*\" >> '{}'; exit 0 ;; esac\nprintf '%s' \"$$\" > '{}'; exec sleep 5\n",
            log.display(),
            pid_file.display(),
        ),
    )
    .unwrap();
    fs::write(&log, "").unwrap();
    let start = Instant::now();
    let bounded =
        execute_hook_with_metrics_bin(&integration.hook_script_path(), &document, Some(&recorder));
    assert!(bounded.status.success());
    assert!(
        String::from_utf8_lossy(&bounded.stdout).contains("hookSpecificOutput"),
        "recorder timeout must preserve the successful conversion path"
    );
    assert!(
        start.elapsed().as_millis() < 750,
        "metrics delayed the hook response"
    );

    for _ in 0..150 {
        if pid_file.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let pid: String = fs::read_to_string(pid_file).unwrap();
    let mut still_running = true;
    for _ in 0..200 {
        still_running = Command::new("/bin/kill")
            .args(["-0", pid.trim()])
            .status()
            .unwrap()
            .success();
        if !still_running
            && fs::read_to_string(&log)
                .is_ok_and(|contents| contents.contains("--category recorder_timeout"))
        {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        !still_running,
        "hung metrics recorder should be killed by watchdog"
    );
    assert!(
        fs::read_to_string(&log)
            .unwrap()
            .contains("--category recorder_timeout"),
        "a timed-out recorder should trigger an aggregate timeout outcome"
    );
}

#[tokio::test]
async fn markitdown_hook_fail_open() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    let hook_script = integration.hook_script_path();

    // Break the markitdown binary so conversion fails
    let markitdown_bin = integration.markitdown_bin();
    fs::write(
        &markitdown_bin,
        "#!/bin/sh\necho 'conversion failure' >&2\nexit 1\n",
    )
    .unwrap();

    // Create a new document with distinct content (no cache hit)
    let doc_file = temp.path().join("corrupt.pdf");
    let original_content = "%PDF-1.4 raw binary fallback content\n";
    fs::write(&doc_file, original_content).unwrap();

    let output = execute_hook_with_json(&hook_script, &doc_file);

    assert!(output.status.success());
    // Fail-open: stdout must be empty so Claude Code does not rewrite tool input
    assert!(output.stdout.is_empty());
    // Warning must be present on stderr
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("warning: markitdown conversion failed"));
}

#[tokio::test]
async fn markitdown_health_check() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell);
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    let health = integration.health_check();
    assert!(health.is_ok());
    assert!(health.unwrap().contains("MarkItDown responsive"));
}

#[tokio::test]
async fn markitdown_update_atomic_symlink() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime.clone(), shell.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        integration.version_dir()
    );

    // Update to 0.2.0
    let receipt_v2 =
        MarkItDownIntegration::with_version(paths.clone(), runtime.clone(), shell.clone(), "0.2.0")
            .install(&adapters)
            .await
            .unwrap();
    assert_eq!(receipt_v2.version, "0.2.0");

    let v2_dir = paths.tools.join("markitdown/versions/0.2.0");
    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        v2_dir
    );

    assert!(Receipt::load(&paths.receipts, "markitdown", "0.2.0").is_ok());

    // An update that does not run leaves the working version in use.
    let python = fs::read_to_string(runtime.python_path()).unwrap();
    fs::write(
        runtime.python_path(),
        python.replace("echo \"markitdown 0.1.10\"\n    exit 0", "exit 1"),
    )
    .unwrap();
    let broken = MarkItDownIntegration::with_version(paths, runtime, shell, "0.3.0");
    assert!(broken.install(&adapters).await.is_err());
    assert_eq!(
        fs::read_link(integration.current_symlink()).unwrap(),
        v2_dir
    );
    assert!(!broken.version_dir().exists());
}

#[tokio::test]
async fn markitdown_uninstall_cleans_up() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);

    let integration = MarkItDownIntegration::new(paths.clone(), runtime, shell.clone());
    let adapters: Vec<&dyn ClientAdapter> = vec![&claude, &codex];
    integration.install(&adapters).await.unwrap();

    // Perform uninstall
    integration.uninstall(&adapters).unwrap();

    // Verify version dir removed
    assert!(!integration.version_dir().exists());
    assert!(!integration.current_symlink().exists());

    // Verify Claude Code hook removed
    let claude_settings = temp.path().join("claude_home/.claude/settings.json");
    if claude_settings.exists() {
        let settings_content = fs::read_to_string(&claude_settings).unwrap();
        assert!(!settings_content.contains("markitdown"));
    }

    // Verify Codex instructions removed (file is either deleted or stripped)
    let codex_agents = temp.path().join("codex_home/.codex/AGENTS.md");
    if codex_agents.exists() {
        let agents_content = fs::read_to_string(&codex_agents).unwrap();
        assert!(!agents_content.contains("Document Conversion (Kedvio-managed)"));
    }

    // Verify shell profile PATH removed
    let profile = shell.targets().first().unwrap();
    let profile_content = fs::read_to_string(profile).unwrap();
    assert!(!profile_content.contains(&integration.venv_bin_dir().to_string_lossy().to_string()));

    // Verify receipt removed
    assert!(Receipt::load(&paths.receipts, "markitdown", "0.1.10").is_err());
}

/// Measures the local non-document hook fast path without imposing a timing
/// threshold on ordinary CI runs.
#[tokio::test]
#[ignore = "manual local latency benchmark; run with cargo test --test integration_markitdown_test benchmark_non_document_hook_latency -- --ignored --nocapture"]
async fn benchmark_non_document_hook_latency() {
    let temp = TempDir::new().unwrap();
    let (paths, runtime, shell) = setup_env(&temp);
    let (claude, codex) = setup_client_adapters(&temp, &paths);
    let integration = MarkItDownIntegration::new(paths, runtime, shell);
    integration.install(&[&claude, &codex]).await.unwrap();

    let hook_script = integration.hook_script_path();
    let non_doc = temp.path().join("source.rs");
    fs::write(&non_doc, "fn main() {}\n").unwrap();

    let baseline_script = temp.path().join("no-op-hook.sh");
    fs::write(&baseline_script, "#!/bin/bash\nexit 0\n").unwrap();
    fs::set_permissions(&baseline_script, fs::Permissions::from_mode(0o755)).unwrap();

    let measure_one = |script: &std::path::Path| {
        let started = Instant::now();
        let output = execute_hook_with_json(script, &non_doc);
        assert!(output.status.success());
        assert!(output.stdout.is_empty());
        started.elapsed()
    };

    for _ in 0..5 {
        let _ = measure_one(&baseline_script);
        let _ = measure_one(&hook_script);
    }

    let mut baseline_samples = Vec::with_capacity(1_000);
    let mut hook_samples = Vec::with_capacity(1_000);
    let mut hook_overhead_samples = Vec::with_capacity(1_000);
    for sample in 0..1_000 {
        let (baseline, hook) = if sample % 2 == 0 {
            let baseline = measure_one(&baseline_script);
            let hook = measure_one(&hook_script);
            (baseline, hook)
        } else {
            let hook = measure_one(&hook_script);
            let baseline = measure_one(&baseline_script);
            (baseline, hook)
        };
        baseline_samples.push(baseline);
        hook_samples.push(hook);
        hook_overhead_samples.push(hook.saturating_sub(baseline));
    }
    let summarize = |samples: &mut [std::time::Duration]| {
        samples.sort_unstable();
        (
            samples[samples.len() / 2].as_micros(),
            samples[(samples.len() * 95).div_ceil(100) - 1].as_micros(),
        )
    };
    let (baseline_p50, baseline_p95) = summarize(&mut baseline_samples);
    let (hook_p50, hook_p95) = summarize(&mut hook_samples);
    let (overhead_p50, overhead_p95) = summarize(&mut hook_overhead_samples);
    println!(
        "non_document_hook samples=1000 baseline_p50={baseline_p50}us baseline_p95={baseline_p95}us hook_p50={hook_p50}us hook_p95={hook_p95}us overhead_p50={overhead_p50}us overhead_p95={overhead_p95}us"
    );
}
