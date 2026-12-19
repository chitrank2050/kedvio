//! Conventional module resolution without compiler, package-manager or runtime state.
mod rust;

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
    /// For each Swift type, the file declaring it at or below a directory; `None` when several do.
    swift_types: BTreeMap<&'a str, BTreeMap<&'a str, Option<usize>>>,
    rust: Vec<RustTree>,
    rust_bindings: Vec<rust::Bindings>,
}
impl<'a> Resolver<'a> {
    pub fn new(modules: &'a [SourceModule]) -> Self {
        let files = modules
            .iter()
            .enumerate()
            .map(|(i, m)| (m.path.clone(), i))
            .collect();
        let mut swift_types: BTreeMap<&str, BTreeMap<&str, Option<usize>>> = BTreeMap::new();
        for (i, module) in modules.iter().enumerate() {
            if module.language == SourceLanguage::Swift {
                for name in &module.names {
                    let owners = swift_types.entry(name).or_default();
                    for directory in ancestors(&module.path) {
                        owners
                            .entry(directory)
                            .and_modify(|owner| *owner = None)
                            .or_insert(Some(i));
                    }
                }
            }
        }
        let mut resolver = Self {
            modules,
            files,
            swift_types,
            rust: Vec::new(),
            rust_bindings: modules
                .iter()
                .map(|module| {
                    if module.language == SourceLanguage::Rust {
                        rust::Bindings::parse(&module.tokens)
                    } else {
                        rust::Bindings::default()
                    }
                })
                .collect(),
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
            Import::SwiftType(name) => self.swift(from, name).into_iter().collect(),
        }
    }

    /// Follows a Swift type to its declaration in the nearest enclosing directory that has one.
    /// Separate targets and checked-out copies can reuse a name, which the compiler tells apart
    /// by module; directories stand in for modules here. A tie stays unlinked.
    fn swift(&self, from: usize, name: &str) -> Option<usize> {
        let owners = self.swift_types.get(name)?;
        ancestors(&self.modules[from].path)
            .find_map(|directory| owners.get(directory))
            .copied()
            .flatten()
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
            // Source containers are not packages. Follow only the contiguous
            // regular-package chain containing this file, rejecting collisions.
            let mut package_start = owned.len();
            while package_start > 0 {
                let package = owned[..package_start].join("/");
                let initializer = format!("{package}/__init__.py");
                let Some(&expected) = self.files.get(&initializer) else {
                    break;
                };
                if self.unique(vec![format!("{package}.py"), initializer]) != Some(expected) {
                    return Vec::new();
                }
                package_start -= 1;
            }
            let root_package = package_start == 0 && self.files.contains_key("__init__.py");
            if dots > owned.len() - package_start + usize::from(root_package) {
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
            return self.python_targets(&combined, names, package_start);
        } else {
            Vec::new()
        };
        base.extend(suffix.split('.'));
        self.python_targets(&base.join("/"), names, 0)
    }

    fn python_targets(&self, path: &str, names: &[String], package_start: usize) -> Vec<usize> {
        let base = if path.is_empty() {
            self.files.get("__init__.py").copied()
        } else {
            self.python_module(path, package_start)
        };
        let Some(base) = base else {
            return Vec::new();
        };
        if names.is_empty() {
            return vec![base];
        }
        let package = self.modules[base].path == "__init__.py"
            || self.modules[base].path.ends_with("/__init__.py");
        let mut targets = BTreeSet::new();
        for name in names {
            let child_path = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}/{name}")
            };
            let child = if package {
                self.python_module(&child_path, package_start)
            } else {
                None
            };
            if let Some(child) = child {
                if !self.modules[base].names.contains(name) {
                    targets.insert(child);
                }
            } else if !package
                || (!self.files.contains_key(&format!("{child_path}.py"))
                    && !self
                        .files
                        .contains_key(&format!("{child_path}/__init__.py")))
            {
                targets.insert(base);
            }
        }
        targets.into_iter().collect()
    }

    fn python_module(&self, path: &str, package_start: usize) -> Option<usize> {
        if path.is_empty() {
            return None;
        }
        let segments: Vec<_> = path.split('/').collect();
        if segments.len() <= package_start || segments.iter().any(|s| s.is_empty()) {
            return None;
        }
        for n in package_start + 1..segments.len() {
            let package = segments[..n].join("/");
            let initializer = format!("{package}/__init__.py");
            let expected = self.files.get(&initializer).copied()?;
            if self.unique(vec![format!("{package}.py"), initializer]) != Some(expected) {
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

/// Directories containing `path`, nearest first, ending with the workspace root (`""`).
fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(path), |path| {
        (!path.is_empty()).then(|| path.rsplit_once('/').map_or("", |(parent, _)| parent))
    })
    .skip(1)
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
