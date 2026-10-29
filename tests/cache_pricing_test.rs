//! Offline profiles preserve decimal precision, unknown counts and explicit assumptions.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]
use kedvio::{commands::cache::pricing::Profile, metrics::transcripts::Counts};

fn profile() -> serde_json::Value {
    serde_json::json!({
        "provider":"example", "model":"assumed", "currency":"USD",
        "effective_date":"2026-10-22", "scope":"all_selected_observations",
        "ordinary_input_usd_per_million":"3", "cache_read_usd_per_million":"0.3",
        "cache_write_usd_per_million":"3.75", "cache_write_assumption":"All writes: declared 5-minute TTL, standard tier",
        "assume_missing_cache_writes_zero": false
    })
}
fn parse(value: &serde_json::Value) -> Profile {
    Profile::parse(&serde_json::to_vec(value).unwrap()).unwrap()
}
#[test]
fn fixed_point_cost_is_exact_and_zero_remains_known() {
    let p = parse(&profile());
    let estimate = p
        .estimate(&Counts {
            input: Some(180),
            read: Some(60),
            write: Some(20),
            output: None,
        })
        .unwrap()
        .unwrap();
    assert_eq!(estimate.baseline, "0.000540000000");
    assert_eq!(estimate.observed, "0.000393000000");
    assert_eq!(estimate.net, "0.000147000000");
    let zero = p
        .estimate(&Counts {
            input: Some(0),
            read: Some(0),
            write: Some(0),
            output: None,
        })
        .unwrap()
        .unwrap();
    assert_eq!(zero.net, "0.000000000000");
}
#[test]
fn missing_writes_need_explicit_zero_assumption_and_never_change_counts() {
    let counts = Counts {
        input: Some(100),
        read: Some(20),
        write: None,
        output: Some(10),
    };
    assert!(parse(&profile()).estimate(&counts).unwrap().is_none());
    let mut value = profile();
    value["assume_missing_cache_writes_zero"] = true.into();
    assert_eq!(
        parse(&value).estimate(&counts).unwrap().unwrap().net,
        "0.000054000000"
    );
    assert_eq!(counts.write, None);
    let unknown = Counts {
        input: None,
        ..counts
    };
    assert!(parse(&value).estimate(&unknown).unwrap().is_none());
}
#[test]
fn invalid_dates_scopes_models_and_rate_lexemes_are_rejected() {
    for (field, invalid) in [
        ("effective_date", "2026-02-30"),
        ("currency", "EUR"),
        ("scope", "auto"),
        ("model", ""),
        ("provider", "\nprovider"),
        ("cache_write_assumption", ""),
        ("ordinary_input_usd_per_million", "-1"),
        ("ordinary_input_usd_per_million", "1e3"),
        ("cache_read_usd_per_million", "NaN"),
        ("cache_write_usd_per_million", "1.0000001"),
        ("cache_write_usd_per_million", "1."),
        ("cache_write_usd_per_million", "9999999999999"),
    ] {
        let mut value = profile();
        value[field] = invalid.into();
        assert!(
            Profile::parse(&serde_json::to_vec(&value).unwrap()).is_err(),
            "{field}: {invalid}"
        );
    }
    let mut value = profile();
    value["unexpected"] = true.into();
    assert!(Profile::parse(&serde_json::to_vec(&value).unwrap()).is_err());
    let duplicate =
        serde_json::to_string(&profile())
            .unwrap()
            .replacen('{', "{\"currency\":\"USD\",", 1);
    assert!(Profile::parse(duplicate.as_bytes()).is_err());
    assert!(Profile::parse(&vec![b' '; 16385]).is_err());
}
#[test]
fn contradictory_counts_error_and_large_valid_counts_use_checked_exact_arithmetic() {
    let p = parse(&profile());
    assert!(
        p.estimate(&Counts {
            input: Some(10),
            read: Some(9),
            write: Some(2),
            output: None
        })
        .is_err()
    );
    let mut value = profile();
    value["ordinary_input_usd_per_million"] = "999999999999.999999".into();
    let result = parse(&value)
        .estimate(&Counts {
            input: Some(u64::MAX),
            read: Some(0),
            write: Some(0),
            output: None,
        })
        .unwrap()
        .unwrap();
    assert_eq!(result.net, "0.000000000000");
    assert_eq!(result.baseline, "18446744073709551596553255.926290448385");
}
#[test]
fn explicit_profile_read_rejects_symlinks_and_non_regular_inputs() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("profile.json");
    std::fs::write(&path, serde_json::to_vec(&profile()).unwrap()).unwrap();
    assert!(Profile::read(&path).is_ok());
    let alias = tmp.path().join("alias");
    std::os::unix::fs::symlink(&path, &alias).unwrap();
    assert!(Profile::read(&alias).is_err());
    assert!(Profile::read(tmp.path()).is_err());
}
