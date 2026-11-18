//! Bounded pattern masking; this is not a general-purpose secret detector.
use crate::core::error::KedvioError;
use regex::{Captures, Regex};
use std::sync::OnceLock;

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

fn sensitive_assignment(prefix: &str) -> bool {
    let prefix = prefix.trim_end_matches([' ', '\t']);
    let Some(delimiter) = prefix.as_bytes().last() else {
        return false;
    };
    if !matches!(delimiter, b':' | b'=') {
        return false;
    }
    let prefix = prefix[..prefix.len() - 1].trim_end_matches([' ', '\t']);
    let prefix = prefix
        .strip_suffix('"')
        .or_else(|| prefix.strip_suffix('\''))
        .unwrap_or(prefix);
    let key = prefix
        .rsplit(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()
        .unwrap_or("");
    sensitive_key(key)
}

impl Rules {
    fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            strings: Regex::new(r#""(?:[^"\\]|\\.)*""#)?,
            source_literals: Regex::new(
                r####"(?s:""".*?"""|'''.*?''')|"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'|`(?:[^`\\]|\\.)*`"####,
            )?,
            pem: Regex::new(r"-----BEGIN ([A-Z ]*PRIVATE KEY)-----")?,
            tokens: Regex::new(
                r"(^|[^A-Za-z0-9_-])(?:sk-ant-[A-Za-z0-9_-]{32,}|sk-proj-[A-Za-z0-9_-]{32,}|sk-[A-Za-z0-9_-]{20,}|ghp_[A-Za-z0-9_-]{36,}|github_pat_[A-Za-z0-9_-]{36,}|Bearer[ \t]+[A-Za-z0-9._~+/-]{8,}=*)",
            )?,
            aws: Regex::new(r"(^|[^A-Za-z0-9_])(?:AKIA|ASIA)[A-Z0-9]{16}")?,
            assignments: Regex::new(
                r#"(?im)(\b(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)\b["']?[ \t]*[:=][ \t]*)("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.|'')*'|[^\s,;#{}\[\]\"']+)"#,
            )?,
            triple: Regex::new(
                r#"(?im)(\b(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)\b["']?[ \t]*[:=][ \t]*)("""|'{3})"#,
            )?,
            yaml_block: Regex::new(
                r#"(?im)^([ \t]*(?:-[ \t]+)?)(["']?(?:aws_secret_access_key|aws_secret_key|api_key|apikey|secret_key|secret|password|auth_token|access_token|token|private_key)["']?[ \t]*:[ \t]*)([|>](?:[+-][1-9]?|[1-9][+-]?)?)[ \t]*(?:#[^\r\n]*)?(?:\r?\n|$)"#,
            )?,
        })
    }

    fn mask(&self, input: &str, source: bool) -> String {
        let multiline = if source {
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
        if source {
            return out.into_owned();
        }
        self.assignments
            .replace_all(&out, |caps: &Captures<'_>| {
                let prefix = caps.get(1).map_or("", |m| m.as_str());
                let value = caps.get(2).map_or("", |m| m.as_str());
                if value.starts_with("[REDACTED_SECRET") {
                    return format!("{prefix}{value}");
                }
                if prefix.trim_end().ends_with(':')
                    && !value.starts_with('"')
                    && !value.starts_with('\'')
                {
                    return format!("{prefix}\"[REDACTED_SECRET]\"");
                }
                if value.starts_with('"') {
                    format!("{prefix}\"[REDACTED_SECRET]\"")
                } else if value.starts_with('\'') {
                    format!("{prefix}'[REDACTED_SECRET]'")
                } else {
                    format!("{prefix}[REDACTED_SECRET]")
                }
            })
            .into_owned()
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
            masked.push_str("\"[REDACTED_SECRET]\"\n");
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

    fn mask_literals(&self, input: &str, depth: usize) -> String {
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
                self.mask_literals(&value, depth - 1)
            } else {
                value.clone()
            };
            let masked = self.mask(&nested, false);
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
        let mut previous_key: Option<(usize, bool)> = None;
        for matched in rules.source_literals.find_iter(input) {
            if matched.start() < cursor {
                continue;
            }
            out.push_str(&input[cursor..matched.start()]);
            let literal = matched.as_str();
            let follows_key = previous_key.is_some_and(|(end, sensitive)| {
                sensitive && input[end..matched.start()].trim() == ":"
            });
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
                            previous_key = None;
                            continue;
                        }
                    }
                }
            }
            if follows_key || sensitive_assignment(&input[..matched.start()]) {
                let delimiter = literal.chars().next().unwrap_or('"');
                out.push_str(&format!("{delimiter}[REDACTED_SECRET]{delimiter}"));
            } else {
                out.push_str(&rules.mask(&rules.mask_literals(literal, 2), false));
            }
            cursor = matched.end();
        }
        out.push_str(&input[cursor..]);
        out
    } else {
        input.to_owned()
    };
    let decoded = if source {
        literals
    } else {
        rules.mask_literals(&literals, 2)
    };
    Ok(rules.mask(&decoded, source))
}
