//! Manual local benchmark for bounded ledger append, read, and prune costs.

#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant};

use kedvio::metrics::{MAX_METRIC_EVENTS, MetricEvent, MetricsLedger};

const SAMPLES: usize = 15;

#[test]
#[ignore = "manual benchmark; run with cargo test --test metrics_ledger_benchmark -- --ignored --nocapture"]
fn benchmark_ledger_operations_at_representative_sizes() {
    for size in [100, 1_000, MAX_METRIC_EVENTS] {
        let mut append = Vec::with_capacity(SAMPLES);
        let mut read = Vec::with_capacity(SAMPLES);
        let mut prune = Vec::with_capacity(SAMPLES);
        let mut bytes = 0;

        for sample in 0..SAMPLES {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("metrics.json");
            let ledger = MetricsLedger {
                schema_version: kedvio::metrics::METRICS_SCHEMA_VERSION,
                events: (0..size).map(|_| event()).collect(),
                extra: serde_json::Map::new(),
            };
            ledger.save(&path).unwrap();
            bytes = std::fs::metadata(&path).unwrap().len();

            let mut writer = MetricsLedger::default();
            let started = Instant::now();
            writer.append(&path, event_with_timestamp(sample)).unwrap();
            append.push(started.elapsed());

            let started = Instant::now();
            let _loaded = MetricsLedger::load(&path).unwrap();
            read.push(started.elapsed());

            let mut pruner = MetricsLedger::default();
            let started = Instant::now();
            pruner.prune_before(&path, "2026-09-22T00:00:00Z").unwrap();
            prune.push(started.elapsed());
        }

        println!(
            "events={size} bytes={bytes} append={} read={} prune={}",
            summarize(&mut append),
            summarize(&mut read),
            summarize(&mut prune),
        );
    }
}

fn event() -> MetricEvent {
    MetricEvent {
        timestamp: "2026-09-22T00:00:00Z".into(),
        client: "codex".into(),
        source: "markitdown".into(),
        tool: Some("markitdown".into()),
        command_category: Some("document".into()),
        input_bytes: 4_096,
        output_bytes: 2_048,
        measured_input_tokens: None,
        measured_output_tokens: None,
        failed_open: false,
        duration_ms: None,
        tool_failed: None,
    }
}

fn event_with_timestamp(sample: usize) -> MetricEvent {
    MetricEvent {
        timestamp: format!("2026-09-22T00:00:{:02}Z", sample),
        ..event()
    }
}

fn summarize(samples: &mut [Duration]) -> String {
    samples.sort_unstable();
    let median = samples[samples.len() / 2];
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    format!("p50={}us/p95={}us", median.as_micros(), p95.as_micros())
}
