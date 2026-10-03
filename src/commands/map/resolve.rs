//! Conventional module resolution without compiler, package-manager or runtime state.
use super::{
    SourceModule,
    imports::Import,
    lexer::{Kind, Token},
};
use crate::commands::outline::SourceLanguage;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type RustTree = BTreeMap<Vec<String>, usize>;

pub(super) struct Resolver<'a> {
    modules: &'a [SourceModule],
    files: BTreeMap<String, usize>,
    rust: Vec<RustTree>,
}
impl<'a> Resolver<'a> {
    pub fn new(modules: &'a [SourceModule]) -> Self {
        let files = modules
            .iter()
            .enumerate()
            .map(|(i, m)| (m.path.clone(), i))
            .collect();
        let mut resolver = Self {
            modules,
            files,
            rust: Vec::new(),
        };
        for (i, m) in modules.iter().enumerate() {
            if m.language == SourceLanguage::Rust
                && matches!(
                    Path::new(&m.path).file_name().and_then(|p| p.to_str()),
                    Some("lib.rs" | "main.rs")
                )
            {
                let mut tree = RustTree::new();
                let mut pending = vec![(Vec::new(), i)];
                while let Some((logical, file)) = pending.pop() {
                    if tree.insert(logical.clone(), file).is_some() {
                        continue;
                    }
                    let directory = rust_directory(&modules[file].path);
                    for name in rust_children(&modules[file].tokens) {
                        let paths = [
                            format!("{directory}/{name}.rs"),
                            format!("{directory}/{name}/mod.rs"),
                        ];
                        let candidates: Vec<_> = paths
                            .iter()
                            .filter_map(|p| resolver.files.get(p.trim_start_matches('/')).copied())
                            .collect();
                        if candidates.len() == 1 {
                            let mut child = logical.clone();
                            child.push(name);
                            pending.push((child, candidates[0]));
                        }
                    }
                }
                resolver.rust.push(tree);
            }
        }
        resolver
    }

    pub fn resolve(&self, from: usize, import: &Import) -> Vec<usize> {
        match import {
            Import::Script(path) => self.script(from, path).into_iter().collect(),
            Import::Rust(path) => self.rust(from, path).into_iter().collect(),
            Import::Python { module, names } => self.python(from, module, names),
        }
    }

    fn script(&self, from: usize, path: &str) -> Option<usize> {
        if !(path.starts_with("./") || path.starts_with("../")) || path.contains('\\') {
            return None;
        }
        let base = parent(&self.modules[from].path);
        let path = normalize(&format!("{base}/{path}"))?;
        let ext = Path::new(&path).extension().and_then(|s| s.to_str());
        let mut candidates = Vec::new();
        match ext {
            Some("ts" | "tsx" | "jsx" | "mjs" | "cjs") => candidates.push(path),
            Some("js") => {
                let stem = path.strip_suffix(".js")?;
                candidates.extend([path.clone(), format!("{stem}.ts"), format!("{stem}.tsx")]);
            }
            None => {
                for ext in ["ts", "tsx", "js", "jsx", "mjs", "cjs"] {
                    candidates.push(format!("{path}.{ext}"));
                    candidates.push(format!("{path}/index.{ext}"));
                }
            }
            _ => return None,
        }
        self.unique(candidates)
    }

    fn rust(&self, from: usize, path: &[String]) -> Option<usize> {
        let mut targets = BTreeSet::new();
        let mut contexts = 0;
        for tree in &self.rust {
            let Some((current, _)) = tree.iter().find(|(_, file)| **file == from) else {
                continue;
            };
            contexts += 1;
            let mut rest = path;
            let mut logical = match rest.first()?.as_str() {
                "crate" => {
                    rest = &rest[1..];
                    Vec::new()
                }
                "self" => {
                    rest = &rest[1..];
                    current.clone()
                }
                "super" => {
                    let mut base = current.clone();
                    while rest.first().is_some_and(|s| s == "super") {
                        base.pop()?;
                        rest = &rest[1..];
                    }
                    base
                }
                _ => return None,
            };
            logical.extend_from_slice(rest);
            if logical.last().is_some_and(|s| s == "*") {
                logical.pop();
            }
            let target = if let Some(&file) = tree.get(&logical) {
                Some(file)
            } else {
                let symbol = logical.pop()?;
                tree.get(&logical)
                    .copied()
                    .filter(|&file| self.modules[file].names.contains(&symbol))
            }?;
            targets.insert(target);
        }
        (contexts > 0 && targets.len() == 1)
            .then(|| targets.into_iter().next())
            .flatten()
    }

    fn python(&self, from: usize, module: &str, names: &[String]) -> Vec<usize> {
        let dots = module.bytes().take_while(|&b| b == b'.').count();
        let suffix = &module[dots..];
        let mut base: Vec<&str> = if dots > 0 {
            let parent = parent(&self.modules[from].path);
            let Some(parent) = normalize(&parent) else {
                return Vec::new();
            };
            let owned: Vec<String> = parent
                .split('/')
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect();
            // Relative imports require a known package; namespace packages are deliberately unsupported.
            if self.python_module(&owned.join("/")).is_none()
                || !self.files.contains_key(&format!("{parent}/__init__.py"))
            {
                return Vec::new();
            }
            if owned.len() < dots {
                return Vec::new();
            }
            let mut path = owned;
            for _ in 1..dots {
                if path.pop().is_none() {
                    return Vec::new();
                }
            }
            let mut combined = path.join("/");
            if !suffix.is_empty() {
                if !combined.is_empty() {
                    combined.push('/');
                }
                combined.push_str(&suffix.replace('.', "/"));
            }
            return self.python_targets(&combined, names);
        } else {
            Vec::new()
        };
        base.extend(suffix.split('.'));
        self.python_targets(&base.join("/"), names)
    }

    fn python_targets(&self, path: &str, names: &[String]) -> Vec<usize> {
        let Some(base) = self.python_module(path) else {
            return Vec::new();
        };
        if names.is_empty() {
            return vec![base];
        }
        let package = self.modules[base].path.ends_with("/__init__.py");
        let mut targets = BTreeSet::new();
        for name in names {
            let child = if package {
                self.python_module(&format!("{path}/{name}"))
            } else {
                None
            };
            if let Some(child) = child {
                if !self.modules[base].names.contains(name) {
                    targets.insert(child);
                }
            } else {
                targets.insert(base);
            }
        }
        targets.into_iter().collect()
    }

    fn python_module(&self, path: &str) -> Option<usize> {
        if path.is_empty() {
            return None;
        }
        let segments: Vec<_> = path.split('/').collect();
        for n in 1..segments.len() {
            if !self
                .files
                .contains_key(&format!("{}/__init__.py", segments[..n].join("/")))
            {
                return None;
            }
        }
        self.unique(vec![format!("{path}.py"), format!("{path}/__init__.py")])
    }
    fn unique(&self, paths: Vec<String>) -> Option<usize> {
        let known: BTreeSet<_> = paths
            .iter()
            .filter_map(|p| self.files.get(p).copied())
            .collect();
        (known.len() == 1)
            .then(|| known.into_iter().next())
            .flatten()
    }
}

fn rust_directory(path: &str) -> String {
    if matches!(
        Path::new(path).file_name().and_then(|s| s.to_str()),
        Some("lib.rs" | "main.rs" | "mod.rs")
    ) {
        parent(path)
    } else {
        path.strip_suffix(".rs").unwrap_or(path).to_string()
    }
}
fn rust_children(tokens: &[Token]) -> Vec<String> {
    let mut names = Vec::new();
    for i in 0..tokens.len().saturating_sub(2) {
        let window = &tokens[i..i + 3];
        if window[0].depth != 0
            || window[0].kind != Kind::Word
            || window[0].text != "mod"
            || window[1].kind != Kind::Word
            || window[2].text != ";"
        {
            continue;
        }
        let start = tokens[..i]
            .iter()
            .rposition(|t| t.depth == 0 && matches!(t.text.as_str(), ";" | "}"))
            .map_or(0, |n| n + 1);
        if tokens[start..i]
            .iter()
            .any(|t| t.text == "path" && t.kind == Kind::Word)
        {
            continue;
        }
        names.push(window[1].text.clone());
    }
    names
}
fn parent(path: &str) -> String {
    path.rsplit_once('/')
        .map_or(String::new(), |(p, _)| p.to_string())
}
fn normalize(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
