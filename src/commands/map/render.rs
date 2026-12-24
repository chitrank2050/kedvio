//! Deterministic selection of complete entries under the serialized document budget.
use super::{Declaration, ModuleGraph};
use crate::{commands::pack::estimate_tokens, core::error::KedvioError};

#[derive(Clone, serde::Serialize)]
struct Entry {
    path: String,
    rank: f64,
    imports: Vec<String>,
    omitted_imports: usize,
    symbols: Vec<Declaration>,
    omitted_symbols: usize,
}
#[derive(serde::Serialize)]
struct Digest<'a> {
    schema_version: u32,
    kind: &'static str,
    total_modules: usize,
    omitted_modules: usize,
    modules: &'a [Entry],
    /// Source files left out for their size, and the first few of them.
    #[serde(skip_serializing_if = "is_zero")]
    oversized_files: usize,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    oversized_examples: &'a [String],
}
fn is_zero(count: &usize) -> bool {
    *count == 0
}
/// Source files left out for their size: how many, and the few that are named.
#[derive(Clone, Copy)]
struct Oversized<'a> {
    count: usize,
    examples: &'a [String],
}

/// The digest, with a note on oversized files when it fits in an eighth of the budget. The note
/// never costs the map itself: without room for both, it is left out.
pub(super) fn digest(
    graph: &ModuleGraph,
    budget: usize,
    json: bool,
) -> Result<String, KedvioError> {
    let none = Oversized {
        count: 0,
        examples: &[],
    };
    let total = graph.modules.len();
    let count = graph.oversized.len();
    if count > 0 {
        let bare = estimate_tokens(&serialize(&[], total, none, json)?);
        for named in (0..=count.min(3)).rev() {
            let note = Oversized {
                count,
                examples: &graph.oversized[..named],
            };
            let cost = estimate_tokens(&serialize(&[], total, note, json)?).saturating_sub(bare);
            if cost <= budget / 8 {
                if let Ok(digest) = select(graph, budget, note, json) {
                    return Ok(digest);
                }
                break;
            }
        }
    }
    select(graph, budget, none, json)
}

fn select(
    graph: &ModuleGraph,
    budget: usize,
    note: Oversized,
    json: bool,
) -> Result<String, KedvioError> {
    let mut entries = Vec::new();
    let total = graph.modules.len();
    let empty = serialize(&entries, total, note, json)?;
    if estimate_tokens(&empty) > budget {
        return Err(KedvioError::TokenBudgetExceeded {
            budget,
            estimated: estimate_tokens(&empty),
        });
    }
    let mut smallest = usize::MAX;
    for module in &graph.modules {
        let mut entry = Entry {
            path: module.path.clone(),
            rank: (module.rank * 1_000_000.0).round() / 1_000_000.0,
            imports: module.imports.iter().take(3).cloned().collect(),
            omitted_imports: module.imports.len().saturating_sub(3),
            symbols: module.symbols.iter().take(3).cloned().collect(),
            omitted_symbols: module.symbols.len().saturating_sub(3),
        };
        loop {
            entries.push(entry.clone());
            let candidate = serialize(&entries, total, note, json)?;
            if estimate_tokens(&candidate) <= budget {
                break;
            }
            entries.pop();
            if entry.symbols.pop().is_some() {
                entry.omitted_symbols += 1;
            } else if entry.imports.pop().is_some() {
                entry.omitted_imports += 1;
            } else {
                smallest = smallest.min(estimate_tokens(&candidate));
                break;
            }
        }
    }
    if total > 0 && entries.is_empty() {
        return Err(KedvioError::TokenBudgetExceeded {
            budget,
            estimated: smallest,
        });
    }
    serialize(&entries, total, note, json)
}
fn serialize(
    entries: &[Entry],
    total: usize,
    note: Oversized,
    json: bool,
) -> Result<String, KedvioError> {
    let digest = Digest {
        schema_version: 1,
        kind: "approximate_module_map",
        total_modules: total,
        omitted_modules: total - entries.len(),
        modules: entries,
        oversized_files: note.count,
        oversized_examples: note.examples,
    };
    if json {
        return Ok(serde_json::to_string_pretty(&digest)? + "\n");
    }
    let mut out = format!(
        "Approximate module map: {} shown, {} omitted ({} total).\n",
        entries.len(),
        total - entries.len(),
        total
    );
    if note.count > 0 {
        out.push_str(&format!(
            "Left out {} source file{} too large to read",
            note.count,
            if note.count == 1 { "" } else { "s" }
        ));
        if !note.examples.is_empty() {
            out.push_str(&format!(": {}", serde_json::to_string(note.examples)?));
            if note.count > note.examples.len() {
                out.push_str(&format!(" +{} more", note.count - note.examples.len()));
            }
        }
        out.push('\n');
    }
    for entry in entries {
        let path = serde_json::to_string(&entry.path)?;
        out.push_str(&format!("{path} rank={:.6}\n", entry.rank));
        for symbol in &entry.symbols {
            out.push_str(&format!("  {}\n", symbol.signature));
        }
        if entry.omitted_symbols > 0 {
            out.push_str(&format!(
                "  +{} declarations omitted\n",
                entry.omitted_symbols
            ));
        }
        if !entry.imports.is_empty() {
            out.push_str(&format!(
                "  imports: {}\n",
                serde_json::to_string(&entry.imports)?
            ));
        }
        if entry.omitted_imports > 0 {
            out.push_str(&format!("  +{} imports omitted\n", entry.omitted_imports));
        }
    }
    Ok(out)
}
