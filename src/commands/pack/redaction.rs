//! Bounded pattern masking; this is not a general-purpose secret detector.
mod expression;
mod names;

use crate::core::error::KedvioError;
use expression::{Values, may_be_credential};
use names::{STEM, sensitive_key};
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
    basic: Regex,
    netrc: Regex,
    address: Regex,
    assignments: Regex,
    value: Regex,
    triple: Regex,
    yaml_block: Regex,
    next_line: Regex,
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

/// How far a call that continues past the scalar `value` is followed.
const CALL_WINDOW: usize = 1024;

/// Length of the call that starts `text`, or zero when `value` does not leave one open.
/// Cutting a call at its first quote or comma would keep the arguments that follow.
/// A password may also contain a parenthesis, so a line ends the value unless it plainly
/// continues, and always does so when `one_line` is set.
fn call_length(text: &str, value: &str, one_line: bool) -> usize {
    if value.starts_with(['"', '\'']) || value.matches('(').count() <= value.matches(')').count() {
        return 0;
    }
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut previous = b' ';
    for (index, byte) in text.bytes().enumerate().take(CALL_WINDOW) {
        match (quote, byte) {
            (_, b'\n') => {
                let continues = matches!(previous, b'(' | b')' | b',' | b'[' | b'{')
                    || text[index..].trim_start().starts_with([')', '.']);
                if one_line || quote.is_some() || !continues {
                    return 0;
                }
                escaped = false;
            }
            _ if escaped => escaped = false,
            (_, b'\\') => escaped = true,
            (Some(open), _) if byte == open => quote = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => quote = Some(byte),
            (None, b'(') => depth += 1,
            (None, b')') if depth == 1 => return index + 1,
            (None, b')') => depth = depth.saturating_sub(1),
            _ => {}
        }
        if !byte.is_ascii_whitespace() {
            previous = byte;
        }
    }
    0
}

/// Length of the string that starts `text` when `value` is only its prefix, such as `@` or
/// `b`, or zero. Languages without source handling are read as configuration.
fn prefixed_string_length(text: &str, value: &str) -> usize {
    let prefix = value.to_ascii_lowercase();
    if !matches!(
        prefix.as_str(),
        "@" | "$"
            | "$@"
            | "@$"
            | "b"
            | "c"
            | "e"
            | "f"
            | "l"
            | "n"
            | "r"
            | "u"
            | "u8"
            | "br"
            | "rb"
    ) {
        return 0;
    }
    let Some(quote) = text[value.len()..]
        .bytes()
        .next()
        .filter(|b| b"\"'".contains(b))
    else {
        return 0;
    };
    // Only a verbatim string keeps backslashes; doubling the quote escapes it in any of them.
    let verbatim = prefix.contains('@');
    let bytes = text.as_bytes();
    let mut index = value.len() + 1;
    while let Some(&byte) = bytes.get(index) {
        match byte {
            b'\r' | b'\n' => return 0,
            b'\\' if !verbatim => index += 1,
            _ if byte == quote => {
                if bytes.get(index + 1) != Some(&quote) {
                    return index + 1;
                }
                index += 1;
            }
            _ => {}
        }
        index += 1;
    }
    0
}

/// Finds the brace that closes a `${` before `body`.
fn closing_brace(body: &str) -> Option<usize> {
    let mut depth = 1usize;
    body.bytes().position(|byte| {
        match byte {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// Length of a bare value that contains `${...}`, and whether it is only references.
/// `${NAME}` and `${{ secrets.NAME }}` name a credential; `${NAME:-value}` may hold one.
fn reference_length(text: &str) -> Option<(usize, bool)> {
    let line = text.split(['\r', '\n']).next().unwrap_or("");
    let mut index = 0;
    let mut only_references = true;
    while index < line.len() {
        let rest = &line[index..];
        if let Some(body) = rest.strip_prefix("${") {
            let Some(length) = closing_brace(body) else {
                // What follows an unclosed reference may still be its default.
                return Some((line.len(), false));
            };
            only_references &= names_only(&body[..length]);
            index += length + 3;
        } else if index > 0 && only_references && rest.starts_with('@') {
            // `x-access-token:${TOKEN}@host` continues with the host of a URL.
            break;
        } else {
            let length = rest
                .find(|ch: char| ch.is_whitespace() || ",;#{}[]\"'".contains(ch))
                .unwrap_or(rest.len());
            // Leave the `$` of a following reference to the next step.
            let length = rest[..length].find("${").unwrap_or(length);
            let dollar = rest[..length].ends_with('$') && rest[length..].starts_with('{');
            let length = length - usize::from(dollar);
            if length == 0 {
                break;
            }
            only_references = false;
            index += length;
        }
    }
    Some((index, only_references))
}

/// Whether a value only names credentials held elsewhere, such as `${NAME}` or `$NAME`.
/// A password can start with `$` too, so the short form counts only in capitals.
fn is_reference(value: &str) -> bool {
    if let Some(name) = value.strip_prefix('$') {
        if name.starts_with(|ch: char| ch.is_ascii_uppercase() || ch == '_')
            && name
                .chars()
                .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
        {
            return true;
        }
    }
    value.starts_with("${") && reference_length(value) == Some((value.len(), true))
}

/// Whether `tail` is the rest of a format placeholder such as `{name:?}` or `{name:>8}`.
fn is_format_spec(tail: &str) -> bool {
    tail.split_once('}').is_some_and(|(spec, _)| {
        spec.len() <= 8
            && spec.starts_with(['?', '#', '.', '<', '>', '^', '+'])
            && spec
                .chars()
                .all(|ch| ch.is_ascii_digit() || "?#.<>^+-".contains(ch))
    })
}

/// Whether the inside of `${...}` holds names without a default value.
fn names_only(body: &str) -> bool {
    let name = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.');
    if let Some(expression) = body.strip_prefix('{').and_then(|b| b.strip_suffix('}')) {
        return expression
            .chars()
            .all(|ch| name(ch) || matches!(ch, ' ' | '-' | '|' | '&'));
    }
    let body = body.strip_prefix("env:").unwrap_or(body);
    let rest = body.trim_start_matches(name);
    if rest.len() == body.len() {
        return false;
    }
    let default = rest.strip_prefix(":-").or_else(|| rest.strip_prefix('-'));
    // `${NAME:?message}` stops when the name is missing.
    rest.is_empty()
        || rest.starts_with('?')
        || rest.starts_with(":?")
        || default.is_some_and(|value| value.is_empty() || is_reference(value))
}

/// Whether the text between `user:` and `@` in an address is a password, not a placeholder
/// for one, a port or an image tag.
fn address_password(password: &str, host: &str) -> bool {
    if password == "[REDACTED_SECRET]"
        || is_reference(password)
        || host.starts_with("sha256:")
        || host.starts_with("sha512:")
    {
        return false;
    }
    // `http://host:8080?mail=a@b` has a port.
    let after_digits = password.trim_start_matches(|ch: char| ch.is_ascii_digit());
    if after_digits.len() < password.len()
        && after_digits.starts_with(['?', '#', ',', ';', ')', ']', '&', '|'])
    {
        return false;
    }
    if matches!(password, "%s" | "%v" | "%d") {
        return false;
    }
    let body = password
        .strip_prefix('$')
        .unwrap_or(password)
        .strip_prefix('{')
        .and_then(|body| body.strip_suffix('}'));
    let Some(body) = body.filter(|body| !body.contains("${")) else {
        return true;
    };
    if names_only(body) {
        return false;
    }
    // Interpolated code, such as `{pw}`, `{}`, `{pw!r}` or `${encode(pw)}`, is no default.
    let rest = body.trim_start_matches(|ch: char| ch.is_ascii_alphanumeric() || "_.".contains(ch));
    !(rest.is_empty() || rest.starts_with(['(', '[', '!']))
}

/// Extends the part of a name found by its stem back to the start of the name.
fn whole_name(input: &str, start: usize, end: usize) -> &str {
    let before = input[..start]
        .trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'));
    &input[before.len()..end]
}

/// Whether a literal directly after `prefix` is the value of a sensitive name.
fn sensitive_assignment(prefix: &str) -> bool {
    let prefix = strip_literal_prefix(window(prefix)).trim_end_matches([' ', '\t']);
    if let Some(key) = prefix.strip_suffix(':') {
        return sensitive_key(trailing_name(key).1);
    }
    let Some(key) = prefix.strip_suffix('=') else {
        return false;
    };
    let target = ["||", "&&", "??", "+"]
        .iter()
        .find_map(|operator| key.strip_suffix(operator))
        .unwrap_or(key);
    sensitive_key(trailing_name(target).1) || sensitive_annotation(key)
}

/// The end of `text` in which a declaration is looked for.
fn window(text: &str) -> &str {
    let mut start = text.len().saturating_sub(DECLARATION_WINDOW);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// Drops a byte, C or raw string marker that belongs to the literal, such as `r` or `br`.
fn strip_literal_prefix(text: &str) -> &str {
    let rest = text.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || ch == '_');
    let marker = text[rest.len()..].to_ascii_lowercase();
    if matches!(
        marker.as_str(),
        "r" | "b" | "br" | "rb" | "c" | "cr" | "f" | "fr" | "rf" | "u"
    ) {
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
    // `client-secret` is one name in configuration; code never assigns to a subtraction.
    let rest =
        text.trim_end_matches(|ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'));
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
    sensitive_key(name) && annotation_allows(before)
}

/// Whether the text before `name:` leaves the colon to declare the name.
fn annotation_allows(before: &str) -> bool {
    // `.password:` is a case pattern, `? token :` a conditional and `|token: T|` a closure.
    // `-> Token:` ends a Python signature.
    let preceding = before.trim_end();
    if preceding.ends_with(['.', '?', '|']) || preceding.ends_with("->") {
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
                r"(^|[^A-Za-z0-9_-])(?:sk-ant-[A-Za-z0-9_-]{32,}|sk-proj-[A-Za-z0-9_-]{32,}|sk-[A-Za-z0-9_-]{20,}|gh[pousr]_[A-Za-z0-9_-]{36,}|github_pat_[A-Za-z0-9_-]{36,}|xox[abeoprs]-[A-Za-z0-9-]{10,}|AIza[A-Za-z0-9_-]{35}|glpat-[A-Za-z0-9_-]{20,}|npm_[A-Za-z0-9]{36}|[rs]k_live_[A-Za-z0-9]{16,}|Bearer[ \t]+[A-Za-z0-9._~+/-]{8,}=*)",
            )?,
            aws: Regex::new(r"(^|[^A-Za-z0-9_])(?:AKIA|ASIA)[A-Z0-9]{16}")?,
            basic: Regex::new(
                r"(?i)(authorization[^a-z0-9\r\n]{1,8}basic[ \t]+)[a-z0-9+/_-]{4,}={0,2}",
            )?,
            netrc: Regex::new(
                r#"\b((?:machine\s+\S+\s+(?:(?:login|account)\s+\S+\s+)*|default\s+(?:(?:login|account)\s+\S+\s+)+)password\s+)(?:"(?:[^"\\\r\n]|\\.)*"|\S+)"#,
            )?,
            // The user, then the password up to the last `@` before a path.
            address: Regex::new(
                r#"://((?:\$?\{[^}\s]*\}|[^\s/:@"'<>`\\{}])*):((?:\$?\{[^}\r\n"']*\}|[^\s/@"'<>`\\])+(?:@(?:\$?\{[^}\r\n"']*\}|[^\s/@"'<>`\\,])+)*)@"#,
            )?,
            assignments: Regex::new(&format!(
                r#"(?i)(?P<name>{STEM}[a-z0-9_-]*)(?P<quote>\\*["'])?[ \t]*(?::=|=>|[:=])[ \t]*"#,
            ))?,
            value: Regex::new(
                r#"\A(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.|'')*'|[^\s,;#{}\[\]\"']+)"#,
            )?,
            triple: Regex::new(&format!(
                r#"(?im)((?P<name>{STEM}[a-z0-9_-]*)["']?[ \t]*[:=][ \t]*)(?P<quote>"""|''')"#,
            ))?,
            yaml_block: Regex::new(&format!(
                r#"(?im)^([ \t]*(?:-[ \t]+)?)(["']?(?P<name>[a-z0-9_.-]*{STEM}[a-z0-9_-]*)["']?[ \t]*:[ \t]*)([|>](?:[+-][1-9]?|[1-9][+-]?)?)[ \t]*(?:#[^\r\n]*)?(?:\r?\n|$)"#,
            ))?,
            next_line: Regex::new(&format!(
                r##"(?im)^([ \t]*(?:-[ \t]+)?)(["']?(?P<name>[a-z0-9_.-]*{STEM}[a-z0-9_-]*)["']?[ \t]*[:=][ \t]*(?:#[^\r\n]*)?\r?\n)(?P<indent>[ \t]+)(?P<value>"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.|'')*'|[^\s"'{{}}\[\]()#,;&*!|>%@`\\-][^\s"'{{}}\[\]()#,;\\]*)([,;]?[ \t]*(?:#[^\r\n]*)?\r?)$"##,
            ))?,
        })
    }

    fn mask(&self, input: &str, text: Text) -> String {
        let multiline = if text == Text::Code {
            input.to_owned()
        } else {
            self.mask_next_line(&self.mask_multiline(input))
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
        let out = self.basic.replace_all(&out, "${1}[REDACTED_SECRET]");
        let out = self.netrc.replace_all(&out, "${1}[REDACTED_SECRET]");
        let out = self.mask_addresses(&out);
        if text == Text::Code {
            return out;
        }
        self.mask_assignments(&out, text)
    }

    /// Masks the password of `scheme://user:password@host`, whatever name the address has.
    fn mask_addresses(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        for caps in self.address.captures_iter(input) {
            let (Some(whole), Some(password)) = (caps.get(0), caps.get(2)) else {
                break;
            };
            let has_scheme = input[..whole.start()]
                .ends_with(|ch: char| ch.is_ascii_alphanumeric() || "+-.".contains(ch));
            if has_scheme && address_password(password.as_str(), &input[whole.end()..]) {
                out.push_str(&input[cursor..password.start()]);
                out.push_str("[REDACTED_SECRET]");
                cursor = password.end();
            }
        }
        out.push_str(&input[cursor..]);
        out
    }

    fn mask_assignments(&self, input: &str, text: Text) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        let mut search = 0;
        while let Some(caps) = self.assignments.captures_at(input, search) {
            let (Some(prefix), Some(name)) = (caps.get(0), caps.name("name")) else {
                break;
            };
            let key_quote = caps.name("quote").map_or("", |m| m.as_str());
            let start = prefix.end();
            search = start;
            // Reading a value only after its name keeps a line of other names linear.
            let whole = whole_name(input, name.start(), name.end());
            if !sensitive_key(whole) {
                continue;
            }
            let tail = &input[start..];
            let path = prefix.as_str().ends_with(':')
                && tail.strip_prefix(':').is_some_and(|item| {
                    text == Text::Literal
                        || item.starts_with(|ch: char| {
                            ch.is_ascii_alphabetic() || matches!(ch, '_' | '{' | '<' | '*')
                        })
                });
            // `==` compares, and so does not give the name a value.
            let compares = prefix.as_str().ends_with('=')
                && tail.trim_start_matches('=').starts_with([' ', '\t'])
                && tail.starts_with('=');
            if path || compares {
                // Resume inside the path, which may itself end in a sensitive assignment.
                search += 1;
                continue;
            }
            let Some(value) = self.value.find(tail).map(|matched| matched.as_str()) else {
                continue;
            };
            let quoted = value.strip_prefix('"').and_then(|v| v.strip_suffix('"'));
            if is_reference(quoted.unwrap_or(value)) {
                search = start + value.len();
                continue;
            }
            let before = &input[..name.start() + name.len() - whole.len()];
            if before.ends_with('{') && prefix.as_str().ends_with(':') {
                if is_format_spec(tail) {
                    continue;
                }
                // `${NAME:-value}` may hold a default; the other operators hold none.
                if before.ends_with("${") && value.starts_with(['?', '+', '-']) {
                    let line = input[before.len()..].split('\n').next().unwrap_or("");
                    let end = closing_brace(line).unwrap_or(line.len());
                    let kept = !value.starts_with('-')
                        || names_only(&line[..end])
                        || line[..end].ends_with(":-[REDACTED_SECRET]");
                    if !kept {
                        out.push_str(&input[cursor..=start]);
                        out.push_str("[REDACTED_SECRET]");
                        cursor = before.len() + end;
                        search = cursor;
                    }
                    continue;
                }
            }
            let reference = (value.ends_with('$') && tail[value.len()..].starts_with('{'))
                .then(|| reference_length(tail))
                .flatten();
            if let Some((length, true)) = reference {
                search = start + length;
                continue;
            }
            out.push_str(&input[cursor..start]);
            // `NAME=value` without spaces is an environment file, whose values end with the line.
            let one_line = prefix.as_str().ends_with('=')
                && !prefix.as_str().trim_end_matches('=').ends_with([' ', '\t']);
            cursor = start
                + value
                    .len()
                    .max(call_length(tail, value, one_line))
                    .max(prefixed_string_length(tail, value))
                    .max(reference.map_or(0, |(length, _)| length));
            if value.starts_with('"') {
                out.push_str("\"[REDACTED_SECRET]\"");
            } else if value.starts_with('\'') {
                out.push_str("'[REDACTED_SECRET]'");
            } else {
                // An odd run of backslashes escapes the quote after it, so neither is the value.
                let value = &input[start..cursor];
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
        let mut cursor = 0;
        let mut search = 0;
        while let Some(caps) = self.triple.captures_at(input, search) {
            let (Some(name), Some(quote)) = (caps.name("name"), caps.name("quote")) else {
                break;
            };
            search = quote.end();
            if !sensitive_key(whole_name(input, name.start(), name.end())) {
                continue;
            }
            out.push_str(&input[cursor..quote.start()]);
            out.push_str("\"[REDACTED_SECRET]\"");
            let delimiter = quote.as_str();
            let tail = &input[quote.end()..];
            cursor = tail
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
                    (!escaped).then_some(quote.end() + end + extra)
                })
                .unwrap_or(input.len());
            search = cursor;
        }
        out.push_str(&input[cursor..]);
        let mut masked = String::with_capacity(out.len());
        let mut cursor = 0;
        let mut search = 0;
        while let Some(caps) = self.yaml_block.captures_at(&out, search) {
            let (Some(header), Some(name), Some(key)) =
                (caps.get(0), caps.name("name"), caps.get(2))
            else {
                break;
            };
            search = header.end();
            if !sensitive_key(name.as_str()) {
                if search == out.len() {
                    break;
                }
                continue;
            }
            let indent = caps.get(1).map_or(0, |m| m.as_str().len());
            masked.push_str(&out[cursor..key.end()]);
            masked.push_str("\"[REDACTED_SECRET]\"");
            if header.as_str().ends_with('\n') {
                masked.push('\n');
            }
            cursor = header.end();
            for line in out[header.end()..].split_inclusive('\n') {
                let leading = line.len() - line.trim_start_matches([' ', '\t']).len();
                if !line.trim().is_empty() && leading <= indent {
                    break;
                }
                cursor += line.len();
            }
            search = cursor;
        }
        masked.push_str(&out[cursor..]);
        masked
    }

    /// Masks quoted parts of a value that masking the scalar after the name leaves behind.
    fn mask_values(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        // Arrays are structure in configuration, so their elements stay.
        let mut values = Values::new(input, false);
        for matched in self.source_literals.find_iter(input) {
            let literal = matched.as_str();
            if literal.starts_with('#') {
                continue;
            }
            // Backticks quote code and fences in documents.
            let in_value = values.reaches(matched.start(), matched.end())
                && !literal.starts_with('`')
                && may_be_credential(literal)
                && !(literal.starts_with('"') && is_reference(literal.trim_matches('"')));
            let name = &literal[1..literal.len() - 1];
            values.literal(matched.start(), matched.end(), sensitive_key(name));
            if in_value {
                let delimiter = &literal[..1];
                out.push_str(&input[cursor..matched.start()]);
                out.push_str(&format!("{delimiter}[REDACTED_SECRET]{delimiter}"));
                cursor = matched.end();
            }
        }
        out.push_str(&input[cursor..]);
        out
    }

    /// Masks a scalar on the line after its name, when it is indented below that name.
    fn mask_next_line(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let mut cursor = 0;
        while let Some(caps) = self.next_line.captures_at(input, cursor) {
            let (Some(indent), Some(name), Some(value_indent), Some(value)) = (
                caps.get(1),
                caps.name("name"),
                caps.name("indent"),
                caps.name("value"),
            ) else {
                break;
            };
            let scalar = value.as_str();
            let nested = scalar.ends_with(':')
                || scalar.split_once('=').is_some_and(|(name, rest)| {
                    !rest.trim_start_matches('=').is_empty()
                        && name
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                });
            if value_indent.len() <= indent.len() || nested || !sensitive_key(name.as_str()) {
                // The line may itself name a value on the line after it.
                out.push_str(&input[cursor..value_indent.start()]);
                cursor = value_indent.start();
                continue;
            }
            out.push_str(&input[cursor..value.start()]);
            out.push_str(if scalar.starts_with('\'') {
                "'[REDACTED_SECRET]'"
            } else {
                "\"[REDACTED_SECRET]\""
            });
            cursor = value.end();
        }
        out.push_str(&input[cursor..]);
        out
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
            if sensitive_key(&value) {
                if let Some(value_tail) = input[literal.end()..].trim_start().strip_prefix(':') {
                    let value_tail = value_tail.trim_start();
                    let mut stream = serde_json::Deserializer::from_str(value_tail)
                        .into_iter::<serde_json::Value>();
                    if let Some(Ok(parsed)) = stream.next() {
                        let reference = parsed.as_str().is_some_and(is_reference);
                        if !parsed.is_object() && !parsed.is_array() && !reference {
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
        let mut values = Values::new(input, true);
        while let Some(matched) = rules.source_literals.find_at(input, search) {
            out.push_str(&input[cursor..matched.start()]);
            cursor = matched.start();
            if is_lifetime(input, matched.start()) {
                search = matched.start() + 1;
                continue;
            }
            let literal = matched.as_str();
            let in_value =
                values.reaches(matched.start(), matched.end()) && may_be_credential(literal);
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
                if (in_value || follows_key || sensitive_assignment(&out))
                    && !unclosed.contains(&closing)
                {
                    if let Some(end) = body.find(&closing) {
                        out.push_str(&format!("{hashes}\"[REDACTED_SECRET]\"{hashes}"));
                        cursor = matched.end() + end + closing.len();
                        search = cursor;
                        previous_key = None;
                        values.literal(matched.start(), cursor, false);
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
                            values.masked_scalar(cursor);
                            continue;
                        }
                    }
                }
            }
            values.literal(matched.start(), matched.end(), sensitive);
            if in_value || follows_key || sensitive_assignment(&out) {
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
        rules.mask_values(&rules.mask(&decoded, Text::Configuration))
    })
}
