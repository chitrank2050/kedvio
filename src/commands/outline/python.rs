//! Python declaration outline.
//!
//! Lists imports, classes and functions with the lines they cover. Class bodies are entered so
//! their methods are listed; function bodies are skipped. Blocks are found by indentation, one
//! logical line at a time, so brackets and strings that span lines do not look like code.

use super::{SymbolItem, SymbolKind, join_signature};

/// A class or function whose block is still open.
struct Open {
    symbol: usize,
    indent: usize,
    is_function: bool,
}

/// Extracts the outline of Python source.
pub(super) fn extract(content: &str) -> Vec<SymbolItem> {
    let lines: Vec<&str> = content.lines().collect();
    let mut symbols: Vec<SymbolItem> = Vec::new();
    let mut open: Vec<Open> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let text = lines[i].trim();
        if text.is_empty() || text.starts_with('#') {
            i += 1;
            continue;
        }
        let indent = lines[i].len() - lines[i].trim_start().len();
        let (end_line, header) = logical_line(&lines, i);
        open.retain(|block| block.indent < indent);
        for block in &open {
            symbols[block.symbol].end_line = end_line;
        }

        let kind = if text.starts_with("def ") || text.starts_with("async def ") {
            Some(SymbolKind::Function)
        } else if text.starts_with("class ") {
            Some(SymbolKind::Type)
        } else if text.starts_with("import ") || text.starts_with("from ") {
            Some(SymbolKind::Import)
        } else {
            None
        };
        if let Some(kind) = kind.filter(|_| !open.iter().any(|block| block.is_function)) {
            if kind != SymbolKind::Import {
                open.push(Open {
                    symbol: symbols.len(),
                    indent,
                    is_function: kind == SymbolKind::Function,
                });
            }
            symbols.push(SymbolItem {
                start_line: i + 1,
                end_line,
                kind,
                visibility: None,
                signature: header,
                doc: None,
            });
        }
        i = end_line;
    }

    symbols
}

/// The last line (1-based) of the logical line starting at `start`, and its text up to the first
/// colon outside brackets, without comments.
fn logical_line(lines: &[&str], start: usize) -> (usize, String) {
    let mut parts: Vec<&str> = Vec::new();
    let mut in_header = true;
    let mut depth = 0usize;
    let mut string: Option<(u8, bool)> = None; // its quote, and whether it is triple

    for (idx, line) in lines.iter().enumerate().skip(start) {
        let bytes = line.as_bytes();
        let mut header_end = line.len();
        let mut continues = false;
        let mut k = 0;
        while k < bytes.len() {
            let c = bytes[k];
            if c == b'\\' {
                continues = k + 1 == bytes.len();
                k += 2;
                continue;
            }
            let triple = bytes[k..].starts_with(&[c, c, c]);
            match string {
                Some((quote, needs_triple)) => {
                    if c == quote && (triple || !needs_triple) {
                        string = None;
                        k += if needs_triple { 2 } else { 0 };
                    }
                }
                None => match c {
                    b'"' | b'\'' => {
                        string = Some((c, triple));
                        k += if triple { 2 } else { 0 };
                    }
                    b'#' => {
                        header_end = header_end.min(k);
                        break;
                    }
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                    b':' if depth == 0 && in_header => {
                        parts.push(line[..k].trim());
                        in_header = false;
                    }
                    _ => {}
                },
            }
            k += 1;
        }
        if in_header {
            parts.push(line[..header_end].trim_end_matches('\\').trim());
        }
        // A string in single quotes ends with its line unless a backslash carries it on.
        if !continues && matches!(string, Some((_, false))) {
            string = None;
        }
        if string.is_none() && depth == 0 && !continues {
            return (idx + 1, join_signature(&parts));
        }
    }
    (lines.len(), join_signature(&parts))
}
