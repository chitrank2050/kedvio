//! Conservative lexical tokens for static declarations, excluding comments and literal bodies.
use super::literals::{RawStringScanner, RegexScanner};
use crate::commands::outline::SourceLanguage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Kind {
    Word,
    String,
    Punctuation,
}
#[derive(Debug, Clone)]
pub(super) struct Token {
    pub text: String,
    pub kind: Kind,
    pub line: usize,
    pub column: usize,
    pub depth: usize,
}

pub(super) fn scan(source: &str, language: SourceLanguage) -> Vec<Token> {
    scan_into(source, language, Vec::new())
}

/// Like [`scan`], reusing the room of an earlier result. Growing a new one for every file leaves
/// many large freed blocks, which the system allocator keeps for a while.
pub(super) fn scan_into(
    source: &str,
    language: SourceLanguage,
    mut tokens: Vec<Token>,
) -> Vec<Token> {
    let bytes = source.as_bytes();
    tokens.clear();
    let mut i = 0;
    let mut line = 1;
    let mut column = 0;
    let mut depth: usize = 0;
    // End of the last run of `#` found not to open a Swift string.
    let mut hashes_end = 0;
    let mut regexes = RegexScanner::default();
    let mut raw_strings = RawStringScanner::default();
    while i < bytes.len() {
        let start = i;
        let start_line = line;
        let start_column = column;
        let rest = &source[i..];
        if bytes[i].is_ascii_whitespace() {
            i += 1;
        } else if language == SourceLanguage::Python && bytes[i] == b'#'
            || language != SourceLanguage::Python && rest.starts_with("//")
        {
            i += rest.find('\n').unwrap_or(rest.len());
        } else if language != SourceLanguage::Python && rest.starts_with("/*") {
            i += 2;
            let mut nesting = 1;
            while i < bytes.len() && nesting > 0 {
                if bytes[i..].starts_with(b"/*") {
                    nesting += 1;
                    i += 2;
                } else if bytes[i..].starts_with(b"*/") {
                    nesting -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        } else if let Some((end, inner)) = (language == SourceLanguage::Rust && bytes[i] == b'r')
            .then(|| raw_strings.end(source, i))
            .flatten()
        {
            i = end;
            tokens.push(Token {
                text: inner.into(),
                kind: Kind::String,
                line,
                column,
                depth,
            });
        } else if matches!(
            language,
            SourceLanguage::TypeScript | SourceLanguage::JavaScript
        ) && bytes[i] == b'`'
        {
            i = super::literals::template_end(bytes, i, &mut regexes);
            tokens.push(Token {
                text: String::new(),
                kind: Kind::String,
                line,
                column,
                depth,
            });
        } else if let Some(string) = (language == SourceLanguage::Swift && i >= hashes_end)
            .then(|| {
                super::literals::swift_string(bytes, i)
                    .map_err(|end| hashes_end = end)
                    .ok()
            })
            .flatten()
        {
            i = string.end;
            tokens.push(Token {
                text: String::new(),
                kind: Kind::String,
                line,
                column,
                depth,
            });
            // Interpolated code can use types, but nothing in it is a top-level declaration.
            for range in string.interpolations {
                tokens.extend(
                    scan(&source[range], language)
                        .into_iter()
                        .map(|token| Token {
                            line,
                            column,
                            depth: depth + token.depth + 1,
                            ..token
                        }),
                );
            }
        } else if let Some(end) = (matches!(
            language,
            SourceLanguage::TypeScript | SourceLanguage::JavaScript | SourceLanguage::Swift
        ) && bytes[i] == b'/'
            && regex_context(&tokens))
        .then(|| regexes.end(bytes, i))
        .flatten()
        {
            i = end;
            tokens.push(Token {
                text: String::new(),
                kind: Kind::String,
                line,
                column,
                depth,
            });
        } else if matches!(bytes[i], b'"' | b'\'' | b'`')
            && !is_lifetime(rest, language)
            && (language != SourceLanguage::Swift || bytes[i] == b'`')
        {
            let quote = bytes[i];
            let triple = language == SourceLanguage::Python
                && bytes[i..].starts_with(&[quote, quote, quote]);
            let width = if triple { 3 } else { 1 };
            i += width;
            let inner = i;
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i = (i + 2).min(bytes.len());
                } else if bytes[i..].starts_with(&[quote; 3][..width]) {
                    closed = true;
                    break;
                } else {
                    i += 1;
                }
            }
            let text = if closed {
                source.get(inner..i).unwrap_or("")
            } else {
                ""
            };
            if closed {
                i += width;
            }
            tokens.push(Token {
                text: text.into(),
                kind: Kind::String,
                line,
                column,
                depth,
            });
        } else if bytes[i].is_ascii_alphabetic() || bytes[i] == b'_' {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token {
                text: source[start..i].into(),
                kind: Kind::Word,
                line,
                column,
                depth,
            });
        } else {
            let ch = rest.chars().next().unwrap_or('\0');
            i += ch.len_utf8();
            if ch == '}' {
                depth = depth.saturating_sub(1);
            }
            tokens.push(Token {
                text: ch.to_string(),
                kind: Kind::Punctuation,
                line,
                column,
                depth,
            });
            if ch == '{' {
                depth += 1;
            }
        }
        // All slicing boundaries here are token boundaries; comment skipping may walk bytes.
        let segment = &bytes[start..i];
        let newlines = segment.iter().filter(|&&b| b == b'\n').count();
        if newlines > 0 {
            line = start_line + newlines;
            column = segment
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |n| segment.len() - n - 1);
        } else {
            column = start_column + segment.len();
        }
    }
    tokens
}

fn is_lifetime(text: &str, language: SourceLanguage) -> bool {
    if language != SourceLanguage::Rust || !text.starts_with('\'') {
        return false;
    }
    let end = text
        .as_bytes()
        .iter()
        .skip(1)
        .take_while(|&&b| b.is_ascii_alphanumeric() || b == b'_')
        .count()
        + 1;
    end > 1 && text.as_bytes().get(end) != Some(&b'\'')
}

fn regex_context(tokens: &[Token]) -> bool {
    tokens.last().is_none_or(|t| {
        matches!(
            t.text.as_str(),
            "=" | "(" | "[" | "," | ":" | ";" | "!" | "?" | "return" | "case" | "=>" | ">"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{Kind, SourceLanguage, scan};

    fn strings(source: &str, language: SourceLanguage) -> Vec<String> {
        scan(source, language)
            .into_iter()
            .filter(|token| token.kind == Kind::String)
            .map(|token| format!("{}:{}", token.column, token.text))
            .collect()
    }

    #[test]
    fn a_slash_can_close_after_an_earlier_one_on_its_line_did_not() {
        // The first slash reads the second inside a class; the second starts outside it.
        let source = "(/[(/ x/ word";
        let tokens = scan(source, SourceLanguage::TypeScript);
        assert_eq!(strings(source, SourceLanguage::TypeScript), ["4:"]);
        assert_eq!(tokens.last().map(|t| t.text.as_str()), Some("word"));
    }

    #[test]
    fn a_raw_string_can_close_after_one_with_more_hashes_did_not() {
        let source = "r##\"a\"# r#\"b\"# r\"c\"";
        assert_eq!(
            strings(source, SourceLanguage::Rust),
            ["3:a", "8:b", "15:c"]
        );
    }
}
