//! Follows the value expression of a sensitive name, so that every literal in it is screened.
//!
//! One forward pass over the code between literals tracks brackets and assignments. Literals
//! in calls count only when the call wraps its argument, such as `Some("...")`: the argument of
//! `load("...")` names a value instead of holding one. Unknown lowercase functions are lookups.

use super::{annotation_allows, sensitive_assignment, sensitive_key, trailing_name, window};

/// How far before a call its name is read.
const CALLEE_WINDOW: usize = 256;

/// Functions whose arguments replace a missing value.
const FALLBACKS: &[&str] = &[
    "unwrap_or",
    "unwrap_or_else",
    "map_or",
    "or",
    "or_else",
    "orElse",
    "getOrElse",
    "get_or_insert",
    "or_insert",
];

/// Lookups whose second argument is the value used when the name is missing.
const LOOKUPS_WITH_DEFAULT: &[&str] = &[
    "get",
    "getenv",
    "env",
    "getEnv",
    "get_env",
    "get_or_default",
    "getOrDefault",
    "getProperty",
];

/// Lowercase functions that build a value from their arguments.
const CONVERSIONS: &[&str] = &[
    "new",
    "init",
    "from",
    "of",
    "some",
    "just",
    "str",
    "string",
    "bytes",
    "bytearray",
    "concat",
    "from_str",
    "from_string",
    "from_static",
    "from_bytes",
    "from_utf8",
    "fromString",
];

/// Words in a type or module name whose arguments are names, paths, patterns or messages.
const DESCRIPTIVE: &[&str] = &[
    "arg",
    "argument",
    "button",
    "column",
    "command",
    "dir",
    "directory",
    "env",
    "environment",
    "err",
    "error",
    "exception",
    "fetch",
    "field",
    "file",
    "find",
    "flag",
    "get",
    "getenv",
    "header",
    "ident",
    "identifier",
    "injection",
    "input",
    "label",
    "load",
    "lookup",
    "name",
    "open",
    "option",
    "param",
    "parameter",
    "path",
    "pattern",
    "placeholder",
    "query",
    "read",
    "regex",
    "regexp",
    "request",
    "selector",
    "symbol",
    "text",
    "uri",
    "url",
    "var",
    "variable",
];

/// Words in an argument label that describe a wrapped value instead of holding it.
const DESCRIPTIVE_LABELS: &[&str] = &[
    "algorithm",
    "alg",
    "comment",
    "description",
    "desc",
    "encoding",
    "format",
    "help",
    "hint",
    "host",
    "id",
    "kind",
    "message",
    "mode",
    "prompt",
    "region",
    "scheme",
    "scope",
    "service",
    "title",
    "type",
    "user",
    "username",
];

/// Words that start a declaration or branch whose colon does not introduce a value.
const HEADERS: &[&str] = &[
    "class",
    "enum",
    "extension",
    "impl",
    "interface",
    "lambda",
    "protocol",
    "struct",
    "trait",
    "where",
];

/// The kind of token before the current position.
#[derive(Clone, Copy, PartialEq)]
enum Last {
    /// An operator, separator or keyword, after which an operand starts.
    Operator,
    /// A comparison, whose operands are not part of the value.
    Comparison,
    /// A name, number or closing bracket.
    Operand,
    /// A string literal, which another may extend by implicit concatenation.
    Literal,
}

#[derive(Clone, Copy, PartialEq)]
enum Comment {
    None,
    Line,
    Block,
}

/// The expression position inside one bracket pair, or at the top level.
struct Frame {
    /// Closing bracket, or `None` at the top level.
    close: Option<u8>,
    /// Whether each element of the bracket is part of a sensitive value.
    base: bool,
    /// Whether the current expression is part of a sensitive value.
    sensitive: bool,
    /// Whether the second element replaces a missing sensitive value.
    default_second: bool,
    elements: usize,
    /// Conditionals still waiting for their colon.
    conditionals: usize,
    /// Whether an `if` opened a branch of this expression.
    branch: bool,
    /// Whether a line ended where the expression may also end.
    line_ended: bool,
}

impl Frame {
    fn new(close: Option<u8>, base: bool) -> Self {
        Self {
            close,
            base,
            sensitive: base,
            default_second: false,
            elements: 0,
            conditionals: 0,
            branch: false,
            line_ended: false,
        }
    }

    fn start(&mut self, sensitive: bool) {
        self.sensitive = sensitive;
        self.conditionals = 0;
        self.branch = false;
        self.line_ended = false;
    }
}

/// How a call treats its arguments.
enum Call {
    Wraps,
    DefaultSecond,
    Unrelated,
}

/// Tracks whether the next literal belongs to the value of a sensitive name.
pub(super) struct Values<'a> {
    input: &'a str,
    position: usize,
    outer: Frame,
    frames: Vec<Frame>,
    /// Open `(`, `[` and `{` in `frames`, so an unmatched closer costs nothing.
    open: [usize; 3],
    last: Last,
    comment: Comment,
    /// Start of the previous literal when it is itself a sensitive name.
    key: Option<usize>,
    /// Whether the elements of an array are part of its value.
    arrays: bool,
}

fn bracket(close: u8) -> usize {
    match close {
        b')' => 0,
        b']' => 1,
        _ => 2,
    }
}

impl<'a> Values<'a> {
    pub(super) fn new(input: &'a str, arrays: bool) -> Self {
        Self {
            input,
            position: 0,
            outer: Frame::new(None, false),
            frames: Vec::new(),
            open: [0; 3],
            last: Last::Operator,
            comment: Comment::None,
            key: None,
            arrays,
        }
    }

    fn frame(&mut self) -> &mut Frame {
        self.frames.last_mut().unwrap_or(&mut self.outer)
    }

    /// Reads the code before a literal and returns whether the literal is part of a value.
    pub(super) fn reaches(&mut self, start: usize, end: usize) -> bool {
        self.advance(start);
        // `["name": value]` is a Swift dictionary, whose keys are not part of the value.
        if self.frame().close == Some(b']')
            && self.frame().conditionals == 0
            && self.input[end..].trim_start().starts_with(':')
        {
            return false;
        }
        if self.frame().line_ended {
            self.end_expression();
        }
        self.comment == Comment::None
            && matches!(self.last, Last::Operator | Last::Literal)
            && self.frame().sensitive
    }

    /// Steps over a literal, which may be the sensitive name of a following value.
    pub(super) fn literal(&mut self, start: usize, end: usize, sensitive_name: bool) {
        self.key = sensitive_name.then_some(start);
        let text = &self.input[start..end];
        match self.comment {
            Comment::Line if text.contains('\n') => self.comment = Comment::None,
            Comment::Block if text.contains("*/") => self.comment = Comment::None,
            _ => {}
        }
        if self.comment == Comment::None {
            self.last = Last::Literal;
        }
        self.position = end;
    }

    /// Steps over a scalar that was masked as the value of a sensitive name.
    pub(super) fn masked_scalar(&mut self, end: usize) {
        self.frame().start(true);
        self.last = Last::Literal;
        self.key = None;
        self.position = end;
    }

    fn end_expression(&mut self) {
        let frame = self.frame();
        let base = frame.base;
        frame.start(base);
    }

    fn advance(&mut self, end: usize) {
        let bytes = self.input.as_bytes();
        while self.position < end {
            let at = self.position;
            let byte = bytes[at];
            let next = bytes.get(at + 1).copied().unwrap_or(0);
            self.position += 1;
            match self.comment {
                Comment::Line => {
                    if byte != b'\n' {
                        continue;
                    }
                    self.comment = Comment::None;
                }
                Comment::Block => {
                    if byte == b'*' && next == b'/' {
                        self.comment = Comment::None;
                        self.position += 1;
                    }
                    continue;
                }
                Comment::None => {}
            }
            match (byte, next) {
                (b'\n', _) => {
                    let ends = matches!(self.last, Last::Operand | Last::Literal);
                    let frame = self.frame();
                    if ends && matches!(frame.close, None | Some(b'}')) {
                        frame.line_ended = true;
                    }
                    continue;
                }
                (b' ' | b'\t' | b'\r' | b'\'' | b'"' | b'`' | b'@' | b'$', _) => continue,
                (b'/', b'/') | (b'#', b' ') => {
                    self.comment = Comment::Line;
                    continue;
                }
                (b'/', b'*') => {
                    self.comment = Comment::Block;
                    self.position += 1;
                    continue;
                }
                _ => {}
            }
            if byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80 {
                let length = bytes[at..end]
                    .iter()
                    .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b >= 0x80)
                    .count();
                self.position = at + length;
                self.word(at, end);
                continue;
            }
            if self.frame().line_ended {
                let conditional = self.frame().conditionals > 0;
                if matches!(byte, b'.' | b'?' | b'+' | b'|' | b')' | b']' | b'}')
                    || (byte == b'&' && next == b'&')
                    || (byte == b':' && conditional)
                {
                    self.frame().line_ended = false;
                } else {
                    self.end_expression();
                }
            }
            self.punctuation(at, byte, next);
        }
    }

    fn word(&mut self, start: usize, end: usize) {
        let word = &self.input[start..self.position];
        // A marker such as `r` or `f` belongs to the literal it touches.
        if self.position == end
            && is_literal_prefix(word)
            && self.input[end..]
                .trim_start_matches('#')
                .starts_with(['"', '\''])
        {
            return;
        }
        if self.frame().line_ended {
            if matches!(word, "or" | "and" | "else") {
                self.frame().line_ended = false;
            } else {
                self.end_expression();
            }
        }
        // A member such as `Path::new` or `value.or` is a name, not a keyword.
        let member = self.input[..start].ends_with(['.', ':']);
        self.last = match word {
            _ if member => Last::Operand,
            "if" => {
                self.frame().branch = true;
                Last::Operator
            }
            // The value of these leaves the enclosing expression.
            "return" | "throw" | "raise" | "break" => {
                self.frame().start(false);
                Last::Operator
            }
            "else" | "or" | "and" | "not" | "await" | "try" | "new" | "then" => Last::Operator,
            "in" | "is" => Last::Comparison,
            _ => Last::Operand,
        };
    }

    fn punctuation(&mut self, at: usize, byte: u8, next: u8) {
        match byte {
            b'(' | b'[' | b'{' => self.open_bracket(at, byte),
            b')' | b']' | b'}' => {
                self.close_bracket(byte);
                self.last = Last::Operand;
                return;
            }
            b',' => {
                let frame = self.frame();
                frame.elements += 1;
                let sensitive = frame.base || (frame.default_second && frame.elements == 1);
                frame.start(sensitive);
            }
            b';' => self.end_expression(),
            b'=' if matches!(next, b'=' | b'~') => {
                self.position += if self.input[at..].starts_with("===") {
                    2
                } else {
                    1
                };
                self.last = Last::Comparison;
                return;
            }
            b'=' if next == b'>' => {
                self.position += 1;
                // In a call this is a function whose result is the argument.
                if self.frame().close != Some(b')') {
                    self.frame().start(false);
                }
            }
            b'=' => {
                let sensitive =
                    sensitive_assignment(&self.input[..=at]) || self.labels_wrapped_value(at);
                self.frame().start(sensitive);
            }
            b'!' | b'<' | b'>' if next == b'=' => {
                self.position += 1;
                self.last = Last::Comparison;
                return;
            }
            b'<' if self.last == Last::Operator && self.type_assertion_end(at).is_some() => {
                self.position = self.type_assertion_end(at).unwrap_or(self.position);
            }
            b'<' | b'>' => {
                self.last = Last::Comparison;
                return;
            }
            b'-' if next == b'>' => self.position += 1,
            b':' if next == b':' => self.position += 1,
            b'?' if matches!(next, b'?' | b':' | b'.') => self.position += 1,
            b'?' => self.frame().conditionals += 1,
            b':' if self.frame().conditionals > 0 => self.frame().conditionals -= 1,
            b':' => {
                let sensitive = self.labels_value(at) || self.labels_wrapped_value(at);
                self.frame().start(sensitive);
            }
            _ => {}
        }
        self.last = Last::Operator;
    }

    /// Whether the colon at `at` gives a sensitive name its value or type.
    fn labels_value(&self, at: usize) -> bool {
        let before = match self.key {
            Some(start) if self.last == Last::Literal => window(&self.input[..start]),
            _ => {
                let (before, name) = trailing_name(window(&self.input[..at]));
                if !sensitive_key(name) {
                    return false;
                }
                before
            }
        };
        annotation_allows(before)
            && !before
                .rsplit(['\n', ';', '{', '}'])
                .next()
                .unwrap_or("")
                .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                .any(|word| HEADERS.contains(&word))
    }

    /// Whether the `=` or `:` at `at` follows a label inside a wrapping call or a dictionary
    /// that is itself the value of a sensitive name.
    fn labels_wrapped_value(&self, at: usize) -> bool {
        let Some(frame) = self.frames.last() else {
            return false;
        };
        if frame.close == Some(b']') {
            return frame.base;
        }
        if frame.close != Some(b')') || !(frame.base || frame.default_second) {
            return false;
        }
        let (before, label) = trailing_name(window(&self.input[..at]));
        if label.is_empty() || !before.trim_end().ends_with(['(', ',']) {
            return false;
        }
        let mut words = words(label);
        if frame.base {
            !words.any(|word| {
                DESCRIPTIVE.contains(&word.as_str()) || DESCRIPTIVE_LABELS.contains(&word.as_str())
            })
        } else {
            words.any(|word| word == "default" || word == "fallback")
        }
    }

    /// Finds the end of a type assertion such as `<string>` that opens an operand at `at`.
    fn type_assertion_end(&self, at: usize) -> Option<usize> {
        let mut depth = 0usize;
        for (index, byte) in (at..).zip(self.input[at..].bytes().take(CALLEE_WINDOW)) {
            match byte {
                b'<' => depth += 1,
                b'>' if depth == 1 => return Some(index + 1),
                b'>' => depth -= 1,
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => {}
                b'_' | b'.' | b',' | b' ' | b'|' | b'&' | b'[' | b']' | b':' => {}
                _ => return None,
            }
        }
        None
    }

    fn open_bracket(&mut self, at: usize, byte: u8) {
        let sensitive = self.frame().sensitive;
        let frame = match byte {
            b'(' => {
                let call = if sensitive {
                    self.call(at)
                } else {
                    Call::Unrelated
                };
                let mut frame = Frame::new(Some(b')'), matches!(call, Call::Wraps));
                frame.default_second = matches!(call, Call::DefaultSecond);
                frame
            }
            // After an operand this is an index, which names an element.
            b'[' => Frame::new(
                Some(b']'),
                sensitive && self.arrays && self.last == Last::Operator,
            ),
            _ => Frame::new(Some(b'}'), sensitive && self.frame().branch),
        };
        if let Some(close) = frame.close {
            self.open[bracket(close)] += 1;
        }
        self.frames.push(frame);
    }

    /// Closes the nearest matching bracket and any left open inside it.
    fn close_bracket(&mut self, close: u8) {
        if self.open[bracket(close)] == 0 {
            return;
        }
        while let Some(frame) = self.frames.pop() {
            if let Some(closed) = frame.close {
                self.open[bracket(closed)] -= 1;
                if closed == close {
                    return;
                }
            }
        }
    }

    /// Classifies the call, or plain grouping, opened by the parenthesis at `at`.
    fn call(&self, at: usize) -> Call {
        let mut start = at.saturating_sub(CALLEE_WINDOW);
        while !self.input.is_char_boundary(start) {
            start += 1;
        }
        let text = self.input[start..at].trim_end_matches([' ', '\t']);
        let is_macro = text
            .strip_suffix('!')
            .is_some_and(|name| name.ends_with(|ch: char| ch.is_ascii_alphanumeric()));
        match text.as_bytes().last() {
            Some(b'>') if self.last == Last::Comparison => {}
            _ if self.last == Last::Operand || is_macro => {}
            _ if self.last == Last::Operator => return Call::Wraps,
            _ => return Call::Unrelated,
        }
        let path = callee(text.trim_end_matches('!'));
        let name = path.rsplit(['.', ':']).next().unwrap_or("");
        if FALLBACKS.contains(&name) {
            return Call::Wraps;
        }
        if LOOKUPS_WITH_DEFAULT.contains(&name) {
            return Call::DefaultSecond;
        }
        let builds =
            CONVERSIONS.contains(&name) || name.starts_with(|ch: char| ch.is_ascii_uppercase());
        if builds && !words(&path).any(|word| DESCRIPTIVE.contains(&word.as_str())) {
            Call::Wraps
        } else {
            Call::Unrelated
        }
    }
}

/// Whether a literal found inside a value can hold a credential, rather than a separator,
/// padding, an encoding name or the sensitive name itself.
pub(super) fn may_be_credential(literal: &str) -> bool {
    // A raw string opener does not include its contents.
    if literal.starts_with('#') {
        return true;
    }
    let content = literal.trim_matches(['"', '\'', '`']);
    let single_escape = content.starts_with('\\') && content.len() <= 4;
    content.chars().filter(|ch| ch.is_alphanumeric()).count() > 1
        && !single_escape
        && !sensitive_key(content)
        && !matches!(
            content.to_ascii_lowercase().as_str(),
            "utf8"
                | "utf-8"
                | "utf16"
                | "utf-16"
                | "ascii"
                | "latin1"
                | "hex"
                | "base64"
                | "base64url"
        )
}

fn is_literal_prefix(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "r" | "b" | "br" | "rb" | "c" | "cr" | "f" | "fr" | "rf" | "u"
    )
}

/// Reads the dotted or `::` name at the end of `text`, without its generic arguments.
fn callee(text: &str) -> String {
    let mut parts = Vec::new();
    let mut rest = text;
    loop {
        let before = rest.trim_end_matches(|ch: char| {
            ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | ':' | '?')
        });
        parts.push(&rest[before.len()..]);
        rest = before;
        if !rest.ends_with('>') {
            break;
        }
        let mut depth = 0usize;
        let opening = rest.bytes().enumerate().rev().find_map(|(index, byte)| {
            match byte {
                b'>' => depth += 1,
                b'<' => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(index)
        });
        let Some(opening) = opening else {
            break;
        };
        rest = &rest[..opening];
    }
    parts.reverse();
    parts.concat().trim_end_matches([':', '?', '.']).to_string()
}

/// Splits a name into lowercase words at separators and camel case boundaries.
fn words(path: &str) -> impl Iterator<Item = String> + '_ {
    path.split(|ch: char| !ch.is_ascii_alphanumeric())
        .flat_map(|segment| {
            let mut words: Vec<String> = Vec::new();
            let mut after_lowercase = true;
            for ch in segment.chars() {
                if ch.is_ascii_uppercase() && after_lowercase || words.is_empty() {
                    words.push(String::new());
                }
                after_lowercase = !ch.is_ascii_uppercase();
                if let Some(word) = words.last_mut() {
                    word.push(ch.to_ascii_lowercase());
                }
            }
            words
        })
}
