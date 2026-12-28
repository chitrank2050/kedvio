//! Literal-aware scanning for brace-delimited languages.
//!
//! Outline spans are found by matching braces line by line. A brace inside a string, a character
//! literal or a comment is not structure, so the scanner reports only the delimiters that appear in
//! code. Its state carries across lines, so multi-line strings and block comments are handled.

/// Lexical rules that differ between the brace-delimited languages outline understands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    /// Rust: `'x'` character literals (and lifetimes), `r#"…"#` raw strings, nested block comments.
    Rust,
    /// Swift: `\(…)` interpolation, `"""` multi-line and `#"…"#` raw strings, nested block comments.
    Swift,
    /// TypeScript and JavaScript: `'…'`, `"…"` and template strings with `${…}` interpolation.
    Script,
}

#[derive(Debug, Clone, Copy)]
enum Context {
    /// Code inside an interpolation; it ends at the closing delimiter at depth zero.
    Interpolation { depth: usize, closer: char },
    /// A string literal: its quote, whether it is a `"""` block, raw hashes, and whether escapes apply.
    Text {
        quote: char,
        triple: bool,
        hashes: usize,
        raw: bool,
    },
    /// A block comment, with nesting depth.
    Comment(usize),
}

/// Scanner state for one file; feed it lines in order.
#[derive(Debug)]
pub(super) struct Scanner {
    dialect: Dialect,
    stack: Vec<Context>,
    /// A slash on this line looked like a regular expression but had no end, so none is sought again.
    regex_unclosed: bool,
}

impl Scanner {
    pub(super) fn new(dialect: Dialect) -> Self {
        Self {
            dialect,
            stack: Vec::new(),
            regex_unclosed: false,
        }
    }

    /// Returns the byte offset and character of each code delimiter (`{ } ( ) [ ] ;`) on `line`.
    pub(super) fn delimiters(&mut self, line: &str) -> Vec<(usize, char)> {
        let chars: Vec<(usize, char)> = line.char_indices().collect();
        let at = |i: usize| chars.get(i).map(|&(_, c)| c);
        let mut found = Vec::new();
        self.regex_unclosed = false;
        let mut i = 0;
        while i < chars.len() {
            let (offset, c) = chars[i];
            match self.stack.last().copied() {
                Some(Context::Comment(depth)) => {
                    if c == '*' && at(i + 1) == Some('/') {
                        self.stack.pop();
                        if depth > 1 {
                            self.stack.push(Context::Comment(depth - 1));
                        }
                        i += 2;
                    } else if c == '/' && at(i + 1) == Some('*') {
                        self.stack.pop();
                        self.stack.push(Context::Comment(depth + 1));
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                Some(Context::Text {
                    quote,
                    triple,
                    hashes,
                    raw,
                }) => {
                    if c == '\\' && !raw {
                        let interpolates = match self.dialect {
                            Dialect::Swift => hashes == 0 && at(i + 1) == Some('('),
                            _ => false,
                        };
                        if interpolates {
                            self.stack.push(Context::Interpolation {
                                depth: 0,
                                closer: ')',
                            });
                        }
                        i += 2;
                    } else if c == '$'
                        && quote == '`'
                        && self.dialect == Dialect::Script
                        && at(i + 1) == Some('{')
                    {
                        self.stack.push(Context::Interpolation {
                            depth: 0,
                            closer: '}',
                        });
                        i += 2;
                    } else if c == quote
                        && (!triple || (at(i + 1) == Some(quote) && at(i + 2) == Some(quote)))
                    {
                        let after = i + if triple { 3 } else { 1 };
                        if (after..after + hashes).all(|k| at(k) == Some('#')) {
                            self.stack.pop();
                            i = after + hashes;
                        } else {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                }
                code => {
                    // Code: either the file's top level or the inside of an interpolation.
                    // The `//` of `http://…` in JSX text is not a comment.
                    let is_address =
                        self.dialect == Dialect::Script && i > 0 && at(i - 1) == Some(':');
                    if c == '/' && at(i + 1) == Some('/') && !is_address {
                        break;
                    }
                    if c == '/' && at(i + 1) == Some('*') {
                        self.stack.push(Context::Comment(1));
                        i += 2;
                        continue;
                    }
                    if let Some(skip) = self.open_text(&chars, i) {
                        i += skip;
                        continue;
                    }
                    if let Some(Context::Interpolation { depth, closer }) = code {
                        let opener = if closer == ')' { '(' } else { '{' };
                        if c == opener {
                            self.set_depth(depth + 1);
                        } else if c == closer {
                            if depth == 0 {
                                self.stack.pop();
                                i += 1;
                                continue;
                            }
                            self.set_depth(depth - 1);
                        }
                    }
                    if matches!(c, '{' | '}' | '(' | ')' | '[' | ']' | ';') {
                        found.push((offset, c));
                    }
                    i += 1;
                }
            }
        }
        // Ordinary quoted strings do not continue past the line in Script; recover from an unclosed one.
        if self.dialect == Dialect::Script {
            if let Some(Context::Text { quote, .. }) = self.stack.last() {
                if *quote != '`' {
                    self.stack.pop();
                }
            }
        }
        found
    }

    /// Whether the last line ended inside a string, an interpolation or a comment.
    pub(super) fn in_literal(&self) -> bool {
        !self.stack.is_empty()
    }

    fn set_depth(&mut self, depth: usize) {
        if let Some(Context::Interpolation { depth: d, .. }) = self.stack.last_mut() {
            *d = depth;
        }
    }

    /// Opens a string or skips a character literal starting at `i`; returns how many chars to skip.
    fn open_text(&mut self, chars: &[(usize, char)], i: usize) -> Option<usize> {
        let at = |k: usize| chars.get(k).map(|&(_, c)| c);
        let c = chars[i].1;
        let follows_word = i > 0 && (chars[i - 1].1.is_alphanumeric() || chars[i - 1].1 == '_');
        match self.dialect {
            Dialect::Rust => {
                if c == '\'' {
                    // A character literal is 'x' or '\…'; anything else is a lifetime or label.
                    if at(i + 1) == Some('\\') {
                        let close =
                            (i + 2..chars.len().min(i + 12)).find(|&k| at(k) == Some('\''))?;
                        return Some(close + 1 - i);
                    }
                    if at(i + 2) == Some('\'') {
                        return Some(3);
                    }
                    return None;
                }
                if c == 'r' && !follows_word {
                    let hashes = (i + 1..chars.len())
                        .take_while(|&k| at(k) == Some('#'))
                        .count();
                    if at(i + 1 + hashes) == Some('"') {
                        self.push_text('"', false, hashes, true);
                        return Some(2 + hashes);
                    }
                }
                if c == '"' {
                    self.push_text('"', false, 0, false);
                    return Some(1);
                }
                None
            }
            Dialect::Swift => {
                let hashes = (i..chars.len()).take_while(|&k| at(k) == Some('#')).count();
                let quote_at = i + hashes;
                if at(quote_at) != Some('"') {
                    return None;
                }
                let triple = at(quote_at + 1) == Some('"') && at(quote_at + 2) == Some('"');
                self.push_text('"', triple, hashes, hashes > 0);
                Some(hashes + if triple { 3 } else { 1 })
            }
            Dialect::Script => {
                if c == '/' {
                    if self.regex_unclosed || !starts_regex(chars, i) {
                        return None;
                    }
                    let length = regex_length(chars, i);
                    self.regex_unclosed = length.is_none();
                    return length;
                }
                // An apostrophe inside a word is JSX text, not a string.
                if matches!(c, '"' | '`') || (c == '\'' && !follows_word) {
                    self.push_text(c, false, 0, false);
                    return Some(1);
                }
                None
            }
        }
    }

    fn push_text(&mut self, quote: char, triple: bool, hashes: usize, raw: bool) {
        self.stack.push(Context::Text {
            quote,
            triple,
            hashes,
            raw,
        });
    }
}

/// Whether the slash at `i` can start a regular expression, rather than be a division.
fn starts_regex(chars: &[(usize, char)], i: usize) -> bool {
    // `/>` closes a JSX tag.
    if chars.get(i + 1).is_some_and(|&(_, c)| c == '>') {
        return false;
    }
    let Some(last) = chars[..i].iter().rposition(|(_, c)| !c.is_whitespace()) else {
        return true;
    };
    let ends_with = |text: &str| {
        let mut before = chars[..=last].iter().rev().map(|&(_, c)| c);
        text.chars().rev().all(|c| before.next() == Some(c))
    };
    match chars[last].1 {
        '(' | ',' | '=' | ':' | '[' | '&' | '|' | '?' | '{' | ';' => true,
        // `!/a/.test(b)`, but not TypeScript's `price! / 100`.
        '!' => !chars[..last]
            .last()
            .is_some_and(|&(_, c)| c.is_alphanumeric() || matches!(c, '_' | '$' | ')' | ']')),
        _ => ends_with("=>") || ends_with("return"),
    }
}

/// Length of the regular expression starting at `i`, if it ends on this line.
fn regex_length(chars: &[(usize, char)], i: usize) -> Option<usize> {
    let mut in_class = false;
    let mut k = i + 1;
    while let Some(&(_, c)) = chars.get(k) {
        match c {
            '\\' => k += 1,
            '[' => in_class = true,
            ']' => in_class = false,
            '/' if !in_class => return Some(k + 1 - i),
            _ => {}
        }
        k += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn braces(dialect: Dialect, lines: &[&str]) -> Vec<char> {
        let mut scanner = Scanner::new(dialect);
        lines
            .iter()
            .flat_map(|line| scanner.delimiters(line))
            .map(|(_, c)| c)
            .filter(|c| matches!(c, '{' | '}'))
            .collect()
    }

    #[test]
    fn rust_ignores_braces_in_literals_and_comments() {
        let found = braces(
            Dialect::Rust,
            &[
                r#"fn f<'a>(x: &'a str) { let a = '{'; let b = "}"; let c = '\''; // {"#,
                r##"    let d = r#"{ "quoted" }"#; /* { /* } */ { */ }"##,
            ],
        );
        assert_eq!(found, vec!['{', '}']);
    }

    #[test]
    fn rust_strings_span_lines() {
        let found = braces(Dialect::Rust, &["fn f() { let s = \"{", "still }\"; }"]);
        assert_eq!(found, vec!['{', '}']);
    }

    #[test]
    fn swift_interpolation_and_multiline_strings() {
        let found = braces(
            Dialect::Swift,
            &[
                r#"func f() { let a = "\(x ? "{" : "}") }" "#,
                r#"    let b = """"#,
                "    { not code }",
                r#"    """"#,
                r##"    let c = #"\(raw) {"# }"##,
            ],
        );
        assert_eq!(found, vec!['{', '}']);
    }

    #[test]
    fn script_regular_expressions_are_not_divisions() {
        let found = braces(
            Dialect::Script,
            &[
                r#"const f = (s) => { return !/[{'"/]/.test(s) && a! / 2 + b / 2; }"#,
                "<p>Don't {name}</p>",
            ],
        );
        assert_eq!(found, vec!['{', '}', '{', '}']);
    }

    #[test]
    fn script_template_interpolation() {
        let found = braces(
            Dialect::Script,
            &["function f() { const a = `{${obj[\"}\"]}}`; const b = '{'; }"],
        );
        assert_eq!(found, vec!['{', '}']);
    }
}
