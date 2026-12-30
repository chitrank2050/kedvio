//! Module dependency ranking and command-level architectural digest regressions.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::commands::map::{MapOptions, build_graph};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}
fn graph(root: &TempDir) -> kedvio::commands::map::ModuleGraph {
    build_graph(&MapOptions {
        dir: root.path().into(),
        max_tokens: 500,
        max_file_size: 1_048_576,
        json: false,
    })
    .unwrap()
}
fn imports(graph: &kedvio::commands::map::ModuleGraph, path: &str) -> Vec<String> {
    graph
        .modules
        .iter()
        .find(|m| m.path == path)
        .unwrap()
        .imports
        .clone()
}
#[test]
fn rust_grouped_imports_aliases_and_file_centrality() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/lib.rs",
        "pub mod core; pub mod a; pub mod b;\n",
    );
    write(
        root.path(),
        "src/core.rs",
        "pub struct Core;\npub fn central() {}\n",
    );
    write(
        root.path(),
        "src/a.rs",
        "use crate::core::{Core as Alias, central};\npub fn a() {}\n",
    );
    write(
        root.path(),
        "src/b.rs",
        "use super::core::Core;\npub fn b() {}\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "src/a.rs"), vec!["src/core.rs"]);
    assert_eq!(imports(&g, "src/b.rs"), vec!["src/core.rs"]);
    assert_eq!(g.modules[0].path, "src/core.rs");
    assert!((g.modules.iter().map(|m| m.rank).sum::<f64>() - 1.0).abs() < 1e-9);
}
#[test]
fn ts_static_relative_imports_reexports_and_ambiguous_targets() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "core.ts",
        "export interface Core { value: string; }\n",
    );
    write(
        root.path(),
        "a.ts",
        "import type { Core as Alias } from './core';\nexport { Core } from './core';\n",
    );
    write(
        root.path(),
        "b.js",
        "import './core';\nconst text = \"import './fake'\";\nimport('dynamic');\n",
    );
    write(root.path(), "fake.ts", "export function fake() {}\n");
    write(root.path(), "amb.ts", "export const x = 1;\n");
    write(root.path(), "amb.js", "export const x = 2;\n");
    write(
        root.path(),
        "c.ts",
        "import {x} from './amb';\nimport z from 'external';\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "a.ts"), vec!["core.ts"]);
    assert_eq!(imports(&g, "b.js"), vec!["core.ts"]);
    assert!(imports(&g, "c.ts").is_empty());
    assert_eq!(g.modules[0].path, "core.ts");
}
#[test]
fn python_packages_and_relative_module_imports() {
    let root = TempDir::new().unwrap();
    write(root.path(), "pkg/__init__.py", "from .core import Core\n");
    write(root.path(), "pkg/core.py", "class Core:\n    pass\n");
    write(
        root.path(),
        "pkg/a.py",
        "from .core import Core as Alias\nfrom . import core\n",
    );
    write(
        root.path(),
        "app.py",
        "import pkg.core as c\nfrom pkg.core import Core\nimport external\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "pkg/a.py"), vec!["pkg/core.py"]);
    assert_eq!(imports(&g, "app.py"), vec!["pkg/core.py"]);
    assert_eq!(g.modules[0].path, "pkg/core.py");
}
#[test]
fn comments_strings_and_dynamic_imports_do_not_create_edges() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.ts", "export class Core {}\n");
    write(
        root.path(),
        "app.ts",
        "// import './core';\n/* import './core'; */\nconst fake = `import './core'`;\nconst other = \"export * from './core'\";\nimport('./core');\n",
    );
    write(
        root.path(),
        "app.py",
        "\"\"\"import core\"\"\"\n# import core\ntext = 'import core'\n",
    );
    write(root.path(), "core.py", "class Core: pass\n");
    let g = graph(&root);
    assert!(imports(&g, "app.ts").is_empty());
    assert!(imports(&g, "app.py").is_empty());
}
#[test]
fn digest_budget_json_and_overflow_stdout() {
    let root = TempDir::new().unwrap();
    for i in 0..30 {
        write(
            root.path(),
            &format!("file{i}.ts"),
            &format!("export function function{i}() {{}}\n"),
        );
    }
    for json in [false, true] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_kedvio"));
        command
            .arg("map")
            .arg(root.path())
            .args(["--max-tokens", "500"]);
        if json {
            command.arg("--json");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            kedvio::commands::pack::estimate_tokens(std::str::from_utf8(&output.stdout).unwrap())
                <= 500
        );
        if json {
            let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert!(value["omitted_modules"].as_u64().unwrap() > 0);
        }
    }
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .args(["--max-tokens", "1"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn multiline_imports_and_regex_strings_do_not_invent_edges() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.ts", "export const from = 1;\n");
    write(
        root.path(),
        "a.ts",
        "import {\n from as alias\n}\nfrom\n './core';\n",
    );
    write(
        root.path(),
        "b.js",
        "const regex = /import './core'/;\nexport function f() { const from = './core'; }\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "a.ts"), vec!["core.ts"]);
    assert!(imports(&g, "b.js").is_empty());
}

#[test]
fn rust_declared_modules_only_and_root_relative_paths() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "lib.rs",
        "pub mod core; pub mod a;\n#[path = \"different.rs\"] pub mod fake;\n",
    );
    write(root.path(), "core.rs", "pub struct Core;\n");
    write(
        root.path(),
        "a.rs",
        "use crate::core::Core;\nuse crate::fake::Fake;\nuse crate::missing::Core;\nconst TEXT: &str = r#\"use crate::fake::Fake;\"#;\n",
    );
    write(root.path(), "fake.rs", "pub struct Fake;\n");
    write(root.path(), "different.rs", "pub struct Fake;\n");
    let g = graph(&root);
    assert_eq!(imports(&g, "a.rs"), vec!["core.rs"]);
}

#[test]
fn cycles_deduplication_disconnected_and_empty_graphs() {
    let root = TempDir::new().unwrap();
    assert!(graph(&root).modules.is_empty());
    write(
        root.path(),
        "a.ts",
        "import './b'; import './b';\nexport function a() {}\n",
    );
    write(
        root.path(),
        "b.ts",
        "import './a';\nexport function b() {}\n",
    );
    write(root.path(), "isolated.ts", "export const isolated = 1;\n");
    let g = graph(&root);
    assert_eq!(imports(&g, "a.ts"), vec!["b.ts"]);
    let rank = |path: &str| g.modules.iter().find(|m| m.path == path).unwrap().rank;
    assert!((rank("a.ts") - rank("b.ts")).abs() < 1e-10);
    assert!(rank("a.ts") > rank("isolated.ts"));
    assert!(g.modules.iter().all(|m| m.rank.is_finite() && m.rank > 0.0));
    assert!((g.modules.iter().map(|m| m.rank).sum::<f64>() - 1.0).abs() < 1e-9);
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .output()
        .unwrap();
    let again = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout, again.stdout);
}

#[test]
fn ignores_redaction_and_public_declaration_summaries() {
    let root = TempDir::new().unwrap();
    write(root.path(), ".kedvioignore", "hidden.ts\n");
    write(root.path(), "hidden.ts", "export class Hidden {}\n");
    write(
        root.path(),
        "target/generated.ts",
        "export class Generated {}\n",
    );
    write(
        root.path(),
        "app.ts",
        "import './hidden';\nexport const api_key = 'private-value';\nfunction privateHelper() {}\nexport class Public { hidden() {} }\n",
    );
    let g = graph(&root);
    assert_eq!(g.modules.len(), 1);
    assert!(g.modules[0].imports.is_empty());
    assert_eq!(g.modules[0].symbols.len(), 2);
    assert!(
        g.modules[0]
            .symbols
            .iter()
            .all(|s| !s.signature.contains("private-value")
                && !s.signature.contains("privateHelper")
                && !s.signature.contains("hidden"))
    );
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .args(["--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        !String::from_utf8(output.stdout)
            .unwrap()
            .contains("private-value")
    );
}

#[test]
fn file_size_missing_root_and_invalid_limits() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "large.ts",
        &"export const value = 123;\n".repeat(100),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .args(["--max-file-size", "10", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["total_modules"], 0);
    assert_eq!(value["oversized_files"], 1);
    assert_eq!(value["oversized_examples"], serde_json::json!(["large.ts"]));
    for args in [&["--max-tokens", "0"][..], &["--max-file-size", "0"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("map")
            .arg(root.path())
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path().join("absent"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}

#[test]
fn nested_modules_python_multiline_and_ambiguous_packages() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/lib.rs", "pub mod nested; pub mod core;\n");
    write(root.path(), "src/core.rs", "pub struct Core;\n");
    write(root.path(), "src/nested/mod.rs", "pub mod child;\n");
    write(
        root.path(),
        "src/nested/child.rs",
        "use super::super::core::Core;\npub fn child() {}\n",
    );
    write(root.path(), "pkg/__init__.py", "class Root: pass\n");
    write(root.path(), "pkg/core.py", "class Core: pass\n");
    write(
        root.path(),
        "app.py",
        "from pkg.core import (\n    Core as Alias,\n)\nimport ambiguous\n",
    );
    write(root.path(), "ambiguous.py", "class A: pass\n");
    write(root.path(), "ambiguous/__init__.py", "class A: pass\n");
    let g = graph(&root);
    assert_eq!(imports(&g, "src/nested/child.rs"), vec!["src/core.rs"]);
    assert_eq!(imports(&g, "app.py"), vec!["pkg/core.py"]);
}

#[test]
fn nested_templates_and_regex_braces_preserve_import_evidence() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.ts", "export const value = 1;\n");
    write(
        root.path(),
        "a.ts",
        "const pattern = /{/;\nimport { value } from './core';\n",
    );
    write(
        root.path(),
        "b.ts",
        "const text = `outer ${ `\nimport './core';\n` }`;\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "a.ts"), vec!["core.ts"]);
    assert!(imports(&g, "b.ts").is_empty());
}

#[test]
fn package_and_workspace_boundaries_remain_unlinked() {
    let root = TempDir::new().unwrap();
    write(root.path(), "pkg/__init__.py", "class Root: pass\n");
    write(root.path(), "pkg/app.py", "from ..core import Core\n");
    write(root.path(), "core.py", "class Core: pass\n");
    write(
        root.path(),
        "app.ts",
        "import '../outside';\nimport '@alias/core';\n",
    );
    let g = graph(&root);
    assert!(imports(&g, "pkg/app.py").is_empty());
    assert!(imports(&g, "app.ts").is_empty());
}

#[test]
fn regex_literals_inside_templates_do_not_expose_literal_imports() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.js", "export const value = 1;\n");
    write(
        root.path(),
        "a.mjs",
        "const text = `${ /}`/.source }\nimport './core.js';\n`;\n",
    );
    let g = graph(&root);
    assert!(imports(&g, "a.mjs").is_empty());
}

#[test]
fn template_division_does_not_hide_following_imports() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.js", "export const value = 1;\n");
    write(
        root.path(),
        "a.mjs",
        "const text = `${6 / 2} /`;\nimport './core.js';\n",
    );
    let g = graph(&root);
    assert_eq!(imports(&g, "a.mjs"), vec!["core.js"]);
}

#[test]
fn focused_map_prioritizes_explicit_file_then_verified_import_neighbors() {
    let root = TempDir::new().unwrap();
    write(root.path(), "core.ts", "export function shared() {}\n");
    write(
        root.path(),
        "focused.ts",
        "import { shared } from './core';\nexport function selected() {}\n",
    );
    write(
        root.path(),
        "other.ts",
        "import { shared } from './core';\nexport function other() {}\n",
    );
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .args(["--focus", "focused.ts", "--json", "--max-tokens", "2000"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["modules"][0]["path"], "focused.ts");
    assert_eq!(value["modules"][1]["path"], "core.ts");
    let outside = TempDir::new().unwrap();
    write(outside.path(), "external.ts", "export function no() {}\n");
    let failed = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .arg("map")
        .arg(root.path())
        .arg("--focus")
        .arg(outside.path().join("external.ts"))
        .output()
        .unwrap();
    assert!(!failed.status.success());
    assert!(failed.stdout.is_empty());
}

/// A file left out for its size has to be named, or the map reads as if it weren't there.
#[test]
fn map_says_which_files_were_too_large() {
    let root = TempDir::new().unwrap();
    write(root.path(), "small.ts", "export const a = 1;\n");
    let digest = || {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("map")
            .arg(root.path())
            .args(["--max-file-size", "100"])
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap()
    };
    assert!(!digest().contains("too large"));
    for index in 0..5 {
        write(
            root.path(),
            &format!("big{index}.ts"),
            &"export const b = 2;\n".repeat(50),
        );
    }
    // Not source, so never part of a map.
    write(root.path(), "notes.txt", &"text\n".repeat(50));
    assert_eq!(
        digest().lines().take(3).collect::<Vec<_>>()[..2],
        [
            "Approximate module map: 1 shown, 0 omitted (1 total).",
            r#"Left out 5 source files too large to read: ["big0.ts","big1.ts","big2.ts"] +2 more"#,
        ]
    );
}

/// Saying what was left out must not cost a map that fitted before.
#[test]
fn the_note_on_large_files_never_breaks_a_small_budget() {
    let root = TempDir::new().unwrap();
    write(root.path(), "small.ts", "export const a = 1;\n");
    let map = |budget: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .arg("map")
            .arg(root.path())
            .args(["--max-file-size", "100", "--max-tokens", budget])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    };
    let before = map("40");
    let long = format!("{}/{}", "d".repeat(200), "e".repeat(200));
    for index in 0..3 {
        write(
            root.path(),
            &format!("{long}/schema_types_{index}.ts"),
            &"export const b = 2;\n".repeat(50),
        );
    }
    assert_eq!(map("40"), before);
    // Room for the count, not for the long names.
    assert!(map("500").contains("Left out 3 source files too large to read\n"));
}

#[test]
fn signatures_keep_the_spacing_of_the_source() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "lib.rs",
        "pub(crate) fn load<'a, T: Into<String>>(path: &'a Path) -> Result<Vec<T>, Error> {}\npub fn wide(\n    first: u8,\n    second: &[u8],\n) -> bool {}\n",
    );
    write(
        root.path(),
        "app.ts",
        "export async function get(id: string, all: boolean): Promise<User[]> {}\n",
    );
    let g = graph(&root);
    let mut found: Vec<&str> = g
        .modules
        .iter()
        .flat_map(|module| module.symbols.iter().map(|s| s.signature.as_str()))
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        [
            "export async function get(id: string, all: boolean): Promise<User[]>",
            "pub fn wide(first: u8, second: &[u8]) -> bool",
            "pub(crate) fn load<'a, T: Into<String>>(path: &'a Path) -> Result<Vec<T>, Error>",
        ]
    );
}

#[test]
fn joined_signatures_hide_credentials_and_keep_tuples() {
    let root = TempDir::new().unwrap();
    let secret = format!("ghp_{}", "A".repeat(36));
    write(
        root.path(),
        "page.tsx",
        &format!("export class Page extends view(<p>-{secret}</p>) {{}}\n"),
    );
    write(
        root.path(),
        "lib.rs",
        "pub struct Wrapper(pub (u8,\n));\npub struct Nested(pub ((u8, u8),\n));\npub fn run(\n    f: fn(u8) -> [u8; 2],\n    g: fn(u8) -> u8,\n) {}\npub fn each(\n    f: fn(u8) -> u8,\n) {}\n",
    );
    let g = graph(&root);
    let found: Vec<&str> = g
        .modules
        .iter()
        .flat_map(|module| module.symbols.iter().map(|s| s.signature.as_str()))
        .collect();
    assert!(
        found.contains(&"pub struct Wrapper(pub (u8,))"),
        "{found:?}"
    );
    assert!(
        found.contains(&"pub struct Nested(pub ((u8, u8),))"),
        "{found:?}"
    );
    assert!(found.contains(&"pub fn each(f: fn(u8) -> u8)"), "{found:?}");
    assert!(found.iter().any(|text| text.contains("class Page")));
    assert!(
        !found.iter().any(|text| text.contains(&secret)),
        "{found:?}"
    );
}
