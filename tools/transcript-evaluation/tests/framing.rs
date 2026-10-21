//! Bounded framing and selective parser boundary behavior.
use kedvio_transcript_evaluation::{reader::*, *};
use std::io::{BufReader, Cursor, Read};

#[test]
fn line_cap_counts_lf_and_crlf_and_partial_tail_is_uncommitted() {
    for bytes in [b"123456\n".as_slice(), b"1234567\n", b"123456\r\n"] {
        let mut source = Cursor::new(bytes);
        let mut cursor = ReaderCursor::new(8);
        let mut budget = ReadBudget::new(100, 10);
        assert!(matches!(
            read_step(&mut source, &mut cursor, &mut budget).unwrap(),
            Frame::Record(_)
        ));
        assert_eq!(cursor.offset, bytes.len() as u64);
    }
    let mut cursor = ReaderCursor::new(8);
    let mut budget = ReadBudget::new(100, 10);
    assert!(matches!(
        read_step(&mut Cursor::new(b"12345678\n"), &mut cursor, &mut budget).unwrap(),
        Frame::DiscardedOversize
    ));
    assert_eq!(budget.stats.oversized, 1);
    let mut cursor = ReaderCursor::new(8);
    assert!(matches!(
        read_step(
            &mut Cursor::new(b"tail"),
            &mut cursor,
            &mut ReadBudget::new(100, 10)
        )
        .unwrap(),
        Frame::PartialTail
    ));
    assert_eq!(cursor.offset, 0);
    assert!(matches!(
        read_step(
            &mut Cursor::new(b"tail\n"),
            &mut cursor,
            &mut ReadBudget::new(100, 10)
        )
        .unwrap(),
        Frame::Record(_)
    ));
    assert_eq!(cursor.offset, 5);
}

#[test]
fn ignored_subtrees_obey_exact_depth_and_utf8_boundaries() {
    for depth in [127, 128, 129] {
        let line = format!(
            "{{\"type\":\"progress\",\"ignored\":{}0{}}}",
            "[".repeat(depth - 1),
            "]".repeat(depth - 1)
        );
        let result = parse_candidate(Profile::Claude, line.as_bytes());
        if depth <= 128 {
            assert!(result.is_ok(), "depth {depth}");
        } else {
            assert!(result.is_err());
        }
    }
    assert!(parse_candidate(Profile::Claude, b"{\"x\":\"\xff\"}").is_err());
    assert!(parse_candidate(Profile::Claude, b"{broken").is_err());
    assert!(
        parse_candidate(
            Profile::Claude,
            br#"{"ignored":{"escaped\\\"braces":"[[{{"}}"#
        )
        .is_ok()
    );
}

#[test]
fn oversize_discard_spans_invocations_and_never_parses_a_suffix() {
    let mut cursor = ReaderCursor::new(RECORD_CAP);
    let prefix = 8 * 1024 * 1024;
    let mut completed = 0;
    let mut calls = 0;
    while cursor.offset < prefix + 4 {
        let offset = cursor.offset;
        let mut source = std::io::repeat(b'x')
            .take(prefix)
            .chain(Cursor::new(b"\n{}\n"));
        std::io::copy(&mut source.by_ref().take(offset), &mut std::io::sink()).unwrap();
        let mut bounded = BufReader::with_capacity(BUFFER_CAP, source.take(2 * 1024 * 1024));
        let mut budget = ReadBudget::new(2 * 1024 * 1024, 1000);
        loop {
            match read_step(&mut bounded, &mut cursor, &mut budget).unwrap() {
                Frame::DiscardedOversize => completed += 1,
                Frame::Record(line) => assert_eq!(line, b"{}\n"),
                Frame::BudgetEnd | Frame::PartialTail | Frame::Eof => break,
            }
        }
        assert!(budget.stats.peak_record_capacity <= RECORD_CAP);
        assert!(budget.stats.bytes_read <= 2 * 1024 * 1024);
        assert!(cursor.offset > offset);
        calls += 1;
        assert!(calls < 10);
    }
    assert_eq!(completed, 1);
    assert_eq!(calls, 5);
}

#[test]
fn budgets_count_ignored_invalid_lines_and_physical_prefetch() {
    use std::cell::Cell;
    struct Counted<'a> {
        bytes: &'a Cell<usize>,
        inner: Cursor<Vec<u8>>,
    }
    impl Read for Counted<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.bytes.set(self.bytes.get() + n);
            Ok(n)
        }
    }
    let bytes = Cell::new(0);
    let source = Counted {
        bytes: &bytes,
        inner: Cursor::new(b"{}\ninvalid\n{}\nextra".to_vec()),
    };
    let mut source = BufReader::with_capacity(BUFFER_CAP, source.take(12));
    let mut cursor = ReaderCursor::new(RECORD_CAP);
    let mut budget = ReadBudget::new(12, 2);
    assert!(matches!(
        read_step(&mut source, &mut cursor, &mut budget).unwrap(),
        Frame::Record(_)
    ));
    assert!(matches!(
        read_step(&mut source, &mut cursor, &mut budget).unwrap(),
        Frame::Record(_)
    ));
    assert!(matches!(
        read_step(&mut source, &mut cursor, &mut budget).unwrap(),
        Frame::BudgetEnd
    ));
    assert_eq!(budget.stats.lines_completed, 2);
    assert_eq!(cursor.offset, 11);
    assert!(bytes.get() <= 12);
    assert!(bytes.get() as u64 >= budget.stats.bytes_read);
}

#[test]
fn full_size_eligible_records_survive_every_retained_boundary() {
    for size in [RECORD_CAP - 1, RECORD_CAP, RECORD_CAP + 1] {
        for terminator in ["\n", "\r\n"] {
            let prefix = "{\"type\":\"progress\",\"ignored\":\"";
            let suffix = format!("\"}}{terminator}");
            let line = format!(
                "{prefix}{}{suffix}",
                "x".repeat(size - prefix.len() - suffix.len())
            );
            let mut source = BufReader::with_capacity(BUFFER_CAP, Cursor::new(line.as_bytes()));
            let mut cursor = ReaderCursor::new(RECORD_CAP);
            let mut budget = ReadBudget::new(BYTE_BUDGET, LINE_BUDGET);
            match read_step(&mut source, &mut cursor, &mut budget).unwrap() {
                Frame::Record(bytes) if size <= RECORD_CAP => assert!(
                    parse_candidate(Profile::CodexNative, &bytes)
                        .unwrap()
                        .is_none()
                ),
                Frame::DiscardedOversize if size > RECORD_CAP => (),
                other => panic!("unexpected boundary result {other:?}"),
            }
            assert_eq!(cursor.offset, size as u64);
            assert!(budget.stats.peak_record_capacity <= RECORD_CAP);
        }
    }
}

#[test]
fn byte_budget_mid_record_rewinds_to_last_complete_line() {
    let mut source = Cursor::new(b"ok\npartial");
    let mut cursor = ReaderCursor::new(100);
    let mut budget = ReadBudget::new(6, 100);
    assert!(matches!(
        read_step(&mut source, &mut cursor, &mut budget).unwrap(),
        Frame::Record(_)
    ));
    assert!(matches!(
        read_step(&mut source, &mut cursor, &mut budget).unwrap(),
        Frame::BudgetEnd
    ));
    assert_eq!(cursor.offset, 3);
    assert_eq!(budget.stats.bytes_read, 6);
    let mut resumed = Cursor::new(b"partial\n");
    assert!(matches!(
        read_step(&mut resumed, &mut cursor, &mut ReadBudget::new(100, 100)).unwrap(),
        Frame::Record(_)
    ));
    assert_eq!(cursor.offset, 11);
}
