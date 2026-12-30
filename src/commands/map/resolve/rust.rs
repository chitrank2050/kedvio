//! Bounded forwarding of explicit imports inside a known Rust module tree.
use super::{Resolver, RustTree};
use crate::commands::map::lexer::{Kind, Token};
use std::collections::{BTreeMap, BTreeSet};

const MAX_BINDING_HOPS: usize = 16;
type Binding = (Vec<String>, String);

#[derive(Default)]
pub(in crate::commands::map) struct Bindings {
    named: BTreeMap<String, Vec<Option<Vec<String>>>>,
    uncertain: bool,
}
impl Bindings {
    pub(in crate::commands::map) fn parse(tokens: &[Token]) -> Self {
        Self::parse_observed(tokens, || {})
    }

    fn parse_observed(tokens: &[Token], mut inspected: impl FnMut()) -> Self {
        let mut result = Self::default();
        let mut i = 0;
        let mut start = 0;
        while i < tokens.len() {
            let token = &tokens[i];
            inspected();
            if token.depth == 0 && matches!(token.text.as_str(), ";" | "}") {
                start = i + 1;
            }
            if token.kind != Kind::Word || token.depth != 0 || token.text != "use" {
                i += 1;
                continue;
            }
            let Some(end) = tokens[i + 1..].iter().position(|t| {
                inspected();
                t.depth == 0 && t.text == ";"
            }) else {
                result.uncertain = true;
                break;
            };
            let end = i + 1 + end;
            let attributed = tokens[start..i].iter().any(|t| {
                inspected();
                matches!(t.text.as_str(), "#" | "]")
            });
            let statement = &tokens[i + 1..end];
            // Consume even malformed statements once; never rescan their suffix for each `use` token.
            i = end + 1;
            start = i;
            let Some(bindings) = parse(statement, Vec::new(), 0) else {
                result.uncertain = true;
                continue;
            };
            for (path, name) in bindings {
                if path.iter().any(|part| part == "*") {
                    // A glob may supply a colliding name that this lexical map cannot prove absent.
                    result.uncertain = true;
                } else if name != "_" {
                    result
                        .named
                        .entry(name)
                        .or_default()
                        .push((!attributed).then_some(path));
                }
            }
        }
        result
    }
}

impl Resolver<'_> {
    pub(super) fn rust(&self, from: usize, path: &[String]) -> Option<usize> {
        let mut targets = BTreeSet::new();
        let mut contexts = 0;
        for tree in &self.rust {
            let Some((current, _)) = tree.iter().find(|(_, file)| **file == from) else {
                continue;
            };
            contexts += 1;
            let logical = anchored(current, path)?;
            let target = if logical.last().is_some_and(|part| part == "*") {
                // Existing direct globs describe a known owner module, never a forwarded binding.
                let direct = &logical[..logical.len() - 1];
                tree.get(direct).copied()
            } else {
                self.rust_segments(tree, &[], &logical, 0, &mut BTreeSet::new())
            }?;
            targets.insert(target);
        }
        (contexts > 0 && targets.len() == 1)
            .then(|| targets.into_iter().next())
            .flatten()
    }

    fn rust_segments(
        &self,
        tree: &RustTree,
        module: &[String],
        rest: &[String],
        hops: usize,
        visited: &mut BTreeSet<Binding>,
    ) -> Option<usize> {
        let mut module = module.to_vec();
        let mut rest = rest;
        loop {
            let &owner = tree.get(&module)?;
            let Some((name, tail)) = rest.split_first() else {
                return Some(owner);
            };
            let imports = &self.modules[owner].bindings;
            let bindings = imports.named.get(name);
            let mut child = module.clone();
            child.push(name.clone());
            let declared = self.modules[owner].names.contains(name);
            if bindings.is_some() && (declared || tree.contains_key(&child)) {
                return None;
            }
            if tree.contains_key(&child) {
                module = child;
                rest = tail;
                continue;
            }
            if declared {
                return tail.is_empty().then_some(owner);
            }
            if imports.uncertain
                || hops >= MAX_BINDING_HOPS
                || !visited.insert((module.clone(), name.clone()))
            {
                return None;
            }
            let bindings = bindings?;
            if bindings.len() != 1 {
                return None;
            }
            let mut forwarded = anchored(&module, bindings[0].as_ref()?)?;
            forwarded.extend_from_slice(tail);
            return self.rust_segments(tree, &[], &forwarded, hops + 1, visited);
        }
    }
}

fn anchored(current: &[String], path: &[String]) -> Option<Vec<String>> {
    let (first, mut rest) = path.split_first()?;
    let mut logical = match first.as_str() {
        "crate" => Vec::new(),
        "self" => current.to_vec(),
        "super" => {
            let mut base = current.to_vec();
            base.pop()?;
            while rest.first().is_some_and(|part| part == "super") {
                base.pop()?;
                rest = &rest[1..];
            }
            base
        }
        _ if current.is_empty() => {
            rest = path;
            Vec::new()
        }
        _ => return None,
    };
    logical.extend_from_slice(rest);
    Some(logical)
}

fn parse(tokens: &[Token], mut prefix: Vec<String>, depth: usize) -> Option<Vec<Binding>> {
    if depth > 32 {
        return None;
    }
    let mut i = 0;
    while i < tokens.len() {
        let token = &tokens[i];
        if token.text == "{" {
            if tokens.last()?.text != "}" {
                return None;
            }
            let inner = &tokens[i + 1..tokens.len() - 1];
            // Every member copies the path so far.
            let members = inner.iter().filter(|token| token.text == ",").count() + 1;
            if members * prefix.iter().map(String::len).sum::<usize>() > 1024 * 1024 {
                return None;
            }
            let mut level: usize = 0;
            let mut start = 0;
            let mut bindings = Vec::new();
            for j in 0..=inner.len() {
                if j == inner.len() || inner[j].text == "," && level == 0 {
                    if j > start {
                        bindings.extend(parse(&inner[start..j], prefix.clone(), depth + 1)?);
                    }
                    start = j + 1;
                } else if inner[j].text == "{" {
                    level += 1;
                } else if inner[j].text == "}" {
                    level = level.saturating_sub(1);
                }
            }
            return Some(bindings);
        }
        if token.text == "as" {
            return (i + 2 == tokens.len() && tokens[i + 1].kind == Kind::Word)
                .then(|| vec![(prefix, tokens[i + 1].text.clone())]);
        }
        if token.kind != Kind::Word && token.text != "*" {
            return None;
        }
        if token.text != "self" || prefix.is_empty() {
            prefix.push(token.text.clone());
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
    }
    let name = prefix.last()?.clone();
    Some(vec![(prefix, name)])
}

#[cfg(test)]
mod tests {
    use super::Bindings;
    use crate::commands::{map::lexer, outline::SourceLanguage};

    #[test]
    fn malformed_use_sequences_have_linear_statement_scans() {
        for suffix in [";", ""] {
            let source = format!("{}{suffix}", "use ".repeat(5000));
            let tokens = lexer::scan(&source, SourceLanguage::Rust);
            let mut inspected = 0;
            let bindings = Bindings::parse_observed(&tokens, || inspected += 1);
            assert!(bindings.uncertain);
            assert!(
                inspected <= 3 * tokens.len(),
                "inspected {inspected} tokens for {} input tokens",
                tokens.len()
            );
        }
    }
}
