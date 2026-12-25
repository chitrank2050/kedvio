//! The oldest timed responses are folded into totals instead of failing at the identity cap,
//! and only once nothing older can still be unread.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, History, Report},
};
use std::fs;

const META: &str = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";
const CAP: u64 = 25_000;
const KEEP: usize = 15_000;

fn setup() -> (tempfile::TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let source = temp.path().join("invented");
    fs::create_dir(&source).unwrap();
    (temp, paths, source)
}
/// Response `i` is observed `i` minutes after a fixed start, with input `i + 1`.
fn usage(i: u64) -> String {
    record(i, 0)
}
/// A record of response `i`, written `late` minutes after its first.
fn record(i: u64, late: i64) -> String {
    let start = time::OffsetDateTime::from_unix_timestamp(1_767_225_600).unwrap();
    let at = (start + time::Duration::minutes(i as i64 + late))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    format!(
        "{{\"timestamp\":\"{at}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"r{i}\",\"usage\":{{\"input_tokens\":{},\"cached_input_tokens\":0,\"output_tokens\":1}}}}}}\n",
        i + 1
    )
}
fn file(range: std::ops::Range<u64>) -> String {
    let mut body = String::from(META);
    for i in range {
        body.push_str(&usage(i));
    }
    body
}
fn sum(range: std::ops::Range<u64>) -> u64 {
    range.map(|i| i + 1).sum()
}
fn drain(paths: &KedvioPaths, root: &std::path::Path) -> Report {
    let mut report = transcripts::refresh(paths, root).unwrap();
    for _ in 0..40 {
        if report.coverage.backlog == 0 {
            break;
        }
        report = transcripts::refresh(paths, root).unwrap();
    }
    assert_eq!(report.coverage.backlog, 0, "backlog never drained");
    report
}

#[test]
fn passing_the_retention_point_folds_the_oldest_and_keeps_totals() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..21_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 21_000);
    assert_eq!(report.counts.input, Some(sum(0..21_000)));
    assert_eq!(report.covered_input, sum(0..21_000));
    let before = report.retired_before.clone().expect("a retirement point");

    let timeline = transcripts::timeline_for(&paths, transcripts::Client::Codex).unwrap();
    assert_eq!(timeline.points.len(), KEEP);
    assert!(timeline.points.iter().all(|p| p.point.at >= before));
    let status = transcripts::status(&paths).unwrap();
    assert_eq!(status.accepted, 21_000);
    assert_eq!(status.retired_before.as_deref(), Some(before.as_str()));
}

#[test]
fn older_history_not_yet_read_is_counted_not_skipped() {
    let (_temp, paths, root) = setup();
    // Recent sessions sort first, and four files without responses come before the oldest one.
    fs::write(root.join("a.jsonl"), file(5_000..26_000)).unwrap();
    for name in ["b.jsonl", "c.jsonl", "d.jsonl", "e.jsonl"] {
        fs::write(root.join(name), META).unwrap();
    }
    fs::write(root.join("f-old.jsonl"), file(0..3_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let first = transcripts::refresh(&paths, &root).unwrap();
    assert!(first.coverage.backlog > 0);
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 24_000);
    assert_eq!(report.coverage.retired, 0);
    assert_eq!(
        report.counts.input,
        Some(sum(0..3_000) + sum(5_000..26_000))
    );
    assert!(report.retired_before.is_some());
}

#[test]
fn copies_of_folded_responses_are_not_counted_again() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..21_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    drain(&paths, &root);

    // A fork copies early and late history into a new file, plus one new response.
    fs::write(
        root.join("b.jsonl"),
        format!("{}{}{}", file(0..100), usage(20_999), usage(30_000)),
    )
    .unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.coverage.retired, 100);
    assert_eq!(report.accepted, 21_001);
    assert_eq!(report.conflicts, 0);
    assert_eq!(report.counts.input, Some(sum(0..21_000) + 30_001));
}

#[test]
fn untimed_responses_stop_at_the_cap_and_keep_progress() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    for i in 0..=CAP {
        body.push_str(&format!("{{\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"u{i}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
    }
    fs::write(root.join("a.jsonl"), body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let mut report = transcripts::refresh(&paths, &root).unwrap();
    for _ in 0..4 {
        report = transcripts::refresh(&paths, &root).unwrap();
    }
    // Untimed responses cannot be folded, so reading waits at the cap without failing.
    assert_eq!(report.coverage.capacity, 1);
    assert_eq!(report.accepted as u64, CAP);
    assert_eq!(report.coverage.backlog, 1);
}

#[test]
fn many_sources_read_together_do_not_lock_at_the_cap() {
    let (_temp, paths, root) = setup();
    // Six sessions of 5,000; names sort newest first, as session files do.
    for n in 0..6u64 {
        let first = (5 - n) * 5_000;
        fs::write(root.join(format!("{n}.jsonl")), file(first..first + 5_000)).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 30_000);
    assert_eq!(report.coverage.retired, 0);
    assert_eq!(report.counts.input, Some(sum(0..30_000)));
    assert!(report.retired_before.is_some());
}

#[test]
fn a_large_new_session_after_folding_keeps_reading() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..21_000)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    drain(&paths, &root);
    fs::write(root.join("b.jsonl"), file(21_000..27_000)).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 27_000);
    assert_eq!(report.coverage.retired, 0);
    assert_eq!(report.counts.input, Some(sum(0..27_000)));
}

#[test]
fn baseline_identities_make_room_under_new_history() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..11_000)).unwrap();
    fs::write(root.join("b.jsonl"), file(11_000..22_000)).unwrap();
    transcripts::enable(&paths, &root, History::New).unwrap();
    // Responses after consent, a second apart.
    let start = time::OffsetDateTime::now_utc() + time::Duration::MINUTE;
    let mut body = String::from(META);
    for i in 0..4_000i64 {
        let at = (start + time::Duration::seconds(i))
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        body.push_str(&format!("{{\"timestamp\":\"{at}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"n{i}\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}}}\n"));
    }
    fs::write(root.join("c.jsonl"), body).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 4_000);
    assert_eq!(report.counts.input, Some(4_000));
}

#[test]
fn a_response_dated_far_ahead_does_not_move_the_cut() {
    let (_temp, paths, root) = setup();
    let future = usage(0).replace("2026-01-01T00:00:00Z", "2099-01-01T00:00:00Z");
    assert_ne!(future, usage(0));
    fs::write(
        root.join("a.jsonl"),
        format!(
            "{}{}",
            file(1..21_001),
            future.replace("\"r0\"", "\"later\"")
        ),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 21_001);
    let before = report.retired_before.expect("a retirement point");
    assert!(before.as_str() < "2027", "cut at {before}");
}

#[test]
fn a_copied_response_whose_records_cross_a_fold_edge_counts_once() {
    let (_temp, paths, root) = setup();
    // Each response has a second record a minute later, as multi-part responses do.
    let mut body = String::from(META);
    for i in 0..21_000 {
        body.push_str(&usage(i));
        body.push_str(&record(i, 1));
    }
    fs::write(root.join("a.jsonl"), &body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let first = drain(&paths, &root);
    assert_eq!(first.accepted, 21_000);
    assert!(first.retired_before.is_some());

    fs::write(root.join("b.jsonl"), &body).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 21_000);
    assert_eq!(report.counts.input, Some(sum(0..21_000)));
}

#[test]
fn importing_long_history_reads_the_oldest_sessions_first() {
    let (_temp, paths, root) = setup();
    // Sixty sessions of 1,000, one after another, whose names say nothing about their age.
    for n in 0..60u64 {
        let path = root.join(format!("{:02}.jsonl", n * 37 % 60));
        fs::write(&path, file(n * 1_000..(n + 1) * 1_000)).unwrap();
        let ended =
            std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_767_225_600 + n * 60_000);
        let opened = fs::File::options().write(true).open(&path).unwrap();
        opened.set_modified(ended).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 60_000);
    assert_eq!(report.counts.input, Some(sum(0..60_000)));
}

#[test]
fn files_beside_the_transcripts_do_not_use_up_the_entry_limit() {
    let (_temp, paths, root) = setup();
    fs::write(root.join("a.jsonl"), file(0..3)).unwrap();
    let results = root.join("tool-results");
    fs::create_dir(&results).unwrap();
    for i in 0..5_000 {
        fs::write(results.join(format!("{i}.txt")), "").unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    assert_eq!(drain(&paths, &root).accepted, 3);
}

#[test]
fn an_append_to_a_read_source_does_not_delay_an_unread_one() {
    let (_temp, paths, root) = setup();
    for n in 0..12u64 {
        let path = root.join(format!("{n:02}.jsonl"));
        fs::write(&path, file(n..n + 1)).unwrap();
        let ended = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_767_225_600 + n * 60);
        let opened = fs::File::options().write(true).open(&path).unwrap();
        opened.set_modified(ended).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    transcripts::refresh(&paths, &root).unwrap();

    let first = root.join("00.jsonl");
    let body = fs::read_to_string(&first).unwrap();
    fs::write(&first, format!("{body}{}", usage(500))).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.counts.input, Some(sum(0..7)));
    let report = drain(&paths, &root);
    assert_eq!(report.counts.input, Some(sum(0..12) + 501));
}

#[test]
fn an_old_session_continued_during_the_import_is_not_lost() {
    let (_temp, paths, root) = setup();
    // An early session was continued last, so neither its name nor its age gives it away.
    for n in (0..40u64).filter(|n| *n != 5) {
        fs::write(
            root.join(format!("{n:02}.jsonl")),
            file(n * 1_000..(n + 1) * 1_000),
        )
        .unwrap();
    }
    fs::write(
        root.join("99.jsonl"),
        format!("{}{}", file(5_000..6_000), usage(40_000)),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = drain(&paths, &root);
    assert_eq!(report.accepted, 40_001);
    assert_eq!(report.counts.input, Some(sum(0..40_001)));
}

#[test]
fn sources_that_keep_growing_without_responses_do_not_starve_others() {
    let (_temp, paths, root) = setup();
    let busy = ["a", "b", "c", "d"].map(|name| root.join(format!("{name}.jsonl")));
    for (n, path) in (0u64..).zip(&busy) {
        fs::write(path, file(n..n + 1)).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    drain(&paths, &root);
    let late = root.join("e.jsonl");
    fs::write(&late, file(10..11)).unwrap();
    let mut rounds = 0;
    loop {
        for path in &busy {
            let mut opened = fs::File::options().append(true).open(path).unwrap();
            std::io::Write::write_all(&mut opened, b"{\"type\":\"other\"}\n").unwrap();
        }
        let report = transcripts::refresh(&paths, &root).unwrap();
        rounds += 1;
        assert!(rounds <= 2, "the fifth source was not read");
        if report.accepted == 5 {
            break;
        }
    }
}

#[test]
fn sources_that_keep_gaining_responses_leave_a_place_for_others() {
    let (_temp, paths, root) = setup();
    let busy: Vec<_> = (0..6).map(|n| root.join(format!("{n}.jsonl"))).collect();
    for path in &busy {
        fs::write(path, META).unwrap();
    }
    // Truncated below what was read, which only a visit can notice.
    let changed = root.join("z.jsonl");
    fs::write(&changed, file(0..5)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    drain(&paths, &root);
    fs::write(&changed, META).unwrap();
    let noticed = (0..20u64).any(|round| {
        for (n, path) in (0u64..).zip(&busy) {
            let mut opened = fs::File::options().append(true).open(path).unwrap();
            let response = usage(100 + round * 10 + n);
            std::io::Write::write_all(&mut opened, response.as_bytes()).unwrap();
        }
        let report = transcripts::refresh(&paths, &root).unwrap();
        report.coverage.uncertain > 0
    });
    assert!(noticed);
}

#[test]
fn a_waiting_source_is_looked_at_again_only_when_it_changes() {
    let (_temp, paths, root) = setup();
    for n in 0..8u64 {
        fs::write(root.join(format!("{n}.jsonl")), file(100 + n..101 + n)).unwrap();
    }
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    transcripts::refresh(&paths, &root).unwrap();
    // The last one waits, then is replaced by older responses: it goes first again.
    fs::write(root.join("7.jsonl"), file(0..2)).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert!(report.coverage.backlog > 0);
    let points = transcripts::timeline_for(&paths, transcripts::Client::Codex)
        .unwrap()
        .points;
    assert!(points[0].point.at.starts_with("2026-01-01T00:00"));
}

#[test]
fn growing_unsupported_sources_do_not_starve_others() {
    let (_temp, paths, root) = setup();
    // No session metadata comes first, so these are never read however often they are visited.
    let busy = ["a", "b", "c", "d"].map(|name| root.join(format!("{name}.jsonl")));
    for path in &busy {
        fs::write(path, usage(0)).unwrap();
    }
    fs::write(root.join("e.jsonl"), file(10..11)).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let read = (0..3).any(|_| {
        let report = transcripts::refresh(&paths, &root).unwrap();
        for path in &busy {
            let mut opened = fs::File::options().append(true).open(path).unwrap();
            std::io::Write::write_all(&mut opened, usage(1).as_bytes()).unwrap();
        }
        report.accepted == 1
    });
    assert!(read, "the supported source was not read");
}
