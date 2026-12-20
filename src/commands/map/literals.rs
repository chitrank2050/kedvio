//! Literal boundaries, including nested template interpolation and regular expressions.

/// Finds where regular expressions end, reading each part of a line at most twice.
///
/// Where a scan goes next depends only on its position and whether it is inside `[…]`, so one
/// that reaches a state from which an earlier scan never closed can't close either.
#[derive(Default)]
pub(super) struct RegexScanner {
    /// By position, whether a scan outside and inside a class is known not to close.
    unclosed: Vec<[bool; 2]>,
    path: Vec<(usize, bool)>,
}

impl RegexScanner {
    /// The end of the expression opened by the slash at `start`, flags included.
    /// Every call on one scanner must pass the same `bytes`.
    pub(super) fn end(&mut self, bytes: &[u8], start: usize) -> Option<usize> {
        self.path.clear();
        let mut i = start + 1;
        let mut class = false;
        while i < bytes.len() {
            if self
                .unclosed
                .get(i)
                .is_some_and(|known| known[usize::from(class)])
            {
                break;
            }
            self.path.push((i, class));
            match bytes[i] {
                b'\n' | b'\r' => break,
                b'\\' => i += 2,
                b'[' => {
                    class = true;
                    i += 1;
                }
                b']' => {
                    class = false;
                    i += 1;
                }
                b'/' if !class => {
                    i += 1;
                    while bytes.get(i).is_some_and(u8::is_ascii_alphabetic) {
                        i += 1;
                    }
                    return Some(i);
                }
                _ => i += 1,
            }
        }
        if !self.path.is_empty() {
            self.unclosed.resize(bytes.len(), [false; 2]);
        }
        for &(at, class) in &self.path {
            self.unclosed[at][usize::from(class)] = true;
        }
        None
    }
}

/// Finds where Rust raw strings end, without searching for a closing marker that isn't there.
#[derive(Default)]
pub(super) struct RawStringScanner {
    /// For growing runs of `#`, the run and the last quote followed by at least that many.
    closings: Option<Vec<(usize, usize)>>,
}

impl RawStringScanner {
    /// The end and contents of the raw string whose `r` is at `start`.
    /// Every call on one scanner must pass the same `source`.
    pub(super) fn end<'a>(&mut self, source: &'a str, start: usize) -> Option<(usize, &'a str)> {
        let bytes = source.as_bytes();
        let hashes = bytes[start + 1..]
            .iter()
            .take_while(|&&b| b == b'#')
            .count();
        let quote = start + 1 + hashes;
        if bytes.get(quote) != Some(&b'"') {
            return None;
        }
        let closings = self.closings.get_or_insert_with(|| last_closings(bytes));
        let (_, last) = closings.get(closings.partition_point(|&(run, _)| run < hashes))?;
        if *last <= quote {
            return None;
        }
        let marker = format!("\"{}", "#".repeat(hashes));
        let tail = &source[quote + 1..];
        let inner = &tail[..tail.find(&marker)?];
        Some((quote + 1 + inner.len() + marker.len(), inner))
    }
}

fn last_closings(bytes: &[u8]) -> Vec<(usize, usize)> {
    let mut closings: Vec<(usize, usize)> = Vec::new();
    let mut run = 0;
    for (at, byte) in bytes.iter().enumerate().rev() {
        if *byte == b'#' {
            run += 1;
            continue;
        }
        if *byte == b'"' && closings.last().is_none_or(|&(longest, _)| run > longest) {
            closings.push((run, at));
        }
        run = 0;
    }
    closings
}

pub(super) fn template_end(bytes: &[u8], start: usize, regexes: &mut RegexScanner) -> usize {
    // Zero denotes a template frame; nonzero denotes interpolation brace depth.
    let mut frames = vec![0usize];
    let mut i = start + 1;
    while i < bytes.len() {
        let Some(frame) = frames.last_mut() else {
            return i;
        };
        if *frame == 0 {
            match bytes[i] {
                b'\\' => i = (i + 2).min(bytes.len()),
                b'`' => {
                    frames.pop();
                    i += 1;
                }
                b'$' if bytes.get(i + 1) == Some(&b'{') => {
                    frames.push(1);
                    i += 2;
                }
                _ => i += 1,
            }
        } else {
            match bytes[i] {
                b'`' => {
                    frames.push(0);
                    i += 1;
                }
                b'"' | b'\'' => i = quoted_end(bytes, i),
                b'/' if bytes.get(i + 1) == Some(&b'/') => {
                    i += 2;
                    while i < bytes.len() && bytes[i] != b'\n' {
                        i += 1;
                    }
                }
                b'/' if bytes.get(i + 1) == Some(&b'*') => {
                    i += 2;
                    while i + 1 < bytes.len() && &bytes[i..i + 2] != b"*/" {
                        i += 1;
                    }
                    i = (i + 2).min(bytes.len());
                }
                b'/' if regex_start(bytes, i) => i = regexes.end(bytes, i).unwrap_or(i + 1),
                b'{' => {
                    *frame += 1;
                    i += 1;
                }
                b'}' => {
                    *frame -= 1;
                    if *frame == 0 {
                        frames.pop();
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        if frames.len() > 64 {
            return bytes.len();
        }
        if frames.is_empty() {
            return i;
        }
    }
    bytes.len()
}
fn regex_start(bytes: &[u8], start: usize) -> bool {
    let mut end = start;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end == 0 || b"{(=[,:;!?&|+-*%<>".contains(&bytes[end - 1]) {
        return true;
    }
    let mut word = end;
    while word > 0 && bytes[word - 1].is_ascii_alphabetic() {
        word -= 1;
    }
    matches!(
        &bytes[word..end],
        b"return" | b"throw" | b"case" | b"yield" | b"void" | b"typeof"
    )
}
fn quoted_end(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i = (i + 2).min(bytes.len());
        } else if bytes[i] == quote {
            return i + 1;
        } else {
            i += 1;
        }
    }
    bytes.len()
}

pub(super) struct SwiftString {
    pub end: usize,
    /// Code inside `\(…)`, without the parentheses.
    pub interpolations: Vec<std::ops::Range<usize>>,
}

enum SwiftFrame {
    Text {
        hashes: usize,
        multiline: bool,
    },
    /// Parentheses still open inside `\(…)`, and where its code starts.
    Code {
        parens: usize,
        start: usize,
    },
}

/// Reads a Swift string literal at `start`: plain, `"""` multi-line or `#"…"#` raw.
/// A plain literal left open ends with its line, so a typo can't hide the rest of the file.
/// Without a literal there, returns where its run of `#` ends: no literal opens before that.
pub(super) fn swift_string(bytes: &[u8], start: usize) -> Result<SwiftString, usize> {
    let (opening, mut i) = swift_quote(bytes, start)?;
    let mut frames = vec![opening];
    let mut interpolations = Vec::new();
    while i < bytes.len() && frames.len() <= 64 {
        match frames.last_mut() {
            Some(SwiftFrame::Text { hashes, multiline }) => {
                let hashes = *hashes;
                let hashed = |at: usize| {
                    bytes
                        .get(at..at + hashes)
                        .is_some_and(|run| run.iter().all(|&b| b == b'#'))
                };
                let quotes = if *multiline { 3 } else { 1 };
                if bytes[i..].starts_with(&b"\"\"\""[..quotes]) && hashed(i + quotes) {
                    frames.pop();
                    i += quotes + hashes;
                    if frames.is_empty() {
                        return Ok(SwiftString {
                            end: i,
                            interpolations,
                        });
                    }
                } else if bytes[i] == b'\\' && hashed(i + 1) {
                    i += 1 + hashes;
                    if bytes.get(i) == Some(&b'(') {
                        frames.push(SwiftFrame::Code {
                            parens: 0,
                            start: i + 1,
                        });
                    }
                    i += 1;
                } else if bytes[i] == b'\n' && !*multiline {
                    return Ok(SwiftString {
                        end: i,
                        interpolations: Vec::new(),
                    });
                } else {
                    i += 1;
                }
            }
            Some(SwiftFrame::Code { parens, start }) => {
                match swift_quote(bytes, i) {
                    Ok((text, next)) => {
                        frames.push(text);
                        i = next;
                        continue;
                    }
                    Err(run_end) if run_end > i => {
                        i = run_end;
                        continue;
                    }
                    Err(_) => {}
                }
                match bytes[i] {
                    b'(' => *parens += 1,
                    b')' if *parens > 0 => *parens -= 1,
                    b')' => {
                        let code = *start..i;
                        frames.pop();
                        // Nested interpolations are found again when this code is scanned.
                        if frames.len() == 1 {
                            interpolations.push(code);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            None => break,
        }
    }
    Ok(SwiftString {
        end: bytes.len(),
        interpolations: Vec::new(),
    })
}

/// The string opened at `i` and the index after its opening quote, or else the end of the run
/// of `#` at `i`, so callers don't count a long run again from each of its bytes.
fn swift_quote(bytes: &[u8], i: usize) -> Result<(SwiftFrame, usize), usize> {
    let hashes = bytes[i..].iter().take_while(|&&b| b == b'#').count();
    let quote = &bytes[i + hashes..];
    let multiline = quote.starts_with(b"\"\"\"");
    if !quote.starts_with(b"\"") {
        return Err(i + hashes);
    }
    Ok((
        SwiftFrame::Text { hashes, multiline },
        i + hashes + if multiline { 3 } else { 1 },
    ))
}
