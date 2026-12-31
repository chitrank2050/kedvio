//! Opt-in local performance benchmarks for common Kedvio paths.

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;

use crate::clients::shell::ShellManager;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;
use crate::integrations::MarkItDownIntegration;
use crate::metrics::{METRICS_SCHEMA_VERSION, MetricEvent, MetricsLedger};
use crate::runtime::PythonRuntime;

const COMMAND_SAMPLES: usize = 20;
const HOOK_SAMPLES: usize = 100;
const SPAWNED_HOOK_SAMPLES: usize = 20;
const LEDGER_SAMPLES: usize = 20;
const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);
const HOOK_TIMEOUT: Duration = Duration::from_secs(2);

/// Runs local performance measurements without network access or client changes.
///
/// # Errors
///
/// Returns an error if the benchmark workspace cannot be created or the
/// benchmark ledger cannot be serialized.
pub fn run() -> Result<(), KedvioError> {
    println!("Kedvio Performance Benchmark");
    println!(
        "Local measurements; synthetic compression candidate only, no client output is processed."
    );
    println!();

    let executable = match std::env::current_exe() {
        Ok(executable) => {
            report(
                "status command",
                measure(COMMAND_SAMPLES, || {
                    measure_subcommand(&executable, "status")
                }),
            );
            report(
                "plan command",
                measure(COMMAND_SAMPLES, || measure_subcommand(&executable, "plan")),
            );
            Some(executable)
        }
        Err(error) => {
            println!("status/plan commands: unavailable ({error})");
            None
        }
    };

    match benchmark_hook() {
        Ok(summary) => println!(
            "non-document hook: total p50/p95={}/{} ms, added-over-control p50/p95={}/{} ms",
            milliseconds(summary.total.p50),
            milliseconds(summary.total.p95),
            milliseconds(summary.overhead.p50),
            milliseconds(summary.overhead.p95)
        ),
        Err(error) => println!("non-document hook: unavailable ({error})"),
    }
    benchmark_shell_output_folding();
    benchmark_optimizer_hook(executable.as_deref());
    benchmark_ledger()?;
    Ok(())
}

/// Returns machine-readable offline measurements using the ordinary benchmark fixtures.
///
/// # Errors
/// Returns a controlled error if its private temporary workspace cannot be created.
pub fn structured() -> Result<serde_json::Value, KedvioError> {
    use serde_json::json;
    fn row(name: &str, samples: usize, result: Result<Summary, String>) -> serde_json::Value {
        match result {
            Ok(summary) => {
                json!({"name": name, "samples": samples, "p50_ms": summary.p50.as_secs_f64() * 1000.0, "p95_ms": summary.p95.as_secs_f64() * 1000.0, "unavailable": null})
            }
            Err(_) => {
                json!({"name": name, "samples": 0, "p50_ms": null, "p95_ms": null, "unavailable": "The required local benchmark dependency or operation was unavailable"})
            }
        }
    }
    let workspace = TemporaryWorkspace::create()?;
    fs::create_dir(workspace.root.join("home"))?;
    let executable = std::env::current_exe()?;
    let mut rows = Vec::new();
    for name in ["status", "plan"] {
        rows.push(row(
            name,
            COMMAND_SAMPLES,
            measure(COMMAND_SAMPLES, || {
                measure_subcommand_scoped(&executable, name, Some(&workspace.root))
            }),
        ));
    }
    match benchmark_hook() {
        Ok(hook) => {
            rows.push(row("non_document_hook_total", HOOK_SAMPLES, Ok(hook.total)));
            rows.push(row(
                "non_document_hook_added_over_control",
                HOOK_SAMPLES,
                Ok(hook.overhead),
            ));
        }
        Err(error) => rows.push(row("non_document_hook", 0, Err(error))),
    }
    let enabled = KedvioPaths::from_root(workspace.root.join("enabled"));
    fs::create_dir(&enabled.root)?;
    fs::write(&enabled.optimizer_enabled, b"enabled\n")?;
    for (name, input) in synthetic_shell_outputs() {
        rows.push(row(
            &format!("fold:{name}"),
            HOOK_SAMPLES,
            measure(HOOK_SAMPLES, || {
                let start = Instant::now();
                let _ = crate::optimizer::fold_repeated_lines(&input);
                Ok(start.elapsed())
            }),
        ));
        let payload = serde_json::to_vec(
            &json!({"tool_name": "Bash", "tool_response": {"stdout": input, "stderr": "", "interrupted": false, "isImage": false}}),
        )?;
        rows.push(row(
            &format!("optimizer:{name}"),
            HOOK_SAMPLES,
            measure(HOOK_SAMPLES, || {
                measure_optimizer_hook_once(&enabled, &payload)
            }),
        ));
        rows.push(row(
            &format!("spawned_optimizer:{name}"),
            SPAWNED_HOOK_SAMPLES,
            measure(SPAWNED_HOOK_SAMPLES, || {
                measure_spawned_optimizer_hook_once(&executable, &enabled.root, &payload)
            }),
        ));
    }
    match ledger_samples() {
        Ok(samples) => {
            for sample in samples {
                for (name, summary) in [
                    ("append", sample.append),
                    ("read", sample.read),
                    ("prune", sample.prune),
                ] {
                    rows.push(row(
                        &format!("ledger:{}:{name}", sample.event_count),
                        LEDGER_SAMPLES,
                        Ok(summary),
                    ));
                }
            }
        }
        Err(error) => rows.push(row("ledger", 0, Err(error.to_string()))),
    }
    Ok(
        json!({"schema": 1, "synthetic": true, "provider_requests": false, "rows": rows, "warnings": ["Local synthetic measurements are not client scheduling latency or provider savings"]}),
    )
}

#[derive(Debug, Clone, Copy)]
struct Summary {
    p50: Duration,
    p95: Duration,
}

#[derive(Debug, Clone, Copy)]
struct HookSummary {
    total: Summary,
    overhead: Summary,
}

fn report(name: &str, result: Result<Summary, String>) {
    match result {
        Ok(summary) => println!(
            "{name}: p50={} ms, p95={} ms",
            milliseconds(summary.p50),
            milliseconds(summary.p95)
        ),
        Err(error) => println!("{name}: unavailable ({error})"),
    }
}

fn measure<F>(sample_count: usize, mut operation: F) -> Result<Summary, String>
where
    F: FnMut() -> Result<Duration, String>,
{
    for _ in 0..2 {
        operation()?;
    }
    let mut samples = Vec::with_capacity(sample_count);
    for _ in 0..sample_count {
        samples.push(operation()?);
    }
    samples.sort_unstable();
    Ok(Summary {
        p50: samples[samples.len() / 2],
        p95: samples[(samples.len() * 95).div_ceil(100) - 1],
    })
}

fn milliseconds(duration: Duration) -> String {
    format!("{:.3}", duration.as_secs_f64() * 1_000.0)
}

fn measure_subcommand(executable: &Path, name: &str) -> Result<Duration, String> {
    measure_subcommand_scoped(executable, name, None)
}
fn measure_subcommand_scoped(
    executable: &Path,
    name: &str,
    scope: Option<&Path>,
) -> Result<Duration, String> {
    let started = Instant::now();
    let mut command = Command::new(executable);
    if let Some(scope) = scope {
        command
            .env("HOME", scope.join("home"))
            .env("KEDVIO_ROOT", scope.join("state"));
    }
    command
        .arg(name)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start {name}: {error}"))?;
    let process_group_id = child.id();
    let status = wait_for_child(&mut child, process_group_id, COMMAND_TIMEOUT)?;
    if !status.success() {
        return Err(format!("{name} exited with {status}"));
    }
    Ok(started.elapsed())
}

fn benchmark_hook() -> Result<HookSummary, String> {
    let mut jq_command = Command::new("jq");
    jq_command
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    jq_command.process_group(0);
    let mut jq = jq_command
        .spawn()
        .map_err(|_| "jq is required for the installed hook".to_string())?;
    let jq_process_group_id = jq.id();
    let jq_status = wait_for_child(&mut jq, jq_process_group_id, HOOK_TIMEOUT)?;
    if !jq_status.success() {
        return Err("jq is required for the installed hook".into());
    }

    let workspace = TemporaryWorkspace::create().map_err(|error| error.to_string())?;
    let paths = KedvioPaths::from_root(workspace.root.join("kedvio"));
    let runtime = PythonRuntime::new(paths.clone());
    let shell = ShellManager::with_targets(Vec::new());
    let integration = MarkItDownIntegration::new(paths, runtime, shell);
    let hook_script = integration.hook_script_path();
    let hook_dir = hook_script
        .parent()
        .ok_or_else(|| "hook script has no parent directory".to_string())?;
    fs::create_dir_all(hook_dir).map_err(|error| error.to_string())?;
    fs::write(&hook_script, integration.generate_hook_script())
        .map_err(|error| error.to_string())?;

    let input_file = workspace.root.join("source.rs");
    fs::write(&input_file, "fn main() {}\n").map_err(|error| error.to_string())?;
    let payload = serde_json::to_vec(&serde_json::json!({
        "tool_name": "Read",
        "tool_input": { "file_path": input_file }
    }))
    .map_err(|error| error.to_string())?;

    let baseline_script = workspace.root.join("no-op-hook.sh");
    fs::write(&baseline_script, "#!/bin/bash\nINPUT=$(</dev/stdin)\n")
        .map_err(|error| error.to_string())?;

    for _ in 0..2 {
        run_hook_script(&baseline_script, &payload)?;
        run_hook_script(&hook_script, &payload)?;
    }

    let mut hook_samples = Vec::with_capacity(HOOK_SAMPLES);
    let mut overhead_samples = Vec::with_capacity(HOOK_SAMPLES);
    for sample in 0..HOOK_SAMPLES {
        let (baseline, hook) = if sample % 2 == 0 {
            let baseline = run_hook_script(&baseline_script, &payload)?;
            let hook = run_hook_script(&hook_script, &payload)?;
            (baseline, hook)
        } else {
            let hook = run_hook_script(&hook_script, &payload)?;
            let baseline = run_hook_script(&baseline_script, &payload)?;
            (baseline, hook)
        };
        hook_samples.push(hook);
        overhead_samples.push(hook.saturating_sub(baseline));
    }
    let total = summarize(&mut hook_samples);
    let overhead = summarize(&mut overhead_samples);
    Ok(HookSummary { total, overhead })
}

fn benchmark_shell_output_folding() {
    println!("synthetic shell-output folding candidate (bytes, not token estimates):");
    for (name, input) in synthetic_shell_outputs() {
        let candidate = crate::optimizer::fold_repeated_lines(&input);
        let input_bytes = input.len();
        let candidate_bytes = candidate.len();
        let reduced_bytes = input_bytes.saturating_sub(candidate_bytes);
        let reduction_percent = if input_bytes == 0 {
            0.0
        } else {
            reduced_bytes as f64 * 100.0 / input_bytes as f64
        };
        let result = measure(HOOK_SAMPLES, || {
            let started = Instant::now();
            let _candidate = crate::optimizer::fold_repeated_lines(&input);
            Ok(started.elapsed())
        });
        match result {
            Ok(summary) => println!(
                "  {name}: input={input_bytes} B, candidate={candidate_bytes} B, reduced={reduced_bytes} B ({reduction_percent:.1}%), transform p50/p95={}/{} ms",
                milliseconds(summary.p50),
                milliseconds(summary.p95)
            ),
            Err(error) => println!("  {name}: unavailable ({error})"),
        }
    }
}

fn benchmark_optimizer_hook(executable: Option<&Path>) {
    println!(
        "experimental Claude hook (spawned process & in-process handler; offline synthetic payloads, excludes Claude scheduling and client-side hook latency):"
    );
    let workspace = match TemporaryWorkspace::create() {
        Ok(workspace) => workspace,
        Err(error) => {
            println!("  unavailable ({error})");
            return;
        }
    };
    let disabled_paths = KedvioPaths::from_root(workspace.root.join("optimizer-disabled"));
    let enabled_paths = KedvioPaths::from_root(workspace.root.join("optimizer-enabled"));
    if let Err(error) = fs::create_dir_all(&enabled_paths.root) {
        println!("  unavailable (could not create temporary state directory: {error})");
        return;
    }
    if let Err(error) = fs::write(&enabled_paths.optimizer_enabled, b"enabled\n") {
        println!("  unavailable (could not create opt-in marker: {error})");
        return;
    }

    for (name, stdout) in synthetic_shell_outputs() {
        let payload = match serde_json::to_vec(&serde_json::json!({
            "tool_name": "Bash",
            "tool_response": {
                "stdout": stdout,
                "stderr": "",
                "interrupted": false,
                "isImage": false,
            }
        })) {
            Ok(payload) => payload,
            Err(error) => {
                println!("  {name}: unavailable (could not encode fixture: {error})");
                continue;
            }
        };
        let folded = crate::optimizer::fold_repeated_lines(&stdout);
        let reduced_bytes = stdout.len().saturating_sub(folded.len());
        let reduction_percent = if stdout.is_empty() {
            0.0
        } else {
            reduced_bytes as f64 * 100.0 / stdout.len() as f64
        };

        let mut in_process_enabled_samples = Vec::with_capacity(HOOK_SAMPLES);
        let mut in_process_added_samples = Vec::with_capacity(HOOK_SAMPLES);
        let mut in_process_failed = None;
        for sample in 0..HOOK_SAMPLES {
            let (disabled, enabled) = if sample % 2 == 0 {
                let disabled = measure_optimizer_hook_once(&disabled_paths, &payload);
                let enabled = measure_optimizer_hook_once(&enabled_paths, &payload);
                (disabled, enabled)
            } else {
                let enabled = measure_optimizer_hook_once(&enabled_paths, &payload);
                let disabled = measure_optimizer_hook_once(&disabled_paths, &payload);
                (disabled, enabled)
            };
            match (disabled, enabled) {
                (Ok(disabled), Ok(enabled)) => {
                    in_process_enabled_samples.push(enabled);
                    in_process_added_samples.push(enabled.saturating_sub(disabled));
                }
                (Err(error), _) | (_, Err(error)) => {
                    in_process_failed = Some(error);
                    break;
                }
            }
        }
        if let Some(error) = in_process_failed {
            println!("  {name}: unavailable ({error})");
            continue;
        }
        let in_process_added = summarize(&mut in_process_added_samples);

        if let Some(exe) = executable {
            let mut spawned_enabled_samples = Vec::with_capacity(SPAWNED_HOOK_SAMPLES);
            let mut spawned_disabled_samples = Vec::with_capacity(SPAWNED_HOOK_SAMPLES);
            let mut spawned_added_samples = Vec::with_capacity(SPAWNED_HOOK_SAMPLES);
            let mut spawned_failed = None;

            let _ = measure_spawned_optimizer_hook_once(exe, &disabled_paths.root, &payload);
            let _ = measure_spawned_optimizer_hook_once(exe, &enabled_paths.root, &payload);

            for sample in 0..SPAWNED_HOOK_SAMPLES {
                let (disabled, enabled) = if sample % 2 == 0 {
                    let disabled =
                        measure_spawned_optimizer_hook_once(exe, &disabled_paths.root, &payload);
                    let enabled =
                        measure_spawned_optimizer_hook_once(exe, &enabled_paths.root, &payload);
                    (disabled, enabled)
                } else {
                    let enabled =
                        measure_spawned_optimizer_hook_once(exe, &enabled_paths.root, &payload);
                    let disabled =
                        measure_spawned_optimizer_hook_once(exe, &disabled_paths.root, &payload);
                    (disabled, enabled)
                };
                match (disabled, enabled) {
                    (Ok(disabled), Ok(enabled)) => {
                        spawned_disabled_samples.push(disabled);
                        spawned_enabled_samples.push(enabled);
                        spawned_added_samples.push(enabled.saturating_sub(disabled));
                    }
                    (Err(error), _) | (_, Err(error)) => {
                        spawned_failed = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = spawned_failed {
                println!(
                    "  {name}: stdout reduction={reduced_bytes} B ({reduction_percent:.1}%), in-process added p50/p95={}/{} ms (spawned process unavailable: {error})",
                    milliseconds(in_process_added.p50),
                    milliseconds(in_process_added.p95)
                );
            } else {
                let spawned_enabled = summarize(&mut spawned_enabled_samples);
                let spawned_disabled = summarize(&mut spawned_disabled_samples);
                let spawned_added = summarize(&mut spawned_added_samples);
                println!(
                    "  {name}: stdout reduction={reduced_bytes} B ({reduction_percent:.1}%), in-process added p50/p95={}/{} ms, spawned process enabled p50/p95={}/{} ms, disabled={}/{} ms, added-over-disabled={}/{} ms",
                    milliseconds(in_process_added.p50),
                    milliseconds(in_process_added.p95),
                    milliseconds(spawned_enabled.p50),
                    milliseconds(spawned_enabled.p95),
                    milliseconds(spawned_disabled.p50),
                    milliseconds(spawned_disabled.p95),
                    milliseconds(spawned_added.p50),
                    milliseconds(spawned_added.p95)
                );
            }
        } else {
            println!(
                "  {name}: stdout reduction={reduced_bytes} B ({reduction_percent:.1}%), in-process handler added p50/p95={}/{} ms (spawned process measurement unavailable)",
                milliseconds(in_process_added.p50),
                milliseconds(in_process_added.p95)
            );
        }
    }
}

fn measure_spawned_optimizer_hook_once(
    executable: &Path,
    root: &Path,
    payload: &[u8],
) -> Result<Duration, String> {
    let started = Instant::now();
    let mut command = Command::new(executable);
    command
        .arg("optimize-hook")
        .env("KEDVIO_ROOT", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start optimize-hook: {error}"))?;
    let process_group_id = child.id();
    let Some(mut stdin) = child.stdin.take() else {
        stop_process(&mut child, process_group_id);
        return Err("optimize-hook stdin was unavailable".into());
    };
    if let Err(error) = stdin.write_all(payload) {
        stop_process(&mut child, process_group_id);
        return Err(format!("could not write optimize-hook input: {error}"));
    }
    drop(stdin);
    let status = wait_for_child(&mut child, process_group_id, HOOK_TIMEOUT)?;
    if !status.success() {
        return Err(format!("optimize-hook exited with {status}"));
    }
    Ok(started.elapsed())
}

fn measure_optimizer_hook_once(paths: &KedvioPaths, payload: &[u8]) -> Result<Duration, String> {
    let started = Instant::now();
    let mut output = Vec::new();
    crate::optimizer::run_claude_hook(paths, Cursor::new(payload), &mut output);
    Ok(started.elapsed())
}

fn synthetic_shell_outputs() -> Vec<(&'static str, String)> {
    let repeated_line =
        "warning: generated fixture contains an unused variable in src/generated.rs:14:5\n";
    let repetitive = repeated_line.repeat(64);

    let mut mixed = String::from("Checking kedvio v0.1.0\n");
    for index in 0..12 {
        mixed.push_str(&format!("Compiling fixture-crate-{index:02} v1.0.0\n"));
    }
    mixed.push_str(&repeated_line.repeat(12));
    mixed.push_str("Finished `dev` profile\n");

    let mut unique = String::new();
    for index in 0..64 {
        unique.push_str(&format!(
            "Compiling unique-fixture-crate-{index:02} v1.0.0\n"
        ));
    }

    let npm_warnings =
        include_str!("../../tests/fixtures/optimizer/npm_tree_warnings.txt").to_string();
    let git_status =
        include_str!("../../tests/fixtures/optimizer/git_status_large.txt").to_string();

    vec![
        ("repetitive", repetitive),
        ("mixed", mixed),
        ("unique", unique),
        ("npm-tree", npm_warnings),
        ("git-status", git_status),
    ]
}

fn run_hook_script(script: &Path, payload: &[u8]) -> Result<Duration, String> {
    let started = Instant::now();
    let mut command = Command::new("/bin/bash");
    command
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command
        .spawn()
        .map_err(|error| format!("could not start hook: {error}"))?;
    let process_group_id = child.id();
    let Some(mut stdin) = child.stdin.take() else {
        stop_process(&mut child, process_group_id);
        return Err("hook input was unavailable".into());
    };
    if let Err(error) = stdin.write_all(payload) {
        stop_process(&mut child, process_group_id);
        return Err(format!("could not write hook input: {error}"));
    }
    drop(stdin);
    let status = wait_for_child(&mut child, process_group_id, HOOK_TIMEOUT)?;
    if !status.success() {
        return Err(format!("hook exited with {status}"));
    }
    Ok(started.elapsed())
}

struct LedgerSample {
    event_count: usize,
    ledger_bytes: usize,
    append: Summary,
    read: Summary,
    prune: Summary,
}
fn benchmark_ledger() -> Result<(), KedvioError> {
    println!("metrics ledger (append/read/prune):");
    for sample in ledger_samples()? {
        let LedgerSample {
            event_count,
            ledger_bytes,
            append,
            read,
            prune,
        } = sample;
        println!(
            "  {event_count} events ({ledger_bytes} bytes): append p50/p95={}/{} ms, read={}/{} ms, prune={}/{} ms",
            milliseconds(append.p50),
            milliseconds(append.p95),
            milliseconds(read.p50),
            milliseconds(read.p95),
            milliseconds(prune.p50),
            milliseconds(prune.p95)
        );
    }
    Ok(())
}
fn seed_ledger(path: &Path, event_count: usize) -> Result<(), KedvioError> {
    let ledger = MetricsLedger {
        schema_version: METRICS_SCHEMA_VERSION,
        events: (0..event_count).map(|_| benchmark_event()).collect(),
        ..MetricsLedger::default()
    };
    ledger.save(path)?;
    Ok(())
}

fn ledger_samples() -> Result<Vec<LedgerSample>, KedvioError> {
    let workspace = TemporaryWorkspace::create()?;
    let mut results = Vec::new();
    for event_count in [100, 1_000, 10_000] {
        let mut append = Vec::with_capacity(LEDGER_SAMPLES);
        let mut read = Vec::with_capacity(LEDGER_SAMPLES);
        let mut prune = Vec::with_capacity(LEDGER_SAMPLES);
        let mut ledger_bytes = 0;

        for sample in 0..LEDGER_SAMPLES {
            let path = workspace
                .root
                .join(format!("metrics-{event_count}-{sample}.jsonl"));
            seed_ledger(&path, event_count)?;
            ledger_bytes = fs::metadata(&path)?.len() as usize;

            let lock = path.with_extension("lock");
            let event = benchmark_event();
            let started = Instant::now();
            MetricsLedger::record(&path, &lock, event)?;
            append.push(started.elapsed());

            let started = Instant::now();
            let _loaded = MetricsLedger::load(&path)?;
            read.push(started.elapsed());

            let started = Instant::now();
            MetricsLedger::default().prune_before(&path, "2027-01-01T00:00:00Z")?;
            prune.push(started.elapsed());
        }

        let append = summarize(&mut append);
        let read = summarize(&mut read);
        let prune = summarize(&mut prune);
        results.push(LedgerSample {
            event_count,
            ledger_bytes,
            append,
            read,
            prune,
        });
    }
    Ok(results)
}

fn summarize(samples: &mut [Duration]) -> Summary {
    samples.sort_unstable();
    Summary {
        p50: samples[samples.len() / 2],
        p95: samples[(samples.len() * 95).div_ceil(100) - 1],
    }
}

fn benchmark_event() -> MetricEvent {
    MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: "benchmark".into(),
        source: "benchmark".into(),
        tool: Some("benchmark".into()),
        command_category: Some("other".into()),
        input_bytes: 4_096,
        output_bytes: 2_048,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

fn wait_for_child(
    child: &mut Child,
    process_group_id: u32,
    timeout: Duration,
) -> Result<ExitStatus, String> {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
            Ok(None) => {
                stop_process(child, process_group_id);
                return Err(format!("process exceeded {} ms", timeout.as_millis()));
            }
            Err(error) => {
                stop_process(child, process_group_id);
                return Err(format!("could not wait for process: {error}"));
            }
        }
    }
}

fn stop_process(child: &mut Child, process_group_id: u32) {
    #[cfg(unix)]
    crate::core::process_group::kill(process_group_id);
    let _ = child.kill();
    let _ = child.wait();
}

struct TemporaryWorkspace {
    root: PathBuf,
}

impl TemporaryWorkspace {
    fn create() -> Result<Self, KedvioError> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir();
        for _ in 0..10 {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| KedvioError::Other(error.to_string()))?
                .as_nanos();
            let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
            let root = base.join(format!(
                "kedvio-benchmark-{}-{timestamp}-{sequence}",
                std::process::id()
            ));
            match create_workspace_dir(&root) {
                Ok(()) => {
                    return Ok(Self { root });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(KedvioError::Other(error.to_string())),
            }
        }
        Err(KedvioError::Other(
            "could not create a unique benchmark workspace".into(),
        ))
    }
}

fn create_workspace_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700);
        builder.create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

impl Drop for TemporaryWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::{TemporaryWorkspace, summarize, wait_for_child};
    use crate::optimizer::fold_repeated_lines;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    #[cfg(unix)]
    use std::os::unix::process::CommandExt;

    #[test]
    fn ledger_sample_starts_with_a_header_and_one_line_per_event() {
        let workspace = TemporaryWorkspace::create().unwrap();
        let path = workspace.root.join("metrics.jsonl");
        super::seed_ledger(&path, 2).unwrap();
        let before = std::fs::read_to_string(&path).unwrap();
        assert_eq!(before.lines().count(), 3);
        super::MetricsLedger::record(
            &path,
            &path.with_extension("lock"),
            super::benchmark_event(),
        )
        .unwrap();
        let after = std::fs::read_to_string(path).unwrap();
        assert!(after.starts_with(&before));
        assert_eq!(after.lines().count(), 4);
    }

    #[test]
    fn summary_uses_median_and_nearest_rank_p95() {
        let mut samples = (1..=20).map(Duration::from_millis).collect::<Vec<_>>();
        let summary = summarize(&mut samples);
        assert_eq!(summary.p50, Duration::from_millis(11));
        assert_eq!(summary.p95, Duration::from_millis(19));
    }

    #[test]
    fn folds_only_adjacent_duplicate_lines_when_the_output_shrinks() {
        let repeated = "a long repeated diagnostic line\n".repeat(4);
        assert_eq!(
            fold_repeated_lines(&repeated),
            "a long repeated diagnostic line [repeated 4 times]\n"
        );

        let unique = "first line\nsecond line\n";
        assert_eq!(fold_repeated_lines(unique), unique);

        let short_repeated = "x\n".repeat(4);
        assert_eq!(fold_repeated_lines(&short_repeated), short_repeated);
    }

    #[test]
    fn preserves_mixed_order_and_skips_carriage_return_progress_output() {
        let mixed = concat!(
            "a long repeated diagnostic line\n",
            "a long repeated diagnostic line\n",
            "distinct result\n",
            "a long repeated diagnostic line\n",
            "a long repeated diagnostic line\n",
        );
        assert_eq!(
            fold_repeated_lines(mixed),
            concat!(
                "a long repeated diagnostic line [repeated 2 times]\n",
                "distinct result\n",
                "a long repeated diagnostic line [repeated 2 times]\n",
            )
        );

        let progress = "\rBuilding 1/2\rBuilding 2/2\n";
        assert_eq!(fold_repeated_lines(progress), progress);
    }

    #[test]
    fn temporary_workspace_is_private_and_removed_on_drop() {
        let path;
        {
            let workspace = TemporaryWorkspace::create().unwrap();
            path = workspace.root.clone();
            assert!(path.is_dir());
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o700);
            }
        }
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn timed_out_hook_process_is_stopped_and_reaped() {
        let mut command = Command::new("/bin/bash");
        command
            .args(["-c", "sleep 10"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        let mut child = command.spawn().unwrap();
        let process_group_id = child.id();

        let error =
            wait_for_child(&mut child, process_group_id, Duration::from_millis(10)).unwrap_err();

        assert!(error.contains("process exceeded 10 ms"));
        assert!(child.try_wait().unwrap().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn timed_out_jq_probe_process_is_stopped_and_reaped() {
        let mut command = Command::new("/bin/bash");
        command
            .args(["-c", "sleep 10"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0);
        let mut child = command.spawn().unwrap();
        let process_group_id = child.id();

        let error =
            wait_for_child(&mut child, process_group_id, Duration::from_millis(10)).unwrap_err();

        assert!(error.contains("process exceeded 10 ms"));
        assert!(child.try_wait().unwrap().is_some());
    }
}
