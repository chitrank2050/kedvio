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
}
pub(super) fn digest(
    graph: &ModuleGraph,
    budget: usize,
    json: bool,
) -> Result<String, KedvioError> {
    let mut entries = Vec::new();
    let total = graph.modules.len();
    let empty = serialize(&entries, total, json)?;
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
            let candidate = serialize(&entries, total, json)?;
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
    serialize(&entries, total, json)
}
fn serialize(entries: &[Entry], total: usize, json: bool) -> Result<String, KedvioError> {
    let digest = Digest {
        schema_version: 1,
        kind: "approximate_module_map",
        total_modules: total,
        omitted_modules: total - entries.len(),
        modules: entries,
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
