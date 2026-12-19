//! Bounded pattern masking; this is not a general-purpose secret detector.
use crate::core::error::KedvioError;
use regex::{Captures, Regex};
use std::{collections::HashSet, sync::OnceLock};

/// How far before a literal its declaration is read, so a long line stays linear to screen.
const DECLARATION_WINDOW: usize = 1024;

struct Rules {
    strings: Regex,
    source_literals: Regex,
    pem: Regex,
    tokens: Regex,
    aws: Regex,
    assignments: Regex,
    triple: Regex,
    yaml_block: Regex,
}

/// What the masked text is, which decides how an unquoted `name: value` reads.
#[derive(Clone, Copy, PartialEq)]
enum Text {
    /// A configuration file, where a bare scalar is a value.
    Configuration,
    /// The contents of a source literal: configuration, except that `name::item` is a path.
    Literal,
    /// Code outside literals, where a bare scalar is an expression.
    Code,
}

/// Finds where a value opened by an escaped quote ends, and whether the same quote closes it.
/// `opener` is the backslashes and quote; fewer backslashes close an enclosing literal instead.
fn escaped_value_end(opener: &str, body: &str) -> (usize, bool) {
    let quote = opener.as_bytes()[opener.len() - 1];
    let mut escapes = 0;
    for (index, byte) in body.bytes().enumerate() {
        if byte == b'\\' {
            escapes += 1;
            continue;
        }
        if byte == b'\n' || (byte == quote && escapes < opener.len()) {
            return (
                index - escapes,
                escapes + 1 == opener.len() && byte == quote,
            );
        }
        escapes = 0;
    }
    (body.len(), false)
}

fn sensitive_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "aws_secret_access_key"
            | "aws_secret_key"
            | "api_key"
            | "apikey"
            | "secret_key"
            | "secret"
            | "password"
            | "auth_token"
            | "access_token"
            | "token"
            | "private_key"
    )
}

/// Whether a literal directly after `prefix` is the value of a sensitive name.
fn sensitive_assignment(prefix: &str) -> bool {
    let mut start = prefix.len().saturating_sub(DECLARATION_WINDOW);
    while !prefix.is_char_boundary(start) {
        start += 1;
    }
    let prefix = strip_literal_prefix(&prefix[start..]).trim_end_matches([' ', '\t']);
    if let Some(key) = prefix.strip_suffix(':') {
        return sensitive_key(trailing_name(key).1);
    }
    prefix
        .strip_suffix('=')
        .is_some_and(|key| sensitive_key(trailing_name(key).1) || sensitive_annotation(key))
}

/// Drops a byte, C or raw string marker that belongs to the literal, such as `r` or `br`.
fn strip_literal_prefix(text: &str) -> &str {
    let rest = text.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
    let marker = text[rest.len()..].to_ascii_lowercase();
    if matches!(marker.as_str(), "r" | "b" | "br" | "rb" | "c" | "cr") {
        rest
    } else {
        text
    }
}

/// Splits an optionally quoted name off the end of `text`.
fn trailing_name(text: &str) -> (&str, &str) {
    let text = text.trim_end_matches([' ', '\t']);
    let (text, quote) = match text.as_bytes().last() {
        Some(b'"') => (&text[..text.len() - 1], "\""),
        Some(b'\'') => (&text[..text.len() - 1], "'"),
        _ => (text, ""),
    };
    let rest = text.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
    (
        rest.strip_suffix(quote).unwrap_or(rest),
        &text[rest.len()..],
    )
}

/// Whether `text`, which ends before `=`, declares a sensitive name with a type annotation.
fn sensitive_annotation(text: &str) -> bool {
    let Some(colon) = annotation_colon(text) else {
        return false;
    };
    // `password?:` and `password!:` are optional and definite TypeScript properties.
    let declared = text[..colon]
        .trim_end_matches([' ', '\t'])
        .trim_end_matches(['?', '!']);
    let (before, name) = trailing_name(declared);
    if !sensitive_key(name) {
        return false;
    }
    // `.password:` is a case pattern, `? token :` a conditional and `|token: T|` a closure.
    if before.trim_end().ends_with(['.', '?', '|']) {
        return false;
    }
    let statement = before
        .rsplit(['\n', ';', '{', '}'])
        .next()
        .unwrap_or("")
        .trim();
    let mut words = statement.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
    match words.next().unwrap_or("") {
        "case" | "for" | "with" | "except" => false,
        "if" | "elif" | "while" => matches!(words.next_back(), Some("let" | "var")),
        _ => true,
    }
}

/// Finds the colon that starts the type annotation at the end of `text`.
fn annotation_colon(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    // Comparison and compound assignment operators also end in `=`.
    if matches!(
        bytes.last()?,
        b'=' | b'!' | b'+' | b'-' | b'*' | b'/' | b'%'
    ) {
        return None;
    }
    let mut depth = 0usize;
    let mut index = bytes.len();
    while index > 0 {
        index -= 1;
        let previous = index.checked_sub(1).map(|i| bytes[i]);
        match bytes[index] {
            b'>' if matches!(previous, Some(b'-' | b'=')) => index -= 1,
            b')' | b']' | b'}' | b'>' => depth += 1,
            b'(' | b'[' | b'{' | b'<' => depth = depth.checked_sub(1)?,
            b':' if previous == Some(b':') => index -= 1,
            b':' if depth == 0 => return Some(index),
            b',' | b';' | b'=' | b'\n' if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// Whether the quote at `start` opens a Rust lifetime such as `&'static str`, not a literal.
fn is_lifetime(input: &str, start: usize) -> bool {
    let Some(tail) = input[start..].strip_prefix('\'') else {
        return false;
    };
    let rest = tail.trim_start_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
    input[..start].ends_with('&') && rest.len() < tail.len() && rest.starts_with(' ')
}

impl Rules {
    fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            strings: Regex::new(r#""(?:[^"\\]|\\.)*""#)?,
            source_literals: Regex::new(
                r####"#+"|(?s:""".*?"""|'''.*?''')|"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'|`(?:[^`\\]|\\.)*`"####,
            )?,
            pem: Regex::new(r"-----BEGIN ([A-Z ]*PRIVATE KEY)-----")?,
            tokens: Regex::new(
                r"(^|[^A-Za-z0-9_-])(?:sk-ant-[A-Za-z0-9_-]{32,}|sk-proj-[A-Za-z0-9_-]{32,}|sk-[A-Za-z0-9_-]{20,}|ghp_[A-Za-z0-9_-]{36,}|github_pat_[A-Za-z0-9_-]{36,}|Bearer[ \t]+[A-Za-z0-9._~+/-]{8,}=*)",
            )?,
            aws: Regex::new(r"(^|[^A-Za-z0-9_])(?:AKIA|ASIA)[A-Z0-9]{16}")?,
            assignments: Regex::new(
                r#"(?im)(\b(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)\b(\\*["'])?[ \t]*[:=][ \t]*)("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.|'')*'|[^\s,;#{}\[\]\"']+)"#,
            )?,
            triple: Regex::new(
                r#"(?im)(\b(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)\b["']?[ \t]*[:=][ \t]*)("""|'{3})"#,
            )?,
            yaml_block: Regex::new(
                r#"(?im)^([ \t]*(?:-[ \t]+)?)(["']?(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)["']?[ \t]*:[ \t]*)([|>](?:[+-][1-9]?|[1-9][+-]?)?)[ \t]*(?:#[^\r\n]*)?(?:\r?\n|$)"#,
            )?,
        })
    }

    fn mask(&self, input: &str, text: Text) -> String {
        let multiline = if text == Text::Code {
            input.to_owned()
        } else {
            self.mask_multiline(input)
        };
        let input = multiline.as_str();
        let mut out = String::with_capacity(input.len());
        let mut rest = input;
        while let Some(caps) = self.pem.captures(rest) {
            let Some(header) = caps.get(0) else {
                break;
            };
            let Some(kind) = caps.get(1) else {
                break;
            };
            out.push_str(&rest[..header.start()]);
            out.push_str("[REDACTED_SECRET]");
            let end = format!("-----END {}-----", kind.as_str());
            let tail = &rest[header.end()..];
            rest = tail.find(&end).map_or("", |i| &tail[i + end.len()..]);
        }
        out.push_str(rest);
        let out = self.tokens.replace_all(&out, "${1}[REDACTED_SECRET]");
        let out = self.aws.replace_all(&out, |caps: &Captures<'_>| {
            let Some(whole) = caps.get(0) else {
                return String::new();
            };
            if out
                .as_bytes()
                .get(whole.end())
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
            {
                return whole.as_str().to_string();
            }
            let leading = caps.get(1).map_or("", |m| m.as_str());
            format!("{leading}[REDACTED_SECRET]")
        });
        if text == Text::Code {
            return out.into_owned();
        }
        self.mask_assignments(&out, text)
    }

    fn mask_assignments(&self, input: &str, text: Text) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        let mut search = 0;
        while let Some(caps) = self.assignments.captures_at(input, search) {
            let (Some(prefix), Some(matched)) = (caps.get(1), caps.get(3)) else {
                break;
            };
            let key_quote = caps.get(2).map_or("", |m| m.as_str());
            let value = matched.as_str();
            let start = matched.start();
            if text == Text::Literal && prefix.as_str().ends_with(':') && value.starts_with(':') {
                // Resume inside the path, which may itself end in a sensitive assignment.
                search = start + 1;
                continue;
            }
            out.push_str(&input[cursor..start]);
            cursor = matched.end();
            if value.starts_with('"') {
                out.push_str("\"[REDACTED_SECRET]\"");
            } else if value.starts_with('\'') {
                out.push_str("'[REDACTED_SECRET]'");
            } else {
                // An odd run of backslashes escapes the quote after it, so neither is the value.
                let escapes = value.len() - value.trim_end_matches('\\').len();
                // The run that closed the key delimits its value too, whatever its length.
                let escaped = input[cursor..].starts_with(['"', '\''])
                    && (escapes % 2 == 1 || input[start..=cursor] == *key_quote);
                if escaped && escapes == value.len() {
                    let opener = &input[start..=cursor];
                    let (length, closed) = escaped_value_end(opener, &input[cursor + 1..]);
                    out.push_str(opener);
                    out.push_str("[REDACTED_SECRET]");
                    cursor += 1 + length;
                    if closed {
                        out.push_str(opener);
                        cursor += opener.len();
                    }
                } else {
                    if escaped {
                        cursor -= escapes;
                    }
                    if prefix.as_str().trim_end().ends_with(':') {
                        let quote = if key_quote.starts_with('\\') {
                            key_quote
                        } else {
                            "\""
                        };
                        out.push_str(&format!("{quote}[REDACTED_SECRET]{quote}"));
                    } else {
                        out.push_str("[REDACTED_SECRET]");
                    }
                }
            }
            search = cursor;
        }
        out.push_str(&input[cursor..]);
        out
    }

    fn mask_multiline(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut rest = input;
        while let Some(caps) = self.triple.captures(rest) {
            let Some(header) = caps.get(0) else {
                break;
            };
            let delimiter = caps.get(2).map_or("", |m| m.as_str());
            out.push_str(&rest[..header.start()]);
            out.push_str(caps.get(1).map_or("", |m| m.as_str()));
            out.push_str("\"[REDACTED_SECRET]\"");
            let tail = &rest[header.end()..];
            rest = tail
                .char_indices()
                .find_map(|(i, _)| {
                    if !tail[i..].starts_with(delimiter) {
                        return None;
                    }
                    let escaped = delimiter == "\"\"\""
                        && tail[..i].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1;
                    let end = i + delimiter.len();
                    let extra = tail[end..]
                        .bytes()
                        .take_while(|&b| b == delimiter.as_bytes()[0])
                        .take(2)
                        .count();
                    (!escaped).then_some(&tail[end + extra..])
                })
                .unwrap_or("");
        }
        out.push_str(rest);
        let mut masked = String::with_capacity(out.len());
        let mut rest = out.as_str();
        while let Some(caps) = self.yaml_block.captures(rest) {
            let Some(header) = caps.get(0) else {
                break;
            };
            let indent = caps.get(1).map_or(0, |m| m.as_str().len());
            masked.push_str(&rest[..header.start()]);
            masked.push_str(caps.get(1).map_or("", |m| m.as_str()));
            masked.push_str(caps.get(2).map_or("", |m| m.as_str()));
            masked.push_str("\"[REDACTED_SECRET]\"");
            if header.as_str().ends_with('\n') {
                masked.push('\n');
            }
            let tail = &rest[header.end()..];
            let mut end = 0;
            for line in tail.split_inclusive('\n') {
                let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
                if !line.trim().is_empty() && leading <= indent {
                    break;
                }
                end += line.len();
            }
            rest = &tail[end..];
        }
        masked.push_str(rest);
        masked
    }

    /// Masks the contents of a source literal, leaving its delimiters in place.
    /// A lost delimiter would make the code after the literal read as literal text.
    fn mask_source_literal(&self, literal: &str) -> String {
        if serde_json::from_str::<String>(literal).is_ok() {
            return self.mask_literals(literal, 2, Text::Literal);
        }
        let triple = literal.len() >= 6 && ["\"\"\"", "'''"].iter().any(|q| literal.starts_with(q));
        let width = if triple { 3 } else { 1 };
        let (opening, rest) = literal.split_at(width);
        let (body, closing) = rest.split_at(rest.len() - width);
        let masked = if opening == "\"" {
            // Quotes added around a masked value would end this literal.
            self.mask(body, Text::Literal)
                .replace("\"[REDACTED_SECRET]\"", "[REDACTED_SECRET]")
        } else {
            self.mask(&self.mask_literals(body, 2, Text::Literal), Text::Literal)
        };
        format!("{opening}{masked}{closing}")
    }

    fn mask_literals(&self, input: &str, depth: usize, text: Text) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        for literal in self.strings.find_iter(input) {
            if literal.start() < cursor {
                continue;
            }
            out.push_str(&input[cursor..literal.start()]);
            cursor = literal.end();
            let Ok(value) = serde_json::from_str::<String>(literal.as_str()) else {
                out.push_str(literal.as_str());
                continue;
            };
            if matches!(
                value.to_ascii_lowercase().as_str(),
                "aws_secret_access_key"
                    | "aws_secret_key"
                    | "api_key"
                    | "apikey"
                    | "secret_key"
                    | "secret"
                    | "password"
                    | "auth_token"
                    | "access_token"
                    | "token"
                    | "private_key"
            ) {
                if let Some(value_tail) = input[literal.end()..].trim_start().strip_prefix(':') {
                    let value_tail = value_tail.trim_start();
                    let mut stream = serde_json::Deserializer::from_str(value_tail)
                        .into_iter::<serde_json::Value>();
                    if let Some(Ok(parsed)) = stream.next() {
                        if !parsed.is_object() && !parsed.is_array() {
                            let start = input.len() - value_tail.len();
                            out.push_str(literal.as_str());
                            out.push_str(&input[literal.end()..start]);
                            out.push_str("\"[REDACTED_SECRET]\"");
                            cursor = start + stream.byte_offset();
                            continue;
                        }
                    }
                }
            }
            let nested = if depth > 0 {
                self.mask_literals(&value, depth - 1, text)
            } else {
                value.clone()
            };
            let masked = self.mask(&nested, text);
            if masked == value {
                out.push_str(literal.as_str());
            } else {
                out.push_str(&serde_json::Value::String(masked).to_string());
            }
        }
        out.push_str(&input[cursor..]);
        out
    }
}

/// Masks supported provider tokens, PEM private keys, Bearer tokens and sensitive assignments.
/// Decodes valid JSON string literals for detection, rewriting only literals that change.
/// Unrelated whitespace and data stay intact; unsupported credential forms may remain.
pub fn redact_credentials(input: &str) -> Result<String, KedvioError> {
    redact(input, false)
}

/// Screens source literals and provider-token patterns while preserving bare expressions.
/// Unquoted assignments and type annotations are code, not configuration scalar values.
/// This remains a lexical pattern filter, not a parser or complete secret detector.
pub fn redact_source_credentials(input: &str) -> Result<String, KedvioError> {
    redact(input, true)
}

fn redact(input: &str, source: bool) -> Result<String, KedvioError> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    let rules = RULES
        .get_or_init(|| Rules::new().map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|e| KedvioError::Other(format!("Redactor initialization failed: {e}")))?;
    // Quoted configuration fragments remain data even when their enclosing file is source.
    let literals = if source {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        let mut search = 0;
        let mut previous_key: Option<(usize, bool)> = None;
        let mut unclosed = HashSet::new();
        while let Some(matched) = rules.source_literals.find_at(input, search) {
            out.push_str(&input[cursor..matched.start()]);
            cursor = matched.start();
            if is_lifetime(input, matched.start()) {
                search = matched.start() + 1;
                continue;
            }
            let literal = matched.as_str();
            let follows_key = previous_key.is_some_and(|(end, sensitive)| {
                sensitive && input[end..matched.start()].trim() == ":"
            });
            if let Some(hashes) = literal.strip_suffix('"').filter(|h| h.starts_with('#')) {
                // Only a sensitive value is read as a raw string: `#"` can also open a comment.
                let body = &input[matched.end()..];
                let swift = !out.ends_with(['r', 'R']);
                let quotes = if swift && body.starts_with("\"\"") {
                    "\"\"\""
                } else {
                    "\""
                };
                let closing = format!("{quotes}{hashes}");
                if (follows_key || sensitive_assignment(&out)) && !unclosed.contains(&closing) {
                    if let Some(end) = body.find(&closing) {
                        out.push_str(&format!("{hashes}\"[REDACTED_SECRET]\"{hashes}"));
                        cursor = matched.end() + end + closing.len();
                        search = cursor;
                        previous_key = None;
                        continue;
                    }
                    unclosed.insert(closing);
                }
                search = matched.end() - 1;
                continue;
            }
            let decoded_key = serde_json::from_str::<String>(literal).ok();
            let sensitive = decoded_key.as_deref().is_some_and(sensitive_key)
                || (literal.starts_with('\'')
                    && literal.ends_with('\'')
                    && sensitive_key(&literal[1..literal.len() - 1]));
            previous_key = Some((matched.end(), sensitive));
            if sensitive {
                if let Some(tail) = input[matched.end()..].trim_start().strip_prefix(':') {
                    let tail = tail.trim_start();
                    let mut stream =
                        serde_json::Deserializer::from_str(tail).into_iter::<serde_json::Value>();
                    if let Some(Ok(value)) = stream.next() {
                        let end = stream.byte_offset();
                        let boundary = tail.as_bytes().get(end).is_none_or(|byte| {
                            byte.is_ascii_whitespace() || b",};]".contains(byte)
                        });
                        if boundary && !value.is_object() && !value.is_array() {
                            let start = input.len() - tail.len();
                            out.push_str(literal);
                            out.push_str(&input[matched.end()..start]);
                            out.push_str("\"[REDACTED_SECRET]\"");
                            cursor = start + end;
                            search = cursor;
                            previous_key = None;
                            continue;
                        }
                    }
                }
            }
            if follows_key || sensitive_assignment(&out) {
                let delimiter = literal.chars().next().unwrap_or('"');
                out.push_str(&format!("{delimiter}[REDACTED_SECRET]{delimiter}"));
            } else {
                out.push_str(&rules.mask_source_literal(literal));
            }
            cursor = matched.end();
            search = cursor;
        }
        out.push_str(&input[cursor..]);
        out
    } else {
        input.to_owned()
    };
    Ok(if source {
        rules.mask(&literals, Text::Code)
    } else {
        let decoded = rules.mask_literals(&literals, 2, Text::Configuration);
        rules.mask(&decoded, Text::Configuration)
    })
}
