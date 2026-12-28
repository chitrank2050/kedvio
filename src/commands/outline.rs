//! Lexical-structural symbol outline extraction (`kedvio outline`).
//!
//! Generates compact symbol outlines (types, functions, classes, signatures)
//! with line number annotations to enable LLM agents to inspect high-level code structure
//! without loading thousands of lines of implementation bodies into context.
//! Uses declaration prefixes and brace/indentation tracking, not an AST grammar parser.
//! Braces inside strings, character literals and comments are skipped when matching spans.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

mod scan;
mod swift;

use scan::{Dialect, Scanner};

/// Recognized programming language for outline extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceLanguage {
    /// Rust source code (`.rs`).
    Rust,
    /// TypeScript source code (`.ts`, `.tsx`).
    TypeScript,
    /// JavaScript source code (`.js`, `.jsx`, `.mjs`, `.cjs`).
    JavaScript,
    /// Python source code (`.py`).
    Python,
    /// Swift source code (`.swift`).
    Swift,
    /// Unrecognized source or configuration format.
    Generic,
}

impl SourceLanguage {
    /// Detects language from file extension.
    #[must_use]
    pub fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|s| s.to_str()).unwrap_or("") {
            "rs" => Self::Rust,
            "ts" | "tsx" => Self::TypeScript,
            "js" | "jsx" | "mjs" | "cjs" => Self::JavaScript,
            "py" => Self::Python,
            "swift" => Self::Swift,
            _ => Self::Generic,
        }
    }
}

/// Category of extracted symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    /// Function or method declaration.
    Function,
    /// Struct, class, or object type definition.
    Type,
    /// Enum definition.
    Enum,
    /// Interface or protocol definition.
    Interface,
    /// Trait definition.
    Trait,
    /// Implementation block (`impl ...`).
    Impl,
    /// Module declaration.
    Module,
    /// Import or dependency declaration.
    Import,
    /// Constant or static declaration.
    Constant,
}

/// One extracted symbol item with line boundaries and signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolItem {
    /// Starting line in source file (1-indexed).
    pub start_line: usize,
    /// Ending line in source file (1-indexed, inclusive).
    pub end_line: usize,
    /// Kind of symbol.
    pub kind: SymbolKind,
    /// Visibility modifier (`pub`, `export`, etc.), if present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    /// Clean, single-line signature or type declaration.
    pub signature: String,
    /// Optional concise doc comment summary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

/// Output of symbol outline analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutlineResult {
    /// Path of the analyzed file.
    pub file_path: String,
    /// Detected source language.
    pub language: SourceLanguage,
    /// Total line count of the source file.
    pub total_lines: usize,
    /// Total byte size of the source file.
    pub total_bytes: usize,
    /// Extracted symbols.
    pub symbols: Vec<SymbolItem>,
}

impl OutlineResult {
    /// Formats the outline into a human-readable and agent-friendly text summary.
    #[must_use]
    pub fn render_text(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            &mut out,
            "Outline for {} ({} lines, {:.1} KB, {:?}):",
            self.file_path,
            self.total_lines,
            (self.total_bytes as f64) / 1024.0,
            self.language
        );
        let _ = writeln!(&mut out);

        if self.symbols.is_empty() {
            let _ = writeln!(&mut out, "  (No high-level symbols found)");
            return out;
        }

        for item in &self.symbols {
            if let Some(doc) = &item.doc {
                let _ = writeln!(&mut out, "  /// {doc}");
            }
            let _ = writeln!(
                &mut out,
                "  L{:0>3}-L{:0>3}: {}",
                item.start_line, item.end_line, item.signature
            );
        }

        out
    }
}

/// Extracts symbol outline for arbitrary source code text.
#[must_use]
pub fn extract_outline(file_path: &str, content: &str) -> OutlineResult {
    let path = Path::new(file_path);
    let language = SourceLanguage::from_path(path);
    let total_lines = content.lines().count();
    let total_bytes = content.len();

    let symbols = match language {
        SourceLanguage::Rust => extract_rust_outline(content),
        SourceLanguage::TypeScript | SourceLanguage::JavaScript => extract_ts_js_outline(content),
        SourceLanguage::Python => extract_python_outline(content),
        SourceLanguage::Swift => swift::extract(content),
        SourceLanguage::Generic => extract_generic_outline(content),
    };

    OutlineResult {
        file_path: file_path.to_string(),
        language,
        total_lines,
        total_bytes,
        symbols,
    }
}

/// Extracts outline from Rust source code.
fn extract_rust_outline(content: &str) -> Vec<SymbolItem> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    let mut pending_doc: Option<String> = None;

    while i < lines.len() {
        let line = lines[i].trim();

        // Capture doc comments
        if line.starts_with("///") || line.starts_with("//!") {
            let doc_text = line
                .trim_start_matches("///")
                .trim_start_matches("//!")
                .trim();
            if !doc_text.is_empty() {
                if let Some(ref mut existing) = pending_doc {
                    existing.push(' ');
                    existing.push_str(doc_text);
                } else {
                    pending_doc = Some(doc_text.to_string());
                }
            }
            i += 1;
            continue;
        }

        // Ignore standard comments and attributes
        if line.starts_with("//") || line.starts_with("#[") || line.is_empty() {
            i += 1;
            continue;
        }

        // Check for symbol starters
        let (visibility, item) = split_rust_visibility(line);
        let stripped = item.strip_prefix("unsafe ").unwrap_or(item);

        let kind = if is_rust_function(item) {
            Some(SymbolKind::Function)
        } else if stripped.starts_with("struct ") {
            Some(SymbolKind::Type)
        } else if stripped.starts_with("enum ") {
            Some(SymbolKind::Enum)
        } else if stripped.starts_with("trait ") {
            Some(SymbolKind::Trait)
        } else if stripped.starts_with("impl ") || stripped.starts_with("impl<") {
            Some(SymbolKind::Impl)
        } else if stripped.starts_with("type ") {
            Some(SymbolKind::Type)
        } else if stripped.starts_with("mod ") {
            Some(SymbolKind::Module)
        } else if stripped.starts_with("const ") || stripped.starts_with("static ") {
            Some(SymbolKind::Constant)
        } else if stripped.starts_with("use ") {
            Some(SymbolKind::Import)
        } else {
            None
        };

        if let Some(kind) = kind {
            let start_line = i + 1;
            let (end_line, body, mut signature) = collect_symbol_span(&lines, i, Dialect::Rust);
            if kind == SymbolKind::Import {
                // The braces of a `use` hold the imported names, not a body.
                let parts: Vec<&str> = lines[i..end_line].iter().map(|l| l.trim()).collect();
                signature = join_signature(&parts);
            }
            symbols.push(SymbolItem {
                start_line,
                end_line,
                kind,
                visibility: visibility.map(str::to_string),
                signature,
                doc: pending_doc.take(),
            });
            // An `impl` is searched for its items, from the line after its opening brace.
            i = match body {
                Some(body) if kind == SymbolKind::Impl => body,
                _ => end_line,
            };
            continue;
        }

        pending_doc = None;
        i += 1;
    }

    symbols
}

/// Splits `pub`, `pub(crate)` or another restricted visibility from the item after it.
fn split_rust_visibility(line: &str) -> (Option<&str>, &str) {
    let Some(rest) = line.strip_prefix("pub") else {
        return (None, line);
    };
    let end = if rest.starts_with('(') {
        rest.find(')').map(|close| "pub".len() + close + 1)
    } else {
        rest.starts_with(' ').then_some("pub".len())
    };
    end.map_or((None, line), |end| {
        (Some(&line[..end]), line[end..].trim_start())
    })
}

/// Whether an item is a function, whatever qualifiers come before `fn`.
fn is_rust_function(item: &str) -> bool {
    item.split_whitespace().find(|word| {
        !matches!(*word, "const" | "async" | "unsafe" | "extern") && !word.starts_with('"')
    }) == Some("fn")
}

/// Collects a declaration's end line, the line its body opens on, and its signature.
///
/// The signature runs to the body's opening brace, or to a terminating `;` for a declaration
/// without a body. Brackets, strings, character literals and comments are tracked by the
/// [`Scanner`], so a brace inside a literal or comment does not end the span.
fn collect_symbol_span(
    lines: &[&str],
    start_idx: usize,
    dialect: Dialect,
) -> (usize, Option<usize>, String) {
    let mut scanner = Scanner::new(dialect);
    let mut sig_parts: Vec<&str> = Vec::new();
    let mut nesting = 0usize;
    let mut body: Option<usize> = None;
    let mut body_line = None;

    for (idx, line) in lines.iter().enumerate().skip(start_idx) {
        for (offset, ch) in scanner.delimiters(line) {
            match (body, ch) {
                (None, '(' | '[') => nesting += 1,
                (None, '{') if nesting > 0 => nesting += 1,
                (None, ')' | ']' | '}') => nesting = nesting.saturating_sub(1),
                (None, '{') => {
                    sig_parts.push(line[..offset].trim());
                    body = Some(1);
                    body_line = Some(idx + 1);
                }
                (None, ';') if nesting == 0 => {
                    sig_parts.push(line[..=offset].trim());
                    return (idx + 1, None, join_signature(&sig_parts));
                }
                (Some(depth), '{') => body = Some(depth + 1),
                (Some(depth), '}') => {
                    if depth == 1 {
                        return (idx + 1, body_line, join_signature(&sig_parts));
                    }
                    body = Some(depth - 1);
                }
                _ => {}
            }
        }
        if body.is_none() {
            sig_parts.push(line.trim());
        }
    }

    (lines.len(), body_line, join_signature(&sig_parts))
}

fn join_signature(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Extracts outline from TypeScript and JavaScript source code.
fn extract_ts_js_outline(content: &str) -> Vec<SymbolItem> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;
    let mut pending_doc: Option<String> = None;

    while i < lines.len() {
        let line = lines[i].trim();

        // Capture JSDoc comments
        if line.starts_with("/**") || line.starts_with("*") {
            let doc_text = line
                .trim_end_matches("*/")
                .trim_start_matches("/**")
                .trim_start_matches('*')
                .trim();
            if !doc_text.is_empty() && !doc_text.starts_with('@') {
                if let Some(ref mut existing) = pending_doc {
                    existing.push(' ');
                    existing.push_str(doc_text);
                } else {
                    pending_doc = Some(doc_text.to_string());
                }
            }
            i += 1;
            continue;
        }

        if line.starts_with("//") || line.is_empty() {
            i += 1;
            continue;
        }

        let is_export = line.starts_with("export ");
        let stripped = if is_export {
            line.trim_start_matches("export ")
                .trim_start_matches("default ")
                .trim_start()
        } else {
            line
        };

        let kind = if stripped.starts_with("function ") || stripped.starts_with("async function ") {
            Some(SymbolKind::Function)
        } else if stripped.starts_with("class ") {
            Some(SymbolKind::Type)
        } else if stripped.starts_with("interface ") {
            Some(SymbolKind::Interface)
        } else if stripped.starts_with("type ") {
            Some(SymbolKind::Type)
        } else if stripped.starts_with("enum ") {
            Some(SymbolKind::Enum)
        } else if line.starts_with("import ") {
            Some(SymbolKind::Import)
        } else if is_export
            && (stripped.starts_with("const ")
                || stripped.starts_with("let ")
                || stripped.starts_with("var "))
        {
            if stripped.contains("=>") {
                Some(SymbolKind::Function)
            } else {
                Some(SymbolKind::Constant)
            }
        } else {
            None
        };

        if let Some(kind) = kind {
            let start_line = i + 1;
            let (end_line, _, signature) = collect_symbol_span(&lines, i, Dialect::Script);
            symbols.push(SymbolItem {
                start_line,
                end_line,
                kind,
                visibility: if is_export {
                    Some("export".to_string())
                } else {
                    None
                },
                signature,
                doc: pending_doc.take(),
            });
            i = end_line;
            continue;
        }

        pending_doc = None;
        i += 1;
    }

    symbols
}

/// Extracts outline from Python source code.
fn extract_python_outline(content: &str) -> Vec<SymbolItem> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let raw_line = lines[i];
        let trimmed = raw_line.trim();

        if trimmed.starts_with('#') || trimmed.is_empty() {
            i += 1;
            continue;
        }

        let is_def = trimmed.starts_with("def ") || trimmed.starts_with("async def ");
        let is_class = trimmed.starts_with("class ");
        let is_import = trimmed.starts_with("import ") || trimmed.starts_with("from ");

        let kind = if is_def {
            Some(SymbolKind::Function)
        } else if is_class {
            Some(SymbolKind::Type)
        } else if is_import {
            Some(SymbolKind::Import)
        } else {
            None
        };

        if let Some(kind) = kind {
            let start_line = i + 1;
            let indent = raw_line.len() - raw_line.trim_start().len();
            let signature = trimmed.trim_end_matches(':').trim().to_string();

            // Find end line by checking subsequent line indentations
            let mut end_line = start_line;
            let mut j = i + 1;
            while j < lines.len() {
                let next_raw = lines[j];
                let next_trim = next_raw.trim();
                if next_trim.is_empty() || next_trim.starts_with('#') {
                    j += 1;
                    continue;
                }
                let next_indent = next_raw.len() - next_raw.trim_start().len();
                if next_indent <= indent {
                    break;
                }
                end_line = j + 1;
                j += 1;
            }

            symbols.push(SymbolItem {
                start_line,
                end_line,
                kind,
                visibility: None,
                signature,
                doc: None,
            });
            i = if end_line > start_line {
                end_line
            } else {
                i + 1
            };
            continue;
        }

        i += 1;
    }

    symbols
}

/// Generic outline for unrecognized file types: Markdown-style headings and `==` markers.
///
/// Comment lines are not structure, so `//` lines are not listed.
fn extract_generic_outline(content: &str) -> Vec<SymbolItem> {
    let mut symbols = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || trimmed.starts_with("==") {
            symbols.push(SymbolItem {
                start_line: idx + 1,
                end_line: idx + 1,
                kind: SymbolKind::Module,
                visibility: None,
                signature: trimmed.to_string(),
                doc: None,
            });
        }
    }
    symbols
}

/// The largest file `kedvio outline` reads.
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// Executes the `kedvio outline` command.
///
/// # Errors
///
/// Returns [`KedvioError`] if file reading or rendering fails.
pub fn run(
    paths: &KedvioPaths,
    target_file: &Path,
    types_only: bool,
    json: bool,
) -> Result<(), KedvioError> {
    if !target_file.exists() {
        return Err(KedvioError::Other(format!(
            "Target file '{}' does not exist",
            target_file.display()
        )));
    }

    let metadata = fs::metadata(target_file)?;
    if !metadata.is_file() {
        return Err(KedvioError::Other(format!(
            "Target '{}' is not a regular file",
            target_file.display()
        )));
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Err(KedvioError::Other(format!(
            "Target file '{}' is larger than 16 MiB",
            target_file.display()
        )));
    }

    let content = fs::read_to_string(target_file)?;
    let file_str = target_file.to_string_lossy().to_string();
    let mut outline = extract_outline(&file_str, &content);

    if types_only {
        outline.symbols.retain(|s| {
            matches!(
                s.kind,
                SymbolKind::Type | SymbolKind::Enum | SymbolKind::Interface | SymbolKind::Trait
            )
        });
    }

    let output_bytes = if json {
        let json_str = serde_json::to_string_pretty(&outline)?;
        let bytes = json_str.len() as u64;
        println!("{json_str}");
        bytes
    } else {
        let text = outline.render_text();
        let bytes = text.len() as u64;
        print!("{text}");
        bytes
    };

    let input_bytes = content.len() as u64;
    if let Ok(timestamp) =
        time::OffsetDateTime::now_utc().format(&time::format_description::well_known::Rfc3339)
    {
        let client_name = detect_active_client();
        crate::metrics::MetricsLedger::record_best_effort_if_enabled(
            &paths.metrics,
            &paths.metrics_lock,
            crate::metrics::MetricEvent {
                timestamp,
                client: client_name,
                source: "outline".to_string(),
                tool: Some("outline".to_string()),
                command_category: Some("symbol_outline".to_string()),
                input_bytes,
                output_bytes,
                measured_input_tokens: None,
                measured_output_tokens: None,
                failed_open: false,
                duration_ms: None,
                tool_failed: None,
            },
        );
    }

    Ok(())
}

fn detect_active_client() -> String {
    if let Ok(client) = std::env::var("KEDVIO_CLIENT") {
        if !client.trim().is_empty() {
            return client;
        }
    }
    if std::env::var("CLAUDECODE").is_ok()
        || std::env::var("CLAUDE_CODE_ENTRYPOINT").is_ok()
        || std::env::var("CLAUDE_PROJECT_DIR").is_ok()
    {
        return "claude".to_string();
    }
    if std::env::var("OPENCODE").is_ok()
        || std::env::var("OPENCODE_PID").is_ok()
        || std::env::var("OPENCODE_PROJECT_DIR").is_ok()
    {
        return "opencode".to_string();
    }
    if std::env::var("CODEX_HOME").is_ok()
        || std::env::var("CODEX_CLI_PATH").is_ok()
        || std::env::var("CODEX_THREAD_ID").is_ok()
        || std::env::var("CODEX_SESSION_ID").is_ok()
    {
        return "codex".to_string();
    }
    "cli".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_rust_outline() {
        let rust_src = r#"
/// Service status representation.
#[derive(Debug, Clone)]
pub enum ServiceState {
    Active,
    Inactive,
}

/// Main worker client.
pub struct WorkerClient {
    pub id: u64,
}

impl WorkerClient {
    /// Connects to server.
    pub fn connect(addr: &str) -> Result<Self, ()> {
        Ok(Self { id: 1 })
    }
}

fn private_helper() {
    println!("internal");
}
"#;

        let outline = extract_outline("src/worker.rs", rust_src);
        assert_eq!(outline.language, SourceLanguage::Rust);
        assert_eq!(outline.symbols.len(), 5);

        assert_eq!(outline.symbols[0].kind, SymbolKind::Enum);
        assert_eq!(outline.symbols[0].signature, "pub enum ServiceState");
        assert_eq!(
            outline.symbols[0].doc.as_deref(),
            Some("Service status representation.")
        );

        assert_eq!(outline.symbols[1].kind, SymbolKind::Type);
        assert_eq!(outline.symbols[1].signature, "pub struct WorkerClient");

        assert_eq!(outline.symbols[2].kind, SymbolKind::Impl);
        assert_eq!(outline.symbols[2].signature, "impl WorkerClient");

        assert_eq!(outline.symbols[3].kind, SymbolKind::Function);
        assert_eq!(
            outline.symbols[3].signature,
            "pub fn connect(addr: &str) -> Result<Self, ()>"
        );
    }

    #[test]
    fn test_extract_ts_outline() {
        let ts_src = r#"
import { useState } from 'react';

/** User profile shape. */
export interface UserProfile {
    id: string;
    name: string;
}

export function fetchUser(id: string): Promise<UserProfile> {
    return Promise.resolve({ id, name: 'Alice' });
}
"#;

        let outline = extract_outline("src/api.ts", ts_src);
        assert_eq!(outline.language, SourceLanguage::TypeScript);
        assert_eq!(outline.symbols.len(), 3);

        assert_eq!(outline.symbols[0].kind, SymbolKind::Import);
        assert_eq!(outline.symbols[1].kind, SymbolKind::Interface);
        assert_eq!(outline.symbols[1].signature, "export interface UserProfile");
        assert_eq!(
            outline.symbols[1].doc.as_deref(),
            Some("User profile shape.")
        );

        assert_eq!(outline.symbols[2].kind, SymbolKind::Function);
        assert_eq!(
            outline.symbols[2].signature,
            "export function fetchUser(id: string): Promise<UserProfile>"
        );
    }

    #[test]
    fn test_extract_python_outline() {
        let py_src = r#"
import os
import sys

class DataProcessor:
    def __init__(self, name: str):
        self.name = name

    def process(self, data: list) -> int:
        return len(data)
"#;

        let outline = extract_outline("processor.py", py_src);
        assert_eq!(outline.language, SourceLanguage::Python);
        assert!(!outline.symbols.is_empty());

        assert_eq!(outline.symbols[0].kind, SymbolKind::Import);
        assert_eq!(outline.symbols[1].kind, SymbolKind::Import);
        assert_eq!(outline.symbols[2].kind, SymbolKind::Type);
        assert_eq!(outline.symbols[2].signature, "class DataProcessor");
    }

    #[test]
    fn rust_braces_in_char_literals_do_not_end_spans() {
        let code = r#"fn first(c: char) -> bool {
    matches!(c, '{' | '}') || "}".is_empty()
}

pub fn second() {}
"#;
        let outline = extract_outline("lib.rs", code);
        let spans: Vec<(usize, usize)> = outline
            .symbols
            .iter()
            .map(|s| (s.start_line, s.end_line))
            .collect();
        assert_eq!(spans, vec![(1, 3), (5, 5)]);
    }

    #[test]
    fn rust_outline_keeps_every_visibility_and_qualifier() {
        let code = r#"use std::path::{Path, PathBuf};
pub(crate) use crate::core::Error;

pub(crate) struct Store {}

impl Store {
    /// Finds every entry.
    pub(crate) fn all(&self) -> usize {
        0
    }

    pub(in crate::state) fn forget(
        &self,
        name: &str,
    ) -> bool {
        name.is_empty()
    }

    pub const fn empty() -> Self {
        Self {}
    }
}

pub(super) const LIMIT: usize = 3;
unsafe fn raw() {}
pub unsafe extern "C" fn exported() {}
unsafe impl Send for Store {}
fn public_looking() {}
"#;
        let symbols = extract_outline("src/store.rs", code).symbols;
        let found: Vec<_> = symbols
            .iter()
            .map(|s| (s.kind, s.visibility.as_deref(), s.signature.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                (SymbolKind::Import, None, "use std::path::{Path, PathBuf};"),
                (
                    SymbolKind::Import,
                    Some("pub(crate)"),
                    "pub(crate) use crate::core::Error;"
                ),
                (
                    SymbolKind::Type,
                    Some("pub(crate)"),
                    "pub(crate) struct Store"
                ),
                (SymbolKind::Impl, None, "impl Store"),
                (
                    SymbolKind::Function,
                    Some("pub(crate)"),
                    "pub(crate) fn all(&self) -> usize"
                ),
                (
                    SymbolKind::Function,
                    Some("pub(in crate::state)"),
                    "pub(in crate::state) fn forget( &self, name: &str, ) -> bool"
                ),
                (
                    SymbolKind::Function,
                    Some("pub"),
                    "pub const fn empty() -> Self"
                ),
                (
                    SymbolKind::Constant,
                    Some("pub(super)"),
                    "pub(super) const LIMIT: usize = 3;"
                ),
                (SymbolKind::Function, None, "unsafe fn raw()"),
                (
                    SymbolKind::Function,
                    Some("pub"),
                    "pub unsafe extern \"C\" fn exported()"
                ),
                (SymbolKind::Impl, None, "unsafe impl Send for Store"),
                (SymbolKind::Function, None, "fn public_looking()"),
            ]
        );
        assert_eq!(symbols[4].doc.as_deref(), Some("Finds every entry."));
    }

    #[test]
    fn swift_is_detected_and_outlined() {
        let outline = extract_outline(
            "View.swift",
            "import SwiftUI\n\nstruct A {\n    func b() {}\n}\n",
        );
        assert_eq!(outline.language, SourceLanguage::Swift);
        assert_eq!(outline.symbols.len(), 3);
    }

    #[test]
    fn generic_outline_skips_comment_lines() {
        let outline = extract_outline("notes.txt", "// a comment\n# Heading\n== Section\n");
        let found: Vec<&str> = outline
            .symbols
            .iter()
            .map(|s| s.signature.as_str())
            .collect();
        assert_eq!(found, vec!["# Heading", "== Section"]);
    }
}
