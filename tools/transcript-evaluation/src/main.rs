//! Runs embedded invented scenarios only; no filesystem input or network access.
#![forbid(unsafe_code)]
use kedvio_transcript_evaluation::{reader::*, *};
use serde::Serialize;
use std::io::{self, BufReader, Read, Write};
use std::time::Instant;

const CLAUDE: &[u8] = include_bytes!("../../../tests/fixtures/transcripts/claude-candidate.jsonl");
const NATIVE: &[u8] =
    include_bytes!("../../../tests/fixtures/transcripts/codex-native-candidate.jsonl");
const CUMULATIVE: &[u8] =
    include_bytes!("../../../tests/fixtures/transcripts/codex-cumulative-candidate.jsonl");
const PROGRESS: &[u8] =
    b"{\"type\":\"progress\",\"message\":\"CONTENT_SENTINEL\",\"payload\":17}\n";

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scenario {
    Claude,
    CodexNative,
    CodexCumulative,
    Ignored,
    ManySmall,
    Deep,
    Partial,
    Large,
    Malformed,
    Unsupported,
}
impl Scenario {
    fn profile(self) -> Profile {
        match self {
            Self::Claude => Profile::Claude,
            Self::CodexCumulative => Profile::CodexCumulative,
            _ => Profile::CodexNative,
        }
    }
    fn source(self) -> Box<dyn Read> {
        match self {
            Self::Malformed => Box::new(io::Cursor::new(b"{invalid\n".as_slice()).chain(io::Cursor::new(NATIVE))),
            Self::Unsupported => Box::new(io::Cursor::new(b"{\"type\":\"token_usage_record\",\"payload\":{\"usage\":{\"input_tokens\":1}}}\n".as_slice()).chain(io::Cursor::new(NATIVE))),
            Self::Claude => Box::new(io::Cursor::new(CLAUDE)),
            Self::CodexNative => Box::new(io::Cursor::new(NATIVE)),
            Self::CodexCumulative => Box::new(io::Cursor::new(CUMULATIVE)),
            Self::Ignored => Box::new(Pattern::new(PROGRESS, 100).chain(io::Cursor::new(NATIVE))),
            Self::ManySmall => {
                Box::new(Pattern::new(PROGRESS, 2000).chain(io::Cursor::new(NATIVE)))
            }
            Self::Deep => Box::new(io::Cursor::new(format!(
                "{{\"type\":\"progress\",\"ignored\":{}0{}}}\n",
                "[".repeat(127),
                "]".repeat(127)
            ))),
            Self::Partial => Box::new(io::Cursor::new(&NATIVE[..NATIVE.len() - 1])),
            Self::Large => Box::new(
                io::repeat(b'x')
                    .take(8 * 1024 * 1024)
                    .chain(io::Cursor::new(b"\n".as_slice()))
                    .chain(io::Cursor::new(NATIVE)),
            ),
        }
    }
}
// Stress input is generated as it is read; no giant fixture contaminates RSS.
struct Pattern {
    pattern: &'static [u8],
    position: u64,
    length: u64,
}
impl Pattern {
    fn new(pattern: &'static [u8], repetitions: u64) -> Self {
        Self {
            pattern,
            position: 0,
            length: pattern.len() as u64 * repetitions,
        }
    }
}
impl Read for Pattern {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = buf.len().min((self.length - self.position) as usize);
        for (i, byte) in buf[..n].iter_mut().enumerate() {
            *byte = self.pattern[((self.position + i as u64) % self.pattern.len() as u64) as usize];
        }
        self.position += n as u64;
        Ok(n)
    }
}
struct Counted<R> {
    inner: R,
    bytes: u64,
}
impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.bytes += n as u64;
        Ok(n)
    }
}
#[derive(Serialize)]
struct Measurement {
    scenario: Scenario,
    report: ProbeReport,
    reader: ReaderStats,
    physical_bytes_read: u64,
    synthetic_verified_start: bool,
    elapsed_ns: u128,
}
fn measure(scenario: Scenario) -> Result<Measurement, ProbeError> {
    let start = Instant::now();
    let profile = scenario.profile();
    let source = Counted {
        inner: scenario.source(),
        bytes: 0,
    };
    let mut source = BufReader::with_capacity(BUFFER_CAP, source.take(BYTE_BUDGET));
    let mut cursor = ReaderCursor::new(RECORD_CAP);
    let mut budget = ReadBudget::new(BYTE_BUDGET, LINE_BUDGET);
    let mut coverage = Coverage::default();
    let mut events = Vec::new();
    loop {
        match read_step(&mut source, &mut cursor, &mut budget)? {
            Frame::Record(line) => match parse_candidate(profile, &line) {
                Ok(Some(event)) => events.push(event),
                Ok(None) => (),
                Err(_) => coverage.rejected += 1,
            },
            Frame::DiscardedOversize => coverage.oversized += 1,
            Frame::PartialTail => {
                coverage.partial_tail = true;
                break;
            }
            Frame::BudgetEnd => {
                coverage.budget_exhausted = true;
                break;
            }
            Frame::Eof => break,
        }
    }
    let mut report = if profile == Profile::CodexCumulative {
        // This embedded scenario has exactly one explicitly hypothetical original-start record.
        // It is a comparison, not production segment/baseline inference.
        if events.len() != 1 {
            return Err(ProbeError::InvalidRecord);
        }
        let counts = match delta_cumulative(None, events[0].counts, Origin::VerifiedStart) {
            Delta::Usage(c) => c,
            _ => return Err(ProbeError::InvalidRecord),
        };
        ProbeReport {
            profile,
            counts,
            accepted: 1,
            duplicates: 0,
            conflicts: 0,
            covered_input: counts.input.zip(counts.read).map_or(0, |(n, _)| n),
            covered_read: counts.input.zip(counts.read).map_or(0, |(_, n)| n),
            coverage: Coverage::default(),
            complete: [counts.input, counts.read, counts.write, counts.output]
                .iter()
                .all(Option::is_some),
        }
    } else {
        fold_unique(profile, &events)?
    };
    report.apply_coverage(coverage);
    Ok(Measurement {
        scenario,
        report,
        reader: budget.stats,
        physical_bytes_read: source.get_ref().get_ref().bytes,
        synthetic_verified_start: profile == Profile::CodexCumulative,
        elapsed_ns: start.elapsed().as_nanos(),
    })
}
fn run() -> Result<(), ProbeError> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args != ["--scenario", "all", "--json"] {
        return Err(ProbeError::Arguments);
    }
    let scenarios = [
        Scenario::Claude,
        Scenario::CodexNative,
        Scenario::CodexCumulative,
        Scenario::Ignored,
        Scenario::ManySmall,
        Scenario::Deep,
        Scenario::Partial,
        Scenario::Large,
        Scenario::Malformed,
        Scenario::Unsupported,
    ];
    let measurements = scenarios
        .into_iter()
        .map(measure)
        .collect::<Result<Vec<_>, _>>()?;
    let json = serde_json::to_vec(&measurements).map_err(|_| ProbeError::Output)?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(&json).map_err(|_| ProbeError::Output)?;
    stdout.write_all(b"\n").map_err(|_| ProbeError::Output)
}
fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{{\"error\":\"{error}\"}}");
            std::process::ExitCode::FAILURE
        }
    }
}
