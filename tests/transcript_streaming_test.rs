//! Long sources are read in slices across refreshes, and backlog drains to zero.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::{
    core::paths::KedvioPaths,
    metrics::transcripts::{self, History},
};
use std::{fs, io::Write};

fn setup() -> (tempfile::TempDir, KedvioPaths, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let source = temp.path().join("invented");
    fs::create_dir(&source).unwrap();
    (temp, paths, source)
}
const META: &str = "{\"type\":\"session_meta\",\"payload\":{\"cli_version\":\"0.160.0\"}}\n";
fn usage(id: &str, input: u64) -> String {
    let timestamp = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    format!(
        "{{\"timestamp\":\"{timestamp}\",\"type\":\"token_usage_record\",\"payload\":{{\"response_id\":\"{id}\",\"usage\":{{\"input_tokens\":{input},\"cached_input_tokens\":0,\"output_tokens\":1}}}}}}\n"
    )
}
fn filler(bytes: usize) -> String {
    format!("{{\"type\":\"other\",\"x\":\"{}\"}}\n", "x".repeat(bytes))
}

#[test]
fn sources_over_sixteen_mebibytes_are_read_in_slices() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    body.push_str(&usage("early", 100));
    // About 24 MiB of ordinary records between two responses.
    let line = filler(64 * 1024);
    for _ in 0..384 {
        body.push_str(&line);
    }
    body.push_str(&usage("late", 200));
    let file = root.join("long.jsonl");
    fs::write(&file, &body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let first = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(first.accepted, 1);
    assert_eq!(first.coverage.oversized, 0);
    assert_eq!(first.coverage.backlog, 1);
    let second = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(second.accepted, 2);
    assert_eq!(second.counts.input, Some(300));
    assert_eq!(second.coverage.backlog, 0);

    // A rewrite inside the part already read is still detected.
    let mut changed = body.into_bytes();
    let at = META.len() + 40;
    changed[at] = if changed[at] == b'1' { b'2' } else { b'1' };
    fs::write(&file, changed).unwrap();
    let third = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(third.coverage.uncertain, 1);
    assert_eq!(third.accepted, 2);
}

#[test]
fn more_than_twenty_thousand_records_continue_on_the_next_visit() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    let line = filler(8);
    for _ in 0..25_000 {
        body.push_str(&line);
    }
    body.push_str(&usage("after-many", 50));
    fs::write(root.join("many.jsonl"), body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let first = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(first.accepted, 0);
    assert_eq!(first.coverage.backlog, 1);
    let second = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(second.accepted, 1);
    assert_eq!(second.coverage.backlog, 0);
}

#[test]
fn backlog_ignores_unfinished_lines_and_unsupported_sources_until_they_grow() {
    let (_temp, paths, root) = setup();
    let unfinished = root.join("unfinished.jsonl");
    fs::write(
        &unfinished,
        format!("{META}{}", usage("done", 10).trim_end_matches('\n')),
    )
    .unwrap();
    let unsupported = root.join("unsupported.jsonl");
    fs::write(
        &unsupported,
        format!("{META}{}", usage("other", 10)).replace("0.160.0", "nightly"),
    )
    .unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 0);
    assert_eq!(report.coverage.partial, 1);
    assert_eq!(report.coverage.unsupported, 1);
    assert_eq!(report.coverage.backlog, 0);

    writeln!(
        fs::OpenOptions::new()
            .append(true)
            .open(&unfinished)
            .unwrap()
    )
    .unwrap();
    fs::OpenOptions::new()
        .append(true)
        .open(&unsupported)
        .unwrap()
        .write_all(usage("more", 10).as_bytes())
        .unwrap();
    assert_eq!(
        transcripts::status(&paths).unwrap().coverage.backlog,
        0,
        "status reports the last refresh"
    );
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 1);
    assert_eq!(report.coverage.unsupported, 1);
    assert_eq!(report.coverage.backlog, 0);
}

#[test]
fn an_unfinished_oversized_record_is_skipped_once_not_reread() {
    let (_temp, paths, root) = setup();
    let file = root.join("huge.jsonl");
    let mut body = String::from(META);
    body.push_str(&usage("before", 10));
    // 20 MiB with no newline yet: more than one visit's budget.
    body.push_str(&"y".repeat(20 * 1024 * 1024));
    fs::write(&file, &body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();

    let first = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(first.accepted, 1);
    assert_eq!(first.coverage.oversized, 1);
    // The cut record is finished later; its remainder is skipped and reading continues.
    let mut append = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(append).unwrap();
    append.write_all(usage("after", 20).as_bytes()).unwrap();
    let mut report = transcripts::refresh(&paths, &root).unwrap();
    for _ in 0..3 {
        if report.coverage.backlog == 0 {
            break;
        }
        report = transcripts::refresh(&paths, &root).unwrap();
    }
    assert_eq!(report.accepted, 2);
    assert_eq!(report.counts.input, Some(30));
    assert_eq!(report.coverage.backlog, 0);
    assert_eq!(report.coverage.rejected, 0);
}

#[test]
fn codex_metadata_with_an_oversized_first_line_is_unsupported_on_every_path() {
    let (_temp, paths, root) = setup();
    let padded = format!(
        "{}{}\n",
        META.trim_end_matches('\n'),
        " ".repeat(1024 * 1024 + 1)
    );
    let file = root.join("padded.jsonl");
    fs::write(&file, format!("{padded}{}", usage("one", 10))).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 0);
    assert_eq!(report.coverage.unsupported, 1);
    fs::OpenOptions::new()
        .append(true)
        .open(&file)
        .unwrap()
        .write_all(usage("two", 10).as_bytes())
        .unwrap();
    let report = transcripts::refresh(&paths, &root).unwrap();
    assert_eq!(report.accepted, 0);
    assert_eq!(report.coverage.unsupported, 1);
}

#[test]
fn long_sources_catch_up_in_few_visits() {
    let (_temp, paths, root) = setup();
    let mut body = String::from(META);
    let line = filler(64 * 1024);
    // About 100 MiB: fixed 16 MiB slices would need seven visits.
    for _ in 0..1600 {
        body.push_str(&line);
    }
    body.push_str(&usage("end", 5));
    fs::write(root.join("long.jsonl"), body).unwrap();
    transcripts::enable(&paths, &root, History::Existing).unwrap();
    let mut visits = 0;
    loop {
        visits += 1;
        let report = transcripts::refresh(&paths, &root).unwrap();
        if report.coverage.backlog == 0 {
            assert_eq!(report.accepted, 1);
            break;
        }
        assert!(visits < 6, "took more than five visits");
    }
}
