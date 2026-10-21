//! The probe accepts embedded scenarios only and never opens a supplied path.
use std::process::Command;

#[test]
fn rejects_paths_without_reading_or_modifying_sentinels() {
    let path = std::env::temp_dir().join(format!("kedvio-probe-sentinel-{}", std::process::id()));
    std::fs::write(&path, b"PRIVATE_CONTENT_SENTINEL").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_kedvio-transcript-evaluation"))
        .args(["--input", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert_eq!(result.stderr, b"{\"error\":\"arguments\"}\n");
    assert_eq!(std::fs::read(&path).unwrap(), b"PRIVATE_CONTENT_SENTINEL");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn all_scenarios_export_counts_and_coverage_without_source_sentinels() {
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio-transcript-evaluation"))
        .args(["--scenario", "all", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{:?}", output.stderr);
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for sentinel in [
        "IDENTITY_SENTINEL",
        "CONTENT_SENTINEL",
        "synthetic-message",
        "synthetic-thread",
    ] {
        assert!(!text.contains(sentinel));
    }
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();
    let rows = report.as_array().unwrap();
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0]["report"]["counts"]["input"], 180);
    assert_eq!(rows[1]["report"]["counts"]["input"], 150);
    assert_eq!(
        rows[2]["report"]["counts"]["write"],
        serde_json::Value::Null
    );
    assert_eq!(rows[4]["reader"]["lines_completed"], 1000);
    assert_eq!(rows[4]["report"]["coverage"]["budget_exhausted"], true);
    assert_eq!(rows[6]["report"]["coverage"]["partial_tail"], true);
    assert_eq!(rows[7]["report"]["coverage"]["oversized"], 1);
    assert_eq!(rows[7]["report"]["counts"]["input"], 150);
    for row in rows {
        assert!(row["physical_bytes_read"].as_u64().unwrap() <= 10 * 1024 * 1024);
        assert!(row["reader"]["peak_record_capacity"].as_u64().unwrap() <= 1024 * 1024);
    }
}

#[test]
fn valid_records_do_not_hide_malformed_or_unsupported_observations() {
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio-transcript-evaluation"))
        .args(["--scenario", "all", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let rows: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    for scenario in ["malformed", "unsupported"] {
        let row = rows
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["scenario"] == scenario)
            .expect("mixed-input scenario");
        assert_eq!(row["report"]["counts"]["input"], 150);
        assert_eq!(row["report"]["coverage"]["rejected"], 1);
        assert_eq!(row["report"]["complete"], false);
    }
    let ignored = rows
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["scenario"] == "ignored")
        .unwrap();
    assert_eq!(ignored["report"]["complete"], true);
}
