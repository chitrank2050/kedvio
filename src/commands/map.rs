//! Approximate module graphs from imports (or, for Swift, type references), file PageRank and bounded architectural digests.
mod imports;
mod lexer;
mod literals;
mod render;
mod resolve;

use crate::commands::{outline::SourceLanguage, pack};
use crate::core::error::KedvioError;
use lexer::{Kind, Token};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Controls workspace discovery and the complete digest budget.
#[derive(Debug, Clone)]
pub struct MapOptions {
    /// Workspace root; imports outside this root remain unlinked.
    pub dir: PathBuf,
    /// Positive maximum estimated tokens; CLI default is 500.
    pub max_tokens: usize,
    /// Positive per-file byte cap; oversized source files are omitted.
    pub max_file_size: u64,
    /// Emit a bounded machine-readable digest instead of text.
    pub json: bool,
}
/// A lexical public declaration header.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Declaration {
    /// Header without implementation, doc comments or initializer values.
    pub signature: String,
}
/// A source-file node ranked by incoming workspace dependencies.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ModuleNode {
    /// Workspace-relative path with targeted credential masking.
    pub path: String,
    /// PageRank score, normalized across the complete graph.
    pub rank: f64,
    /// Unique resolved dependency paths; unknown imports are absent. Swift files in one module
    /// don't import each other, so theirs are the files declaring the types they use.
    pub imports: Vec<String>,
    /// Recognized public or exported top-level declaration headers.
    pub symbols: Vec<Declaration>,
}
/// Full in-memory graph, before digest selection and omission.
#[derive(Debug, Clone)]
pub struct ModuleGraph {
    /// Nodes ordered by decreasing PageRank, with path ties deterministic.
    pub modules: Vec<ModuleNode>,
    /// Workspace-relative paths of source files left out for their size, credentials masked.
    pub oversized: Vec<String>,
}
/// What the graph needs from one file. Its tokens take about fifteen times the source's size, so
/// they are dropped before the next file is read.
struct SourceModule {
    path: String,
    language: SourceLanguage,
    imports: Vec<imports::Import>,
    /// Child modules and `use` bindings, for Rust only.
    children: Vec<String>,
    bindings: resolve::rust::Bindings,
    names: BTreeSet<String>,
    symbols: Vec<Declaration>,
}

/// Collects supported source files, resolves static imports and ranks module nodes.
/// This does not execute compilers or persist workspace content or metrics.
pub fn build_graph(options: &MapOptions) -> Result<ModuleGraph, KedvioError> {
    if options.max_tokens == 0 || options.max_file_size == 0 {
        return Err(KedvioError::Other(
            "Map size and token limits must be positive".into(),
        ));
    }
    let root = options.dir.canonicalize()?;
    if !root.is_dir() {
        return Err(KedvioError::Other("Map root must be a directory".into()));
    }
    let files = pack::traversal::collect_sources(&root, options.max_file_size)?;
    graph_from_files(files)
}

/// Builds an import graph from already scoped records, without filesystem access.
pub(crate) fn graph_from_files(files: Vec<pack::PackedFile>) -> Result<ModuleGraph, KedvioError> {
    let mut sources = Vec::new();
    let mut oversized = Vec::new();
    let mut tokens = Vec::new();
    for file in files {
        let language = SourceLanguage::from_path(Path::new(&file.rel_path));
        if language == SourceLanguage::Generic {
            continue;
        }
        if file.mode == pack::FileMode::Skipped {
            oversized.push(pack::redact_credentials(&file.rel_path)?);
        }
        if file.mode != pack::FileMode::Full {
            continue;
        }
        let content = pack::redact_source_credentials(&file.content)?;
        tokens = lexer::scan_into(&content, language, tokens);
        let (names, symbols) = declarations(&tokens, language)?;
        let (children, bindings) = if language == SourceLanguage::Rust {
            (
                resolve::rust_children(&tokens),
                resolve::rust::Bindings::parse(&tokens),
            )
        } else {
            Default::default()
        };
        sources.push(SourceModule {
            path: file.rel_path,
            language,
            imports: imports::extract(&tokens, language),
            children,
            bindings,
            names,
            symbols,
        });
    }
    let resolver = resolve::Resolver::new(&sources);
    let edges: Vec<Vec<usize>> = sources
        .iter()
        .enumerate()
        .map(|(from, module)| {
            let targets: BTreeSet<_> = module
                .imports
                .iter()
                .flat_map(|request| resolver.resolve(from, request))
                .filter(|&to| to != from)
                .collect();
            targets.into_iter().collect()
        })
        .collect();
    let ranks = pagerank(&edges);
    let paths: Vec<_> = sources
        .iter()
        .map(|s| pack::redact_credentials(&s.path))
        .collect::<Result<_, _>>()?;
    let mut modules: Vec<_> = sources
        .into_iter()
        .enumerate()
        .map(|(i, source)| ModuleNode {
            path: paths[i].clone(),
            rank: ranks[i],
            imports: edges[i].iter().map(|&to| paths[to].clone()).collect(),
            symbols: source.symbols,
        })
        .collect();
    modules.sort_by(|a, b| b.rank.total_cmp(&a.rank).then_with(|| a.path.cmp(&b.path)));
    Ok(ModuleGraph { modules, oversized })
}
/// Produces a bounded digest from already scoped source records.
pub fn digest_from_files(
    files: Vec<pack::PackedFile>,
    max_tokens: usize,
    json: bool,
) -> Result<String, KedvioError> {
    render::digest(&graph_from_files(files)?, max_tokens, json)
}
/// Prioritizes explicit focus files and their immediate verified import neighbors.
/// Existing PageRank values remain unchanged; this is structural selection, not semantic search.
pub fn build_focused_digest(
    options: &MapOptions,
    focus: &[PathBuf],
) -> Result<String, KedvioError> {
    if focus.len() > 128 {
        return Err(KedvioError::InvalidConfig(
            "At most 128 focus files are supported".into(),
        ));
    }
    let mut graph = build_graph(options)?;
    let root = options.dir.canonicalize()?;
    let mut focused = BTreeSet::new();
    for path in focus {
        let path = if path.is_absolute() {
            path.clone()
        } else {
            root.join(path)
        };
        let canonical = path.canonicalize()?;
        let relative = canonical.strip_prefix(&root).map_err(|_| {
            KedvioError::InvalidConfig("Focus file must be inside the workspace".into())
        })?;
        let relative = relative
            .to_str()
            .ok_or_else(|| KedvioError::NonUtf8 { path: path.clone() })?;
        let name = pack::redact_credentials(relative)?;
        if !graph.modules.iter().any(|module| module.path == name) {
            return Err(KedvioError::InvalidConfig(
                "Focus file is not an eligible supported workspace source".into(),
            ));
        }
        focused.insert(name);
    }
    let mut neighbors = BTreeSet::new();
    for module in &graph.modules {
        if focused.contains(&module.path) {
            neighbors.extend(module.imports.iter().cloned());
        }
        if module.imports.iter().any(|path| focused.contains(path)) {
            neighbors.insert(module.path.clone());
        }
    }
    graph.modules.sort_by_key(|module| {
        if focused.contains(&module.path) {
            0
        } else if neighbors.contains(&module.path) {
            1
        } else {
            2
        }
    });
    render::digest(&graph, options.max_tokens, options.json)
}

/// Writes a focused digest through the ordinary bounded map serializer.
pub fn run_focused(options: &MapOptions, focus: &[PathBuf]) -> Result<(), KedvioError> {
    let digest = build_focused_digest(options, focus)?;
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(crate::core::terminal::for_stdout(&digest).as_bytes())?;
    stdout.flush()?;
    Ok(())
}

fn pagerank(edges: &[Vec<usize>]) -> Vec<f64> {
    let n = edges.len();
    if n == 0 {
        return Vec::new();
    }
    let mut ranks = vec![1.0 / n as f64; n];
    for _ in 0..100 {
        let dangling: f64 = ranks
            .iter()
            .zip(edges)
            .filter(|(_, e)| e.is_empty())
            .map(|(r, _)| r)
            .sum();
        let mut next = vec![(0.15 + 0.85 * dangling) / n as f64; n];
        for (i, neighbors) in edges.iter().enumerate() {
            for &to in neighbors {
                next[to] += 0.85 * ranks[i] / neighbors.len() as f64;
            }
        }
        let delta: f64 = next.iter().zip(&ranks).map(|(a, b)| (a - b).abs()).sum();
        ranks = next;
        if delta < 1e-10 {
            break;
        }
    }
    ranks
}

fn declarations(
    tokens: &[Token],
    language: SourceLanguage,
) -> Result<(BTreeSet<String>, Vec<Declaration>), KedvioError> {
    let mut names = BTreeSet::new();
    let mut symbols = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Word || token.depth != 0 {
            continue;
        }
        let declares = if language == SourceLanguage::Swift {
            imports::declares_swift_type(&token.text)
                || matches!(token.text.as_str(), "func" | "extension")
        } else {
            matches!(
                token.text.as_str(),
                "fn" | "struct"
                    | "enum"
                    | "trait"
                    | "type"
                    | "const"
                    | "static"
                    | "mod"
                    | "function"
                    | "class"
                    | "interface"
                    | "def"
            )
        };
        if !declares {
            continue;
        }
        let Some(name) = tokens.get(i + 1).filter(|t| t.kind == Kind::Word) else {
            continue;
        };
        if language == SourceLanguage::Python
            && token.column != 0
            && !(token.text == "def"
                && tokens
                    .get(i.wrapping_sub(1))
                    .is_some_and(|t| t.text == "async" && t.column == 0))
        {
            continue;
        }
        let mut start = i;
        while start > 0
            && tokens[start - 1].line == token.line
            && !matches!(tokens[start - 1].text.as_str(), ";" | "}")
        {
            start -= 1;
        }
        let public = match language {
            SourceLanguage::Rust => tokens[start..i]
                .iter()
                .any(|t| t.text == "pub" && t.kind == Kind::Word),
            SourceLanguage::TypeScript | SourceLanguage::JavaScript => tokens[start..i]
                .iter()
                .any(|t| t.text == "export" && t.kind == Kind::Word),
            SourceLanguage::Python => !name.text.starts_with('_'),
            // Swift declarations are visible across their module unless marked private.
            SourceLanguage::Swift => !tokens[start..i]
                .iter()
                .any(|t| matches!(t.text.as_str(), "private" | "fileprivate")),
            SourceLanguage::Generic => false,
        };
        if language != SourceLanguage::Swift || public && imports::declares_swift_type(&token.text)
        {
            names.insert(name.text.clone());
        }
        if !public {
            continue;
        }
        let mut end = i + 2;
        while end < tokens.len()
            && tokens[end].line <= token.line + 12
            && !matches!(tokens[end].text.as_str(), "{" | ";")
            && (tokens[end].text != "="
                // `where T == Int` is part of the header, not an initializer.
                || tokens[end - 1].text == "="
                || tokens.get(end + 1).is_some_and(|next| next.text == "="))
        {
            if language == SourceLanguage::Python
                && (tokens[end].text == ":" || tokens[end].line > token.line)
            {
                break;
            }
            end += 1;
        }
        // A credential can hide from the filter behind the character before it, so tokens are
        // screened apart from each other first.
        let apart = tokens[start..end]
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let screened = pack::redact_source_credentials(&apart)?;
        let signature = if screened == apart {
            pack::redact_source_credentials(&join_header(&tokens[start..end]))?
        } else {
            screened
        };
        symbols.push(Declaration { signature });
    }
    Ok((names, symbols))
}

/// Whether the open list at the end of `header` holds one unnamed item, as in `(u8,`. The comma
/// makes that a Rust tuple; after any other list it means nothing.
fn is_one_tuple(header: &str) -> bool {
    let mut depth = 0_usize;
    for (index, ch) in header.char_indices().rev().skip(1) {
        match ch {
            // `->` and `=>` close nothing.
            '>' if header[..index].ends_with(['-', '=']) => {}
            ')' | ']' | '>' => depth += 1,
            '(' | '[' | '<' if depth == 0 => return ch == '(',
            '(' | '[' | '<' => depth -= 1,
            ',' | ':' if depth == 0 => return false,
            _ => {}
        }
    }
    false
}

/// Joins a declaration's tokens on one line, with spaces only where the source has them.
fn join_header(tokens: &[Token]) -> String {
    let mut header = String::new();
    let mut previous: Option<&Token> = None;
    for token in tokens {
        let closes = matches!(token.text.as_str(), ")" | "]" | ">");
        let spaced = previous.is_some_and(|before| {
            if before.line != token.line {
                // A list spread over lines reads as if it were written on one.
                if closes && header.ends_with(',') && !is_one_tuple(&header) {
                    header.pop();
                }
                !closes && !matches!(before.text.as_str(), "(" | "[" | "<")
            } else if before.kind == Kind::String {
                // The quotes are gone, so the end of the string is unknown.
                !closes && token.text != ","
            } else {
                before.column + before.text.len() != token.column
            }
        });
        if spaced {
            header.push(' ');
        }
        header.push_str(&token.text);
        previous = Some(token);
    }
    header
}
