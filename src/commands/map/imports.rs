//! Static import requests; resolution and graph linking happen separately.
use super::lexer::{Kind, Token};
use crate::commands::outline::SourceLanguage;
use std::collections::BTreeSet;

#[derive(Debug)]
pub(super) enum Import {
    Rust(Vec<String>),
    Script(String),
    Python {
        module: String,
        names: Vec<String>,
    },
    /// A type name used in Swift code.
    SwiftType(String),
}

pub(super) fn declares_swift_type(keyword: &str) -> bool {
    matches!(
        keyword,
        "struct" | "class" | "actor" | "enum" | "protocol" | "typealias"
    )
}

/// Type names a Swift file uses but doesn't declare itself, at any depth.
///
/// Types are capitalized by convention, which separates them from functions, properties and
/// cases. A name after a dot belongs to whatever precedes it, so `Outer.Row` isn't a `Row`.
fn swift_types(tokens: &[Token]) -> Vec<Import> {
    let mut used = BTreeSet::new();
    let mut declared = BTreeSet::new();
    for (i, token) in tokens.iter().enumerate() {
        let previous = i.checked_sub(1).map_or("", |p| tokens[p].text.as_str());
        if token.kind != Kind::Word
            || previous == "."
            || !token.text.starts_with(|c: char| c.is_ascii_uppercase())
        {
            continue;
        }
        if declares_swift_type(previous) || previous == "associatedtype" {
            declared.insert(&token.text);
        } else {
            used.insert(&token.text);
        }
    }
    used.difference(&declared)
        .map(|name| Import::SwiftType((*name).clone()))
        .collect()
}

pub(super) fn extract(tokens: &[Token], language: SourceLanguage) -> Vec<Import> {
    if language == SourceLanguage::Swift {
        return swift_types(tokens);
    }
    let mut imports = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i];
        if token.kind != Kind::Word || token.depth != 0 {
            i += 1;
            continue;
        }
        match language {
            SourceLanguage::Rust if token.text == "use" => {
                if let Some(end) = tokens[i + 1..].iter().position(|t| t.text == ";") {
                    let end = i + 1 + end;
                    if let Some(paths) = rust_paths(&tokens[i + 1..end], Vec::new()) {
                        imports.extend(paths.into_iter().map(Import::Rust));
                    }
                    i = end;
                } else {
                    break; // Nothing after this ends either.
                }
            }
            SourceLanguage::TypeScript | SourceLanguage::JavaScript
                if token.text == "import" || token.text == "export" =>
            {
                if let Some(path) = script_request(tokens, i) {
                    imports.push(Import::Script(path));
                }
            }
            SourceLanguage::Python
                if token.column == 0 && (token.text == "import" || token.text == "from") =>
            {
                let end = statement_end(tokens, i);
                let statement = &tokens[i + 1..end];
                if token.text == "import" {
                    for part in statement.split(|t| t.text == ",") {
                        let before_alias = part
                            .iter()
                            .position(|t| t.text == "as")
                            .unwrap_or(part.len());
                        if let Some(module) = python_path(&part[..before_alias]) {
                            imports.push(Import::Python {
                                module,
                                names: Vec::new(),
                            });
                        }
                    }
                } else if let Some(at) = statement
                    .iter()
                    .position(|t| t.text == "import" && t.kind == Kind::Word)
                {
                    if let Some(module) = python_path(&statement[..at]) {
                        let names = statement[at + 1..]
                            .split(|t| t.text == ",")
                            .filter_map(|part| {
                                part.iter()
                                    .find(|t| t.kind == Kind::Word || t.text == "*")
                                    .map(|t| t.text.clone())
                            })
                            .collect();
                        imports.push(Import::Python { module, names });
                    }
                }
                i = end.saturating_sub(1).max(i);
            }
            _ => {}
        }
        i += 1;
    }
    imports
}

fn script_request(tokens: &[Token], start: usize) -> Option<String> {
    let previous = start.checked_sub(1).and_then(|i| tokens.get(i));
    if previous
        .is_some_and(|t| t.line == tokens[start].line && !matches!(t.text.as_str(), ";" | "}"))
    {
        return None;
    }
    let next = tokens.get(start + 1)?;
    if tokens[start].text == "import" {
        if next.kind == Kind::String {
            return Some(next.text.clone());
        }
        if matches!(next.text.as_str(), "(" | ".") {
            return None;
        }
    } else if !matches!(next.text.as_str(), "{" | "*" | "type") {
        return None;
    }
    for i in start + 1..tokens.len() {
        let token = &tokens[i];
        if token.depth == 0
            && (token.text == ";"
                || i > start + 1
                    && token.kind == Kind::Word
                    && matches!(
                        token.text.as_str(),
                        "import" | "export" | "const" | "let" | "var" | "function" | "class"
                    ))
        {
            return None;
        }
        if token.depth == 0 && token.text == "from" && token.kind == Kind::Word {
            return tokens
                .get(i + 1)
                .filter(|t| t.kind == Kind::String)
                .map(|t| t.text.clone());
        }
    }
    None
}

fn statement_end(tokens: &[Token], start: usize) -> usize {
    let mut parens: usize = 0;
    let mut braces: usize = 0;
    for i in start + 1..tokens.len() {
        let t = &tokens[i];
        if t.text == ";"
            || i > start + 1
                && t.line > tokens[i - 1].line
                && parens == 0
                && braces == 0
                && !matches!(tokens[i - 1].text.as_str(), "from" | "import" | ",")
        {
            return i;
        }
        match t.text.as_str() {
            "(" => parens += 1,
            ")" => parens = parens.saturating_sub(1),
            "{" => braces += 1,
            "}" => braces = braces.saturating_sub(1),
            _ => {}
        }
    }
    tokens.len()
}
fn python_path(tokens: &[Token]) -> Option<String> {
    if tokens.is_empty() || tokens.iter().any(|t| t.kind != Kind::Word && t.text != ".") {
        return None;
    }
    Some(tokens.iter().map(|t| t.text.as_str()).collect())
}

fn rust_paths(tokens: &[Token], mut prefix: Vec<String>) -> Option<Vec<Vec<String>>> {
    if tokens.iter().filter(|t| t.text == "{").count() > 32 {
        return None;
    }
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        if t.text == "{" {
            if tokens.last()?.text != "}" {
                return None;
            }
            let inner = &tokens[i + 1..tokens.len() - 1];
            // Every member copies the path so far.
            let members = inner.iter().filter(|token| token.text == ",").count() + 1;
            if members * prefix.iter().map(String::len).sum::<usize>() > 1024 * 1024 {
                return None;
            }
            let mut depth: usize = 0;
            let mut begin = 0;
            let mut paths = Vec::new();
            for j in 0..=inner.len() {
                if j == inner.len() || inner[j].text == "," && depth == 0 {
                    if j > begin {
                        paths.extend(rust_paths(&inner[begin..j], prefix.clone())?);
                    }
                    begin = j + 1;
                } else if inner[j].text == "{" {
                    depth += 1;
                } else if inner[j].text == "}" {
                    depth = depth.saturating_sub(1);
                }
            }
            return Some(paths);
        }
        if t.text == "as" {
            return (i + 2 == tokens.len() && tokens[i + 1].kind == Kind::Word)
                .then_some(vec![prefix]);
        }
        if t.kind == Kind::Word || t.text == "*" {
            if t.text != "self" || prefix.is_empty() {
                prefix.push(t.text.clone());
            }
            i += 1;
            if i < tokens.len() && tokens[i].text == ":" {
                if tokens.get(i + 1)?.text != ":" {
                    return None;
                }
                i += 2;
            } else if i < tokens.len() && tokens[i].text != "as" {
                return None;
            }
        } else {
            return None;
        }
    }
    (!prefix.is_empty()).then_some(vec![prefix])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `use` words with no `;` must be scanned once, not once per word.
    #[test]
    fn unterminated_rust_imports_stay_linear() {
        let source = "use a::b;\n".to_string() + &"use ".repeat(60_000);
        let tokens = super::super::lexer::scan(&source, SourceLanguage::Rust);
        let started = std::time::Instant::now();
        assert_eq!(extract(&tokens, SourceLanguage::Rust).len(), 1);
        assert!(
            started.elapsed().as_secs() < 2,
            "took {:?}",
            started.elapsed()
        );
    }
}
