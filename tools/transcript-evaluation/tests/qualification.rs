//! Behavioral qualification at the public accounting and framing boundaries.
use kedvio_transcript_evaluation::*;

const CLAUDE: &[u8] = include_bytes!("../../../tests/fixtures/transcripts/claude-candidate.jsonl");

#[test]
fn claude_categories_and_duplicate_identity_count_once() {
    let a = parse_candidate(Profile::Claude, CLAUDE).unwrap().unwrap();
    let b = parse_candidate(Profile::Claude, CLAUDE).unwrap().unwrap();
    let report = fold_unique(Profile::Claude, &[a, b]).unwrap();
    assert_eq!(report.counts.input, Some(180));
    assert_eq!(report.covered_read, 60);
    assert_eq!(report.accepted, 1);
    assert_eq!(report.duplicates, 1);
    assert!(report.complete);
}

const NATIVE: &[u8] =
    include_bytes!("../../../tests/fixtures/transcripts/codex-native-candidate.jsonl");
const CUMULATIVE: &[u8] =
    include_bytes!("../../../tests/fixtures/transcripts/codex-cumulative-candidate.jsonl");
fn claude(text: &str) -> CandidateEvent {
    parse_candidate(Profile::Claude, text.as_bytes())
        .unwrap()
        .unwrap()
}
fn native(text: &str) -> CandidateEvent {
    parse_candidate(Profile::CodexNative, text.as_bytes())
        .unwrap()
        .unwrap()
}

#[test]
fn codex_native_counts_only_completion_usage_and_bounds_signed_counters() {
    let a = parse_candidate(Profile::CodexNative, NATIVE)
        .unwrap()
        .unwrap();
    let b = native(
        &String::from_utf8(NATIVE.to_vec())
            .unwrap()
            .replace("synthetic-thread", "copied-thread"),
    );
    let report = fold_unique(Profile::CodexNative, &[a, b]).unwrap();
    assert_eq!(
        report.counts,
        UsageCounts {
            input: Some(150),
            read: Some(80),
            write: Some(0),
            output: Some(20)
        }
    );
    assert_eq!((report.accepted, report.duplicates), (1, 1));
    let oversized = String::from_utf8(NATIVE.to_vec()).unwrap().replace(
        "\"input_tokens\":150",
        "\"input_tokens\":18446744073709551615",
    );
    assert!(parse_candidate(Profile::CodexNative, oversized.as_bytes()).is_err());
}

#[test]
fn conflicting_replays_remove_prior_credit_and_never_restore_it() {
    let original = std::str::from_utf8(CLAUDE).unwrap();
    let report = fold_unique(
        Profile::Claude,
        &[
            claude(original),
            claude(&original.replace(":100", ":101")),
            claude(original),
        ],
    )
    .unwrap();
    assert_eq!((report.accepted, report.conflicts), (0, 1));
    assert_eq!(report.counts.input, None);
    assert!(!report.complete);
}

#[test]
fn unknown_fields_and_known_zero_have_different_coverage() {
    let original = std::str::from_utf8(CLAUDE).unwrap();
    let missing = original.replace("\"cache_read_input_tokens\":60,", "");
    let report = fold_unique(Profile::Claude, &[claude(&missing)]).unwrap();
    assert_eq!((report.counts.input, report.counts.read), (None, None));
    assert_eq!((report.covered_input, report.covered_read), (0, 0));
    assert!(!report.complete);
    let zero = original.replace(":60", ":0").replace(":20", ":0");
    let report = fold_unique(Profile::Claude, &[claude(&zero)]).unwrap();
    assert_eq!(
        (report.counts.input, report.counts.read),
        (Some(100), Some(0))
    );
    assert!(report.complete);
}

#[test]
fn unsupported_ids_and_external_parse_gaps_preserve_supported_counts() {
    let original = std::str::from_utf8(CLAUDE).unwrap();
    for id in [String::new(), "x".repeat(257)] {
        let unsupported = original.replace("synthetic-message", &id);
        let mut report =
            fold_unique(Profile::Claude, &[claude(original), claude(&unsupported)]).unwrap();
        report.apply_coverage(Coverage {
            rejected: 1,
            oversized: 1,
            partial_tail: true,
            budget_exhausted: true,
        });
        assert_eq!(report.counts.input, Some(180));
        assert_eq!(report.coverage.rejected, 2);
        assert!(!report.complete);
    }
    let escaped = original.replace("synthetic-message", "synthetic-\\u006dessage");
    assert_eq!(
        fold_unique(Profile::Claude, &[claude(original), claude(&escaped)])
            .unwrap()
            .duplicates,
        1
    );
    assert!(
        parse_candidate(
            Profile::Claude,
            br#"{"type":"progress","content":{"anything":"CONTENT_SENTINEL"}}"#
        )
        .unwrap()
        .is_none()
    );
}

#[test]
fn malformed_negative_duplicate_and_overflow_inputs_reject_without_excerpts() {
    let original = std::str::from_utf8(CLAUDE).unwrap();
    for bad in [
        original.replace(":100", ":-1"),
        original.replace(":100", ":18446744073709551616"),
        original.replace(":100", ":18446744073709551615"),
        original.replace(
            "\"input_tokens\":100",
            "\"input_tokens\":100,\"input_tokens\":100",
        ),
        original.replace(
            "\"content\":",
            "\"unknown\":null,\"unknown\":null,\"content\":",
        ),
        "{CONTENT_SENTINEL".into(),
    ] {
        let err = parse_candidate(Profile::Claude, bad.as_bytes())
            .err()
            .unwrap();
        assert!(!err.to_string().contains("CONTENT_SENTINEL"));
        assert!(
            !serde_json::to_string(&err)
                .unwrap()
                .contains("CONTENT_SENTINEL")
        );
    }
    let contradictory = std::str::from_utf8(NATIVE)
        .unwrap()
        .replace("\"cached_input_tokens\":80", "\"cached_input_tokens\":151");
    assert!(parse_candidate(Profile::CodexNative, contradictory.as_bytes()).is_err());
}

#[test]
fn cumulative_comparison_requires_baselines_and_never_sums_display_totals() {
    let c = parse_candidate(Profile::CodexCumulative, CUMULATIVE)
        .unwrap()
        .unwrap()
        .counts;
    assert_eq!(c.write, None);
    assert_eq!(c.output, Some(20));
    assert_eq!(
        delta_cumulative(None, c, Origin::Uncertain),
        Delta::Uncertain
    );
    let mut previous = None;
    let mut total = 0;
    for n in [100, 100, 150] {
        let current = UsageCounts {
            input: Some(n),
            ..c
        };
        match delta_cumulative(previous, current, Origin::VerifiedStart) {
            Delta::Usage(delta) => total += delta.input.unwrap(),
            Delta::Repeated => (),
            Delta::Uncertain => panic!("unexpected uncertainty"),
        }
        previous = Some(current);
    }
    assert_eq!(total, 150);
    assert_eq!(
        delta_cumulative(previous, c, Origin::VerifiedStart),
        Delta::Uncertain
    );
    assert!(
        parse_candidate(
            Profile::CodexCumulative,
            br#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#
        )
        .unwrap()
        .is_none()
    );
    assert!(fold_unique(Profile::CodexCumulative, &[]).is_err());
    assert!(
        fold_unique(
            Profile::Claude,
            &[parse_candidate(Profile::CodexNative, NATIVE)
                .unwrap()
                .unwrap()]
        )
        .is_err()
    );
    assert!(
        parse_candidate(Profile::CodexNative, CUMULATIVE)
            .unwrap()
            .is_none()
    );
    assert!(
        parse_candidate(Profile::CodexCumulative, NATIVE)
            .unwrap()
            .is_none()
    );
}

#[test]
fn aggregate_overflow_is_explicit_and_reports_never_export_sentinels() {
    let original = std::str::from_utf8(CLAUDE).unwrap();
    let a = CandidateEvent {
        profile: Profile::Claude,
        identity: Some("a".into()),
        counts: UsageCounts {
            input: Some(u64::MAX),
            read: Some(0),
            write: Some(0),
            output: Some(0),
        },
    };
    let b = claude(original);
    assert_eq!(
        fold_unique(Profile::Claude, &[a, b]).unwrap_err(),
        ProbeError::Overflow
    );
    for (profile, bytes) in [(Profile::Claude, CLAUDE), (Profile::CodexNative, NATIVE)] {
        let report = fold_unique(
            profile,
            &[parse_candidate(profile, bytes).unwrap().unwrap()],
        )
        .unwrap();
        let json = serde_json::to_string(&report).unwrap();
        for sentinel in [
            "CONTENT_SENTINEL",
            "IDENTITY_SENTINEL",
            "synthetic-message",
            "synthetic-thread",
        ] {
            assert!(!json.contains(sentinel));
        }
    }
}

#[test]
fn discriminator_routing_ignores_colliding_fields_outside_selected_usage() {
    for profile in [
        Profile::Claude,
        Profile::CodexNative,
        Profile::CodexCumulative,
    ] {
        for progress in [
            br#"{"type":"progress","message":"CONTENT_SENTINEL","payload":17}"#.as_slice(),
            br#"{"message":{"usage":"not counters"},"payload":{"usage":false},"type":"progress"}"#,
        ] {
            assert!(parse_candidate(profile, progress).unwrap().is_none());
        }
    }
    assert!(parse_candidate(Profile::CodexCumulative,
        br#"{"type":"event_msg","payload":{"type":"progress","info":"not counters","usage":false}}"#).unwrap().is_none());
    let native =
        std::str::from_utf8(NATIVE)
            .unwrap()
            .replacen("{", "{\"message\":\"CONTENT_SENTINEL\",", 1);
    let event = parse_candidate(Profile::CodexNative, native.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(
        fold_unique(Profile::CodexNative, &[event])
            .unwrap()
            .counts
            .input,
        Some(150)
    );
    // Discriminator routing must not skip whole-document validity checks.
    for malformed in [
        br#"{"type":"progress","message":"\uD800"}"#.as_slice(),
        br#"{"type":"progress","payload":{"duplicate":1,"duplicate":2}}"#,
    ] {
        assert!(parse_candidate(Profile::CodexNative, malformed).is_err());
    }
}
