//! TypeScript and JavaScript declaration outline.
//!
//! Lists imports, exported constants, types, functions and the functions held in constants. Class
//! bodies are entered so their methods are listed; plain fields and function bodies are skipped.
//! Semicolons are optional. Like the other extractors this is lexical, not a parser.

use super::scan::{Dialect, Scanner};
use super::swift::{append_doc, balanced_end, first_word};
use super::{SymbolItem, SymbolKind, join_signature};

const MODIFIERS: [&str; 12] = [
    "public",
    "private",
    "protected",
    "static",
    "readonly",
    "abstract",
    "override",
    "async",
    "declare",
    "accessor",
    "get",
    "set",
];

/// How many lines are read to decide whether a constant holds a function.
const VALUE_LINES: usize = 40;

/// A one-line value longer than this is data, so its signature is cut short.
const MAX_VALUE_LENGTH: usize = 200;

/// How a declaration ends.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// With the closing brace of a body it always has: classes, interfaces and enums.
    Body,
    /// With the closing brace of its body, or without one: functions and methods.
    Block,
    /// With its expression: constants, fields, type aliases and imports.
    Expression,
}

/// Where a declaration ends, where its body opens, and its text up to that body.
struct Span {
    /// Last line, 1-based.
    end_line: usize,
    /// The line after the one that opens the body, as an index.
    body: Option<usize>,
    signature: String,
}

/// Extracts the outline of TypeScript or JavaScript source.
pub(super) fn extract(content: &str) -> Vec<SymbolItem> {
    let mut lines: Vec<&str> = content.lines().collect();
    let mut symbols = Vec::new();
    let mut pending_doc: Option<String> = None;
    let mut class_end = 0; // last line of the class around line `i`
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with("/*") {
            i = block_comment(&mut lines, i, &mut pending_doc);
            continue;
        }
        if line.is_empty() || line.starts_with("//") {
            i += 1;
            continue;
        }
        let Some(item) = skip_decorators(line) else {
            // A decorator whose arguments run on to later lines.
            i = span(&lines, i, Shape::Expression, usize::MAX).end_line;
            continue;
        };
        if item.is_empty() || item.starts_with("//") {
            i += 1;
            continue;
        }

        let found = if i < class_end {
            member(&lines, i, item)
        } else {
            declaration(&lines, i, item)
        };
        match found {
            Found::Symbol(kind, visibility, span) => {
                symbols.push(SymbolItem {
                    start_line: i + 1,
                    end_line: span.end_line,
                    kind,
                    visibility,
                    signature: span.signature,
                    doc: pending_doc.take(),
                });
                i = match span.body {
                    Some(body) if i >= class_end && is_class(item) => {
                        class_end = span.end_line;
                        body
                    }
                    _ => span.end_line,
                };
            }
            Found::Skip(end_line) => {
                pending_doc = None;
                i = end_line;
            }
        }
    }

    symbols
}

enum Found {
    Symbol(SymbolKind, Option<String>, Span),
    /// Nothing to list up to and including this 1-based line.
    Skip(usize),
}

/// Reads the statement on line `i` outside a class.
fn declaration(lines: &[&str], i: usize, item: &str) -> Found {
    let is_export = first_word(item) == "export";
    let visibility = is_export.then(|| "export".to_string());
    let rest = strip_words(item, &["export", "default", "declare", "abstract"]);
    let from_keyword = strip_words(rest, &["async"]);
    let keyword = first_word(from_keyword);
    let is_default = first_word(strip_words(item, &["export"])) == "default";
    if !names_declaration(keyword, &from_keyword[keyword.len()..], is_default) {
        return Found::Skip(i + 1);
    }

    let (kind, shape) = match keyword {
        "function" => (SymbolKind::Function, Shape::Block),
        "class" => (SymbolKind::Type, Shape::Body),
        "interface" => (SymbolKind::Interface, Shape::Body),
        "enum" => (SymbolKind::Enum, Shape::Body),
        "const" if first_word(rest["const".len()..].trim_start()) == "enum" => {
            (SymbolKind::Enum, Shape::Body)
        }
        "type" if rest.starts_with("type ") => (SymbolKind::Type, Shape::Expression),
        "import" if rest.starts_with("import ") => (SymbolKind::Import, Shape::Expression),
        "const" | "let" | "var" => {
            let value = Value::read(lines, i);
            // ponytail: an indented constant is local to a block, so only exports are listed there.
            let is_listed = is_export || !lines[i].starts_with([' ', '\t']);
            return if value.is_function() && is_listed {
                Found::Symbol(
                    SymbolKind::Function,
                    visibility,
                    value.function_span(lines, i),
                )
            } else if is_export {
                Found::Symbol(SymbolKind::Constant, visibility, value.span(lines, i))
            } else if value.text.starts_with('`') || opens_literal(lines[i]) {
                Found::Skip(value.span(lines, i).end_line)
            } else {
                Found::Skip(i + 1)
            };
        }
        _ if is_export && holds_function(rest) => {
            let span = arrow_span(lines, i);
            return Found::Symbol(SymbolKind::Function, visibility, span);
        }
        _ => return Found::Skip(i + 1),
    };
    let mut span = span(lines, i, shape, usize::MAX);
    if kind == SymbolKind::Import {
        // The braces of an import hold the imported names, not a body.
        span.signature = join_lines(&lines[i..span.end_line]);
    }
    Found::Symbol(kind, visibility, span)
}

/// Whether a keyword that introduces a name does so here. In `enum: ['a']`, `class="x"` and
/// `function(err) {` it does not.
fn names_declaration(keyword: &str, after: &str, is_default: bool) -> bool {
    let name = match keyword {
        "class" | "interface" | "enum" if after.starts_with(char::is_whitespace) => after,
        "class" | "interface" | "enum" => return false,
        "function" => after.trim_start().trim_start_matches('*'),
        _ => return true,
    };
    let name = name.trim_start();
    is_default && name.starts_with(['{', '('])
        || name.starts_with('$')
        || !first_word(name).is_empty()
}

/// Whether a line ends inside a template string, whose text may be another language.
fn opens_literal(line: &str) -> bool {
    let mut scanner = Scanner::new(Dialect::Script);
    scanner.delimiters(line);
    scanner.in_literal()
}

/// Reads the class member on line `i`.
fn member(lines: &[&str], i: usize, item: &str) -> Found {
    let mut rest = item;
    let mut visibility = None;
    loop {
        let word = first_word(rest);
        let after = rest[word.len()..].trim_start();
        // `get(…)`, `static = 1` and `set?: …` are members with those names.
        let is_name =
            after.is_empty() || after.starts_with(['(', '<', '=', ':', '?', '!', ';', ',']);
        if !MODIFIERS.contains(&word) || is_name {
            break;
        }
        if matches!(word, "public" | "private" | "protected") {
            visibility = Some(word.to_string());
        }
        rest = after;
    }
    if rest.starts_with('{') {
        // A `static { … }` block.
        return Found::Skip(span(lines, i, Shape::Block, usize::MAX).end_line);
    }
    let rest = rest.trim_start_matches('*').trim_start();
    let name = match rest.chars().next() {
        Some('[') => rest.find(']').map_or(rest.len(), |end| end + 1),
        Some(quote @ ('"' | '\'')) => rest[1..].find(quote).map_or(rest.len(), |end| end + 2),
        _ => rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '#')))
            .unwrap_or(rest.len()),
    };
    if name == 0 {
        return Found::Skip(i + 1);
    }
    let after = rest[name..].trim_start_matches(['?', '!']).trim_start();
    if rest == item && matches!(&rest[..name], "if" | "for" | "while" | "switch") {
        return Found::Skip(i + 1);
    }
    if after.starts_with(['(', '<']) {
        let span = span(lines, i, Shape::Block, usize::MAX);
        return Found::Symbol(SymbolKind::Function, visibility, span);
    }
    let value = Value::read(lines, i);
    if value.is_function() {
        Found::Symbol(
            SymbolKind::Function,
            visibility,
            value.function_span(lines, i),
        )
    } else {
        Found::Skip(value.span(lines, i).end_line)
    }
}

fn is_class(item: &str) -> bool {
    first_word(strip_words(
        item,
        &["export", "default", "declare", "abstract"],
    )) == "class"
}

/// The start of what a constant or field is set to.
struct Value {
    /// Named like a component: `Card`, but not `card` or `IDS`.
    is_component: bool,
    text: String,
    first_line: String,
}

impl Value {
    fn read(lines: &[&str], i: usize) -> Self {
        let end = span(lines, i, Shape::Expression, VALUE_LINES).end_line;
        let header = join_lines(&lines[i..end]);
        let set_at = header.match_indices('=').map(|(at, _)| at).find(|&at| {
            !header[at + 1..].starts_with(['=', '>'])
                && !header[..at].ends_with(['=', '!', '<', '>'])
        });
        let name = strip_words(&header, &["export", "declare", "const", "let", "var"]);
        // The functions in `{ a = () => 1 } = options` are defaults, not the value.
        let set_at = set_at.filter(|_| !name.starts_with(['{', '[']));
        Self {
            is_component: name.starts_with(char::is_uppercase)
                && first_word(name).contains(char::is_lowercase),
            text: set_at.map_or_else(String::new, |at| header[at + 1..].trim_start().to_string()),
            first_line: lines[i].trim().to_string(),
        }
    }

    /// Whether this is a function, or a component wrapped in a call such as `memo(…)`.
    fn is_function(&self) -> bool {
        holds_function(&self.text) || self.is_wrapped()
    }

    fn is_wrapped(&self) -> bool {
        self.is_component
            && !holds_function(&self.text)
            && wraps_function(&self.text)
            && (self.first_line.contains("=>") || self.first_line.contains("function"))
    }

    fn function_span(&self, lines: &[&str], i: usize) -> Span {
        if self.is_wrapped() {
            self.span(lines, i)
        } else if is_function_keyword(&self.text) {
            span(lines, i, Shape::Block, usize::MAX)
        } else {
            arrow_span(lines, i)
        }
    }

    /// The whole declaration, described by its first line.
    fn span(&self, lines: &[&str], i: usize) -> Span {
        let mut signature = self.first_line.clone();
        if signature.len() > MAX_VALUE_LENGTH {
            signature = signature.chars().take(MAX_VALUE_LENGTH).collect();
            signature.push('…');
        }
        Span {
            signature,
            ..span(lines, i, Shape::Expression, usize::MAX)
        }
    }
}

fn is_function_keyword(value: &str) -> bool {
    first_word(strip_words(value, &["async"])) == "function"
}

/// Whether an expression is itself a function, rather than something that contains one.
fn holds_function(value: &str) -> bool {
    if is_function_keyword(value) {
        return true;
    }
    let value = strip_words(value, &["async"]);
    if value.starts_with('<') {
        return value.contains("=>");
    }
    if value.starts_with('(') {
        let after = value[balanced_end(value)..].trim_start();
        return after.starts_with("=>") || (after.starts_with(':') && after.contains("=>"));
    }
    let name = first_word(value);
    !name.is_empty() && value[name.len()..].trim_start().starts_with("=>")
}

/// Whether an expression is a call such as `memo(…)` or `React.memo(…)` whose first argument is a
/// function. `items.map(…)` is not: it returns something else.
fn wraps_function(value: &str) -> bool {
    let Some((callee, argument)) = value.split_once('(') else {
        return false;
    };
    let callee = callee.split('<').next().unwrap_or(callee);
    let callee = callee.strip_prefix("React.").unwrap_or(callee);
    !callee.is_empty()
        && first_word(callee) == callee
        && (holds_function(argument.trim_start()) || wraps_function(argument.trim_start()))
}

/// An arrow function: its signature stops at the arrow unless it all fits on one line.
fn arrow_span(lines: &[&str], i: usize) -> Span {
    let found = span(lines, i, Shape::Expression, usize::MAX);
    let header = join_lines(&lines[i..found.end_line.min(i + VALUE_LINES)]);
    let set_at = header.find("= ").map_or(0, |at| at + 1);
    let mut depth = 0usize;
    let mut signature = header.clone();
    let mut delimiters = Scanner::new(Dialect::Script)
        .delimiters(&header)
        .into_iter()
        .peekable();
    for (arrow, _) in header.match_indices("=>") {
        while let Some((_, c)) = delimiters.next_if(|&(at, _)| at < arrow) {
            match c {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        if depth == 0 && arrow > set_at {
            let body = header[arrow + 2..].trim_start();
            if found.end_line > i + 1 || body.starts_with('{') || header.len() > MAX_VALUE_LENGTH {
                signature.truncate(arrow + 2);
            }
            break;
        }
    }
    Span { signature, ..found }
}

/// Finds the end of the declaration starting at `start`, reading at most `limit` lines.
fn span(lines: &[&str], start: usize, shape: Shape, limit: usize) -> Span {
    let mut scanner = Scanner::new(Dialect::Script);
    let mut parts: Vec<&str> = Vec::new();
    let mut nesting = 0usize;
    let mut body = None;
    let mut in_signature = true;

    for (idx, line) in lines.iter().enumerate().skip(start).take(limit) {
        for (offset, c) in scanner.delimiters(line) {
            match c {
                '{' if nesting == 0 && in_signature => {
                    let mut before = line[..offset].trim_end();
                    if before.is_empty() {
                        before = parts.iter().rfind(|part| !part.is_empty()).unwrap_or(&"");
                    }
                    if shape == Shape::Expression || !opens_type(before) {
                        parts.push(line[..offset].trim());
                        in_signature = false;
                        if shape != Shape::Expression {
                            body = Some(idx + 1);
                        }
                    }
                    nesting += 1;
                }
                '(' | '[' | '{' => nesting += 1,
                ')' | ']' | '}' => {
                    nesting = nesting.saturating_sub(1);
                    if nesting == 0 && body.is_some() {
                        return Span {
                            end_line: idx + 1,
                            body,
                            signature: join_signature(&parts),
                        };
                    }
                }
                ';' if nesting == 0 => {
                    if in_signature {
                        parts.push(line[..=offset].trim());
                    }
                    return Span {
                        end_line: idx + 1,
                        body,
                        signature: join_signature(&parts),
                    };
                }
                _ => {}
            }
        }
        if in_signature {
            parts.push(line.trim());
        }
        let needs_body = shape == Shape::Body && in_signature;
        let is_open = nesting > 0 || needs_body || scanner.in_literal();
        if !is_open && !continues(line, next_code(lines, idx + 1), shape) {
            return Span {
                end_line: idx + 1,
                body,
                signature: join_signature(&parts),
            };
        }
    }
    Span {
        end_line: lines.len().min(start.saturating_add(limit)),
        body,
        signature: join_signature(&parts),
    }
}

/// Whether a brace after this text opens an object type, as in `f(): { a: string }` or
/// `<T extends { id: string }>`.
fn opens_type(before: &str) -> bool {
    before.ends_with([':', '|', '&', '<', ',', '?'])
        || before.ends_with("=>")
        || before.ends_with('=')
        || before.ends_with(" extends")
        || before.ends_with(" is")
        || before.ends_with(" readonly")
}

/// The first of the next few lines that is not blank or a line comment.
fn next_code<'a>(lines: &[&'a str], from: usize) -> &'a str {
    lines
        .iter()
        .skip(from)
        .take(10)
        .map(|line| line.trim())
        .find(|line| !line.is_empty() && !line.starts_with("//"))
        .unwrap_or("")
}

/// Whether a statement without a semicolon carries on to the next line.
fn continues(line: &str, next: &str, shape: Shape) -> bool {
    let line = line.split(" //").next().unwrap_or(line).trim_end();
    let next = next.trim_start();
    line.ends_with("=>")
        || line.ends_with(['=', ',', '+', '-', '&', '|', '?', ':', '<', '.'])
        || ["extends", "implements", "keyof", "from"]
            .iter()
            .any(|word| line.trim_start() == *word || line.ends_with(&format!(" {word}")))
        || next.starts_with(['.', '?', ':', '|', '&', '=', '+', '-', ',', '>'])
        || matches!(
            first_word(next),
            "extends" | "implements" | "satisfies" | "as"
        )
        || (shape == Shape::Block && next.starts_with('{'))
}

/// Reads a block comment from line `i`, keeping the prose of a `/** … */` up to its first tag.
///
/// Returns the line to read next: the same one, cut to what follows, when code comes after the `*/`.
fn block_comment(lines: &mut [&str], mut i: usize, doc: &mut Option<String>) -> usize {
    let is_indented = lines[i].starts_with([' ', '\t']);
    let mut keeps = lines[i].trim().starts_with("/**");
    if keeps {
        *doc = None;
    }
    let mut opener = "/*".len();
    while i < lines.len() {
        let line = lines[i].trim();
        let close = line[opener..].find("*/").map(|at| opener + at);
        let text = line[opener..close.unwrap_or(line.len())]
            .trim_start_matches('*')
            .trim();
        opener = 0;
        keeps = keeps && !text.starts_with('@');
        if keeps {
            append_doc(doc, text);
        }
        if let Some(close) = close {
            let rest = &line[close + "*/".len()..];
            if !rest.trim().is_empty() {
                lines[i] = if is_indented { rest } else { rest.trim_start() };
                return i;
            }
            return i + 1;
        }
        i += 1;
    }
    i
}

/// Drops decorators such as `@Input()`; `None` when one does not end on this line.
fn skip_decorators(line: &str) -> Option<&str> {
    let mut rest = line;
    while let Some(after) = rest.strip_prefix('@') {
        let name = after
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.')))
            .unwrap_or(after.len());
        rest = &after[name..];
        if rest.starts_with('(') {
            let end = balanced_end(rest);
            if !rest[..end].ends_with(')') {
                return None;
            }
            rest = &rest[end..];
        }
        rest = rest.trim_start();
    }
    Some(rest)
}

/// Drops any of `words` from the start of `text`.
fn strip_words<'a>(text: &'a str, words: &[&str]) -> &'a str {
    let mut rest = text;
    loop {
        let word = first_word(rest);
        if word.is_empty() || !words.contains(&word) {
            return rest;
        }
        rest = rest[word.len()..].trim_start();
    }
}

fn join_lines(lines: &[&str]) -> String {
    let parts: Vec<&str> = lines.iter().map(|line| line.trim()).collect();
    join_signature(&parts)
}
