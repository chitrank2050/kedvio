//! Streaming line framing with explicit per-invocation budgets.
use crate::ProbeError;
use serde::Serialize;
use std::io::BufRead;

/// Experimental retained-line cap, including LF.
pub const RECORD_CAP: usize = 1024 * 1024;
/// Experimental physical-read budget per invocation.
pub const BYTE_BUDGET: u64 = 10 * 1024 * 1024;
/// Experimental completed-line budget per invocation.
pub const LINE_BUDGET: u64 = 1000;
/// Experimental buffering below the framing layer.
pub const BUFFER_CAP: usize = 64 * 1024;

/// Continuation state; no source bytes are persisted here.
#[derive(Debug)]
pub struct ReaderCursor {
    /// Resume position: last complete LF, or progress through an oversized record.
    pub offset: u64,
    /// Whether bytes belong to an already oversized record.
    pub discarding: bool,
    max_record_bytes: usize,
}
impl ReaderCursor {
    /// Start with a chosen experimental retained-line cap.
    pub fn new(max_record_bytes: usize) -> Self {
        Self {
            offset: 0,
            discarding: false,
            max_record_bytes,
        }
    }
}
/// Counters for one invocation, including ignored and malformed lines.
#[derive(Debug, Default, Serialize)]
pub struct ReaderStats {
    /// Bytes consumed by framing (physical prefetch is measured separately).
    pub bytes_read: u64,
    /// Lines terminated by LF, regardless of validity.
    pub lines_completed: u64,
    /// Within-cap frames returned.
    pub records_returned: u64,
    /// Oversized records completed and discarded.
    pub oversized: u64,
    /// Uncommitted unterminated tails.
    pub partial_tails: u64,
    /// Maximum transient record allocation capacity.
    pub peak_record_capacity: usize,
}
/// Mutable per-invocation limits and measurements.
pub struct ReadBudget {
    /// Remaining consumable bytes.
    pub remaining_bytes: u64,
    /// Remaining completed lines.
    pub remaining_lines: u64,
    /// Work already consumed this invocation.
    pub stats: ReaderStats,
}
impl ReadBudget {
    /// Set independent byte and completed-line limits.
    pub fn new(bytes: u64, lines: u64) -> Self {
        Self {
            remaining_bytes: bytes,
            remaining_lines: lines,
            stats: ReaderStats::default(),
        }
    }
}
/// One framing result; callers stop on PartialTail, BudgetEnd or Eof.
#[derive(Debug)]
pub enum Frame {
    /// Complete line including LF, bounded by the retained cap.
    Record(Vec<u8>),
    /// Unterminated input; normal-record progress remains uncommitted.
    PartialTail,
    /// An oversized record reached LF, counted exactly once.
    DiscardedOversize,
    /// A work limit stopped this invocation.
    BudgetEnd,
    /// End of input at a complete boundary.
    Eof,
}

/// Frame one record; callers must also limit the underlying Read before buffering.
///
/// After PartialTail/BudgetEnd, reopen at cursor.offset with a fresh buffer/budget.
/// Normal partial records are reread; oversized discard progress is resumable.
pub fn read_step<R: BufRead>(
    source: &mut R,
    cursor: &mut ReaderCursor,
    budget: &mut ReadBudget,
) -> Result<Frame, ProbeError> {
    let mut record = Vec::new();
    loop {
        if budget.remaining_bytes == 0 || budget.remaining_lines == 0 {
            return Ok(Frame::BudgetEnd);
        }
        let available = source.fill_buf().map_err(|_| ProbeError::Io)?;
        if available.is_empty() {
            return if record.is_empty() && !cursor.discarding {
                Ok(Frame::Eof)
            } else {
                budget.stats.partial_tails += 1;
                Ok(Frame::PartialTail)
            };
        }
        let allowed = available
            .len()
            .min(usize::try_from(budget.remaining_bytes).unwrap_or(usize::MAX));
        let segment = &available[..allowed];
        let lf = segment.iter().position(|b| *b == b'\n');
        let n = lf.map_or(allowed, |i| i + 1);
        if !cursor.discarding && n > cursor.max_record_bytes.saturating_sub(record.len()) {
            cursor.discarding = true;
            cursor.offset = cursor
                .offset
                .checked_add(record.len() as u64)
                .ok_or(ProbeError::Overflow)?;
            record.clear();
        }
        if cursor.discarding {
            cursor.offset = cursor
                .offset
                .checked_add(n as u64)
                .ok_or(ProbeError::Overflow)?;
        } else {
            // Exact reserve prevents geometric growth from exceeding the cap.
            record.reserve_exact(n);
            record.extend_from_slice(&segment[..n]);
            budget.stats.peak_record_capacity =
                budget.stats.peak_record_capacity.max(record.capacity());
        }
        source.consume(n);
        budget.remaining_bytes -= n as u64;
        budget.stats.bytes_read += n as u64;
        if lf.is_some() {
            budget.remaining_lines -= 1;
            budget.stats.lines_completed += 1;
            if cursor.discarding {
                cursor.discarding = false;
                budget.stats.oversized += 1;
                return Ok(Frame::DiscardedOversize);
            }
            cursor.offset = cursor
                .offset
                .checked_add(record.len() as u64)
                .ok_or(ProbeError::Overflow)?;
            budget.stats.records_returned += 1;
            return Ok(Frame::Record(record));
        }
    }
}
