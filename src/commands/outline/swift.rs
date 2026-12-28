//! Swift declaration outline.
//!
//! Lists imports, types (struct, class, actor, enum, protocol, extension), functions, initializers
//! and properties. Type bodies are entered so their members are listed; function and property
//! bodies are skipped. Like the other extractors this is lexical, not a Swift parser.

use super::scan::{Dialect, Scanner};
use super::{SymbolItem, SymbolKind};

const ACCESS: [&str; 6] = [
    "open",
    "public",
    "package",
    "internal",
    "fileprivate",
    "private",
];
const MODIFIERS: [&str; 18] = [
    "static",
    "final",
    "override",
    "mutating",
    "nonmutating",
    "convenience",
    "required",
    "lazy",
    "weak",
    "unowned",
    "nonisolated",
    "isolated",
    "indirect",
    "dynamic",
    "optional",
    "distributed",
    "consuming",
    "borrowing",
];

/// Types nested deeper than this are listed but not entered. Following a type scans to its closing
/// brace, so without a limit a file of unclosed types takes quadratic time.
const MAX_NESTING: usize = 32;

/// Extracts the outline of Swift source.
pub(super) fn extract(content: &str) -> Vec<SymbolItem> {
    let lines: Vec<&str> = content.lines().collect();
    let mut symbols = Vec::new();
    let mut pending_doc: Option<String> = None;
    let mut i = 0;
    let mut open: Vec<usize> = Vec::new(); // end lines of the types around line `i`

    while i < lines.len() {
        let line = lines[i].trim();

        if line.starts_with("///") {
            append_doc(&mut pending_doc, line.trim_start_matches('/').trim());
            i += 1;
            continue;
        }
        if line.starts_with("/*") {
            // A block comment; `/** … */` is documentation.
            let documented = line.starts_with("/**");
            while i < lines.len() {
                let text = lines[i].trim();
                if documented {
                    let body = text
                        .trim_start_matches("/**")
                        .trim_end_matches("*/")
                        .trim_start_matches('*')
                        .trim();
                    if !body.is_empty() && !body.starts_with("- ") {
                        append_doc(&mut pending_doc, body);
                    }
                }
                i += 1;
                if text.contains("*/") {
                    break;
                }
            }
            continue;
        }
        if line.is_empty() || line.starts_with("//") {
            i += 1;
            continue;
        }
        if line.starts_with('#') {
            // Compiler directives; a freestanding macro with a body (`#Preview { … }`) is skipped.
            i = if line.contains('{') {
                span(&lines, i).0
            } else {
                i + 1
            };
            pending_doc = None;
            continue;
        }

        let (rest, visibility) = strip_prefixes(line);
        if rest.is_empty() {
            // An attribute on its own line (`@MainActor`) belongs to the next declaration.
            i += 1;
            continue;
        }

        let Some(kind) = kind_of(rest) else {
            pending_doc = None;
            i += 1;
            continue;
        };

        let start_line = i + 1;
        let (end_line, signature) = span(&lines, i);
        symbols.push(SymbolItem {
            start_line,
            end_line,
            kind,
            visibility,
            signature,
            doc: pending_doc.take(),
        });
        let enters = matches!(
            kind,
            SymbolKind::Type | SymbolKind::Enum | SymbolKind::Interface | SymbolKind::Impl
        ) && !rest.starts_with("typealias")
            && !rest.starts_with("associatedtype");
        open.retain(|&end| end > i);
        if enters && open.len() < MAX_NESTING - 1 {
            open.push(end_line);
            i += 1;
        } else {
            i = end_line.max(i + 1);
        }
    }

    symbols
}

pub(super) fn append_doc(pending: &mut Option<String>, text: &str) {
    if text.is_empty() {
        return;
    }
    match pending {
        Some(existing) => {
            existing.push(' ');
            existing.push_str(text);
        }
        None => *pending = Some(text.to_string()),
    }
}

/// Drops leading attributes and modifiers; returns the rest and the access level, if any.
fn strip_prefixes(line: &str) -> (&str, Option<String>) {
    let mut rest = line;
    let mut visibility = None;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('@') {
            let name_len = after
                .find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.'))
                .unwrap_or(after.len());
            rest = &after[name_len..];
            if rest.starts_with('(') {
                rest = &rest[balanced_end(rest)..];
            }
            continue;
        }
        let word = first_word(rest);
        if word.is_empty() {
            break;
        }
        let is_class_modifier = word == "class"
            && matches!(
                first_word(rest[word.len()..].trim_start()),
                "func" | "var" | "let" | "subscript"
            );
        if ACCESS.contains(&word) {
            visibility = Some(word.to_string());
        } else if !(MODIFIERS.contains(&word) || is_class_modifier) {
            break;
        }
        rest = &rest[word.len()..];
        if rest.starts_with('(') {
            // `private(set)`, `unowned(unsafe)`
            rest = &rest[balanced_end(rest)..];
        }
    }
    (rest.trim_start(), visibility)
}

pub(super) fn first_word(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// Byte length of a leading parenthesised group, or of the whole text when it is unbalanced.
pub(super) fn balanced_end(text: &str) -> usize {
    let mut depth = 0usize;
    for (offset, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return offset + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

fn kind_of(rest: &str) -> Option<SymbolKind> {
    Some(match first_word(rest) {
        "func" | "init" | "deinit" | "subscript" | "macro" => SymbolKind::Function,
        "struct" | "class" | "actor" | "typealias" | "associatedtype" => SymbolKind::Type,
        "enum" => SymbolKind::Enum,
        "protocol" => SymbolKind::Interface,
        "extension" => SymbolKind::Impl,
        "import" => SymbolKind::Import,
        "let" | "var" => SymbolKind::Constant,
        _ => return None,
    })
}

/// End line (1-based, inclusive) and signature of the declaration starting at `start`.
///
/// The signature runs to the body's opening brace. Swift has no terminating semicolon, so a
/// declaration without a body ends with the first line where its brackets are balanced, unless
/// the next line continues it (`->`, `where`, `throws`, an opening brace on its own line).
fn span(lines: &[&str], start: usize) -> (usize, String) {
    let mut scanner = Scanner::new(Dialect::Swift);
    let mut signature: Vec<&str> = Vec::new();
    let mut nesting = 0usize;
    let mut braces: Option<usize> = None;

    for (idx, line) in lines.iter().enumerate().skip(start) {
        for (offset, c) in scanner.delimiters(line) {
            match (braces, c) {
                (None, '(' | '[') => nesting += 1,
                (None, ')' | ']') => nesting = nesting.saturating_sub(1),
                (None, '{') if nesting == 0 => {
                    signature.push(line[..offset].trim());
                    braces = Some(1);
                }
                (Some(depth), '{') => braces = Some(depth + 1),
                (Some(depth), '}') => {
                    if depth == 1 {
                        return (idx + 1, join(&signature));
                    }
                    braces = Some(depth - 1);
                }
                _ => {}
            }
        }
        if braces.is_none() {
            signature.push(line.trim());
            let continues = lines.get(idx + 1).is_some_and(|next| {
                let next = next.trim();
                ["{", "->", "where", "throws", "rethrows", "async"]
                    .iter()
                    .any(|lead| next.starts_with(lead))
            });
            if nesting == 0 && !continues {
                return (idx + 1, join(&signature));
            }
        }
    }
    (lines.len(), join(&signature))
}

fn join(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = r#"import SwiftUI

/// One tool's share of the savings.
struct ToolShare: Equatable {
    let name: String
    private(set) var tokens: Int = 0
}

@MainActor
final class DashboardState: ObservableObject {
    @Published var range = 7

    /// Moves to a page.
    func navigate(to destination: Page) {
        if destination == .events { filter = "{" }
        let label = "\(destination) }"
    }

    var body: some View {
        Text("{")
    }
}

protocol Loader {
    func load() async throws
        -> [String]
    var name: String { get }
}

extension Client {
    static func rank(_ id: String) -> Int { 0 }
}

enum Phase { case confirm, running }

#Preview {
    let x = 1
}

private func helper(
    a: Int,
    b: Int
) -> Int {
    a + b
}
"#;

    #[test]
    fn lists_types_members_and_functions() {
        let symbols = extract(SOURCE);
        let found: Vec<(SymbolKind, &str, usize, usize)> = symbols
            .iter()
            .map(|s| (s.kind, s.signature.as_str(), s.start_line, s.end_line))
            .collect();
        assert_eq!(
            found,
            vec![
                (SymbolKind::Import, "import SwiftUI", 1, 1),
                (SymbolKind::Type, "struct ToolShare: Equatable", 4, 7),
                (SymbolKind::Constant, "let name: String", 5, 5),
                (
                    SymbolKind::Constant,
                    "private(set) var tokens: Int = 0",
                    6,
                    6
                ),
                (
                    SymbolKind::Type,
                    "final class DashboardState: ObservableObject",
                    10,
                    22
                ),
                (SymbolKind::Constant, "@Published var range = 7", 11, 11),
                (
                    SymbolKind::Function,
                    "func navigate(to destination: Page)",
                    14,
                    17
                ),
                (SymbolKind::Constant, "var body: some View", 19, 21),
                (SymbolKind::Interface, "protocol Loader", 24, 28),
                (
                    SymbolKind::Function,
                    "func load() async throws -> [String]",
                    25,
                    26
                ),
                (SymbolKind::Constant, "var name: String", 27, 27),
                (SymbolKind::Impl, "extension Client", 30, 32),
                (
                    SymbolKind::Function,
                    "static func rank(_ id: String) -> Int",
                    31,
                    31
                ),
                (SymbolKind::Enum, "enum Phase", 34, 34),
                (
                    SymbolKind::Function,
                    "private func helper( a: Int, b: Int ) -> Int",
                    40,
                    45
                ),
            ]
        );
    }

    #[test]
    fn keeps_docs_and_access_level() {
        let symbols = extract(SOURCE);
        assert_eq!(
            symbols[1].doc.as_deref(),
            Some("One tool's share of the savings.")
        );
        assert_eq!(symbols[6].doc.as_deref(), Some("Moves to a page."));
        assert_eq!(symbols[3].visibility.as_deref(), Some("private"));
        assert_eq!(symbols[14].visibility.as_deref(), Some("private"));
        assert_eq!(symbols[4].visibility, None);
    }

    /// Each open type is scanned to its closing brace, so nesting has to stop somewhere.
    #[test]
    fn stops_following_absurd_nesting() {
        assert_eq!(extract(&"struct A {\n".repeat(100)).len(), MAX_NESTING);
        let deep = "struct A {\n".repeat(8) + "func f() {}\n" + &"}\n".repeat(8) + "struct B {}\n";
        assert_eq!(extract(&deep).len(), 10);
    }
}
