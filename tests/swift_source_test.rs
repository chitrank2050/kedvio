//! Swift as a source language in map and pack: type-reference ranking and credential screening.
#![allow(clippy::unwrap_used)]
use kedvio::commands::map::{MapOptions, ModuleGraph, ModuleNode, build_graph};
use kedvio::commands::pack::redact_file_content;
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn graph(files: &[(&str, &str)]) -> ModuleGraph {
    let root = TempDir::new().unwrap();
    for (path, text) in files {
        write(root.path(), path, text);
    }
    build_graph(&MapOptions {
        dir: root.path().into(),
        max_tokens: 500,
        max_file_size: 1_048_576,
        json: false,
    })
    .unwrap()
}

fn module<'a>(graph: &'a ModuleGraph, path: &str) -> &'a ModuleNode {
    graph.modules.iter().find(|m| m.path == path).unwrap()
}

#[test]
fn files_rank_by_which_others_use_the_types_they_declare() {
    let g = graph(&[
        (
            "Theme.swift",
            "import SwiftUI\n\nenum Theme {\n    static let gap = 12\n}\n",
        ),
        (
            "Store.swift",
            "@MainActor\nfinal class Store: ObservableObject {\n    let theme: Theme.Type = Theme.self\n}\n",
        ),
        (
            "Page.swift",
            "struct Page: View {\n    var store: Store\n    var body: some View { Text(\"\\(Theme.gap)\").padding(Theme.gap) }\n}\n",
        ),
        ("Alone.swift", "func alone() {}\n"),
    ]);
    assert_eq!(g.modules[0].path, "Theme.swift");
    assert_eq!(
        module(&g, "Page.swift").imports,
        ["Store.swift", "Theme.swift"]
    );
    assert_eq!(module(&g, "Store.swift").imports, ["Theme.swift"]);
    assert!(module(&g, "Alone.swift").imports.is_empty());
    assert!(module(&g, "Theme.swift").rank > module(&g, "Store.swift").rank);
    assert!(module(&g, "Store.swift").rank > module(&g, "Page.swift").rank);
    assert!((g.modules.iter().map(|m| m.rank).sum::<f64>() - 1.0).abs() < 1e-9);
}

#[test]
fn main_declarations_are_listed_without_members_bodies_or_private_helpers() {
    let g = graph(&[(
        "A.swift",
        "public struct A<T: Equatable>: View {\n    struct Inner {}\n    func member() {}\n}\nactor Worker {}\nprotocol Loader: Sendable {\n    func load()\n}\ntypealias Handler = (String) -> Void\nextension A where T == Int {}\nprivate struct Hidden {}\nfileprivate func helper() {}\nfunc make(_ a: Int) -> A<Int> { fatalError() }\n",
    )]);
    let symbols: Vec<String> = g.modules[0]
        .symbols
        .iter()
        .map(|s| s.signature.split_whitespace().collect())
        .collect();
    assert_eq!(
        symbols,
        [
            "publicstructA<T:Equatable>:View",
            "actorWorker",
            "protocolLoader:Sendable",
            "typealiasHandler",
            "extensionAwhereT==Int",
            "funcmake(_a:Int)->A<Int>",
        ]
    );
}

#[test]
fn text_members_ambiguity_and_private_types_do_not_create_edges() {
    let g = graph(&[
        ("Row.swift", "struct Row {}\nprivate struct Secretive {}\n"),
        ("One/Dup.swift", "struct Dup {}\n"),
        ("Two/Dup.swift", "struct Dup {}\n"),
        (
            "Text.swift",
            "// Row\n/* Row /* Row */ Row */\nlet a = \"Row\"\nlet b = \"\"\"\n  Row \" { Row\n  \"\"\"\nlet c = #\"Row \" \\(Row) { \"#\nlet d = \"\\(f(\"}\") ? \"{\" : \"Row\")\"\nlet e = /[\"'{]Row/\n// don't\nstruct Text {}\n",
        ),
        (
            "Member.swift",
            "let a = Outer.Row()\nlet b: Dup\nlet c: Secretive\n",
        ),
        (
            "Own.swift",
            "struct Own {\n    struct Row {}\n    let row: Row\n}\n",
        ),
        ("row.py", "Row = 1\n"),
    ]);
    for path in ["Text.swift", "Member.swift", "Own.swift", "row.py"] {
        assert!(module(&g, path).imports.is_empty(), "{path}");
    }
    assert_eq!(module(&g, "Text.swift").symbols.len(), 1);
}

#[test]
fn a_name_declared_more_than_once_links_to_the_nearest_declaration() {
    let files = ["", "copy/"].map(|root| {
        [
            (format!("{root}Sources/App/Theme.swift"), "enum Theme {}\n"),
            (
                format!("{root}Sources/App/Pages/Page.swift"),
                "struct Page { let a = Theme.self }\n",
            ),
            (
                format!("{root}Tests/AppTests/PageTests.swift"),
                "final class PageTests { let a = Page.self }\n",
            ),
        ]
    });
    let files: Vec<_> = files
        .iter()
        .flatten()
        .map(|(p, t)| (p.as_str(), *t))
        .collect();
    let g = graph(&files);
    for root in ["", "copy/"] {
        assert_eq!(
            module(&g, &format!("{root}Sources/App/Pages/Page.swift")).imports,
            [format!("{root}Sources/App/Theme.swift")]
        );
    }
    assert_eq!(
        module(&g, "copy/Tests/AppTests/PageTests.swift").imports,
        ["copy/Sources/App/Pages/Page.swift"]
    );
}

#[test]
fn a_type_used_inside_interpolation_is_a_reference() {
    let g = graph(&[
        ("Format.swift", "enum Format {}\n"),
        ("Use.swift", "let a = \"x \\(Format.short(\"}\")) y\"\n"),
    ]);
    assert_eq!(module(&g, "Use.swift").imports, ["Format.swift"]);
}

#[test]
fn unclosed_and_deeply_nested_strings_stay_bounded() {
    let nested = "\"\\(".repeat(20_000);
    let lines = "\"\"\"\\(\n".repeat(20_000);
    let g = graph(&[
        ("Typo.swift", "let a = \"open\nstruct After {}\n"),
        ("Nested.swift", &nested),
        ("Lines.swift", &lines),
        (
            "Unicode.swift",
            "let a = \"\\é\\(\"ü\")\"\nstruct Über {}\nstruct Ok {}\n",
        ),
    ]);
    assert_eq!(module(&g, "Typo.swift").symbols.len(), 1);
    assert!(!module(&g, "Unicode.swift").symbols.is_empty());
}

#[test]
fn swift_credentials_are_masked_like_other_sources_and_code_survives() {
    let token = format!("sk-proj-{}", "x".repeat(40));
    let code = "func login(password: String, token: Token) {\n    self.password = password\n    let secret = loadSecret()\n}\n";
    assert_eq!(redact_file_content("A.swift", code).unwrap(), code);
    let source = format!(
        "let password = \"hunter2-fixture\"\nlet apiKey = \"fixture-key\"\nlet header = [\"token\": \"fixture-token\"]\nlet other = \"{token}\"\n// {token}\n"
    );
    let masked = redact_file_content("A.swift", &source).unwrap();
    assert_eq!(masked, redact_file_content("A.ts", &source).unwrap());
    for secret in ["hunter2-fixture", "fixture-key", "fixture-token", &token] {
        assert!(!masked.contains(secret), "{masked}");
    }
}

#[test]
fn typed_and_raw_swift_credentials_are_masked() {
    for (source, expected) in [
        (
            "let password: String = \"typed-fixture\"\n",
            "let password: String = \"[REDACTED_SECRET]\"\n",
        ),
        (
            "let token: [String: Optional<String>]? = \"typed-fixture\"\n",
            "let token: [String: Optional<String>]? = \"[REDACTED_SECRET]\"\n",
        ),
        (
            "let password = #\"raw\"fixture\\\"#\nlet name = \"kept\"\n",
            "let password = #\"[REDACTED_SECRET]\"#\nlet name = \"kept\"\n",
        ),
        (
            "let secret: String = ##\"raw\"# fixture\"##\n",
            "let secret: String = ##\"[REDACTED_SECRET]\"##\n",
        ),
        (
            "let secret = #\"\"\"\n  one \"# two\n  \"\"\"#\n",
            "let secret = #\"[REDACTED_SECRET]\"#\n",
        ),
        (
            "let header = [\"token\": #\"raw-fixture\"#]\n",
            "let header = [\"token\": #\"[REDACTED_SECRET]\"#]\n",
        ),
    ] {
        let masked = redact_file_content("A.swift", source).unwrap();
        assert_eq!(masked, expected);
        assert_eq!(redact_file_content("A.swift", &masked).unwrap(), masked);
    }
}

#[test]
fn pack_reduces_swift_to_an_outline_under_a_budget() {
    let root = TempDir::new().unwrap();
    let body = "        print(\"a long enough line of body text\")\n".repeat(60);
    write(
        root.path(),
        "Big.swift",
        &format!("struct Big {{\n    func work() {{\n{body}    }}\n}}\n"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
        .env("KEDVIO_ROOT", root.path().join("state"))
        .arg("pack")
        .arg(root.path())
        .args(["--format", "json", "--max-tokens", "200"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let files: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(files[0]["mode"], "outline");
    assert!(
        files[0]["content"]
            .as_str()
            .unwrap()
            .contains("func work()")
    );
}

/// Maps one file and fails if a literal that never closes is searched again from each opening.
fn assert_maps_quickly(path: &str, source: &str) {
    let started = std::time::Instant::now();
    graph(&[(path, source)]);
    let elapsed = started.elapsed();
    assert!(elapsed.as_secs() < 5, "{elapsed:?}");
}

#[test]
fn a_long_run_of_hashes_is_read_once() {
    assert_maps_quickly("Run.swift", &"#".repeat(100_000));
}

#[test]
fn a_long_run_of_hashes_inside_an_interpolation_is_read_once() {
    assert_maps_quickly(
        "Run.swift",
        &format!("let a = \"\\({}", "#".repeat(100_000)),
    );
}

#[test]
fn raw_strings_after_a_run_of_hashes_keep_their_own_delimiter() {
    let g = graph(&[
        ("Theme.swift", "enum Theme {}\n"),
        ("Hidden.swift", "enum Hidden {}\n"),
        (
            "Page.swift",
            "### + ##\"a\"# \\(Hidden.a) \"##\nlet b = \"\\(### + ##\"\"# \\(Hidden.a) \"##)\"\nlet c = ## + #\"\\#(Theme.gap)\"#\nstruct Page {}\n",
        ),
    ]);
    let page = module(&g, "Page.swift");
    assert_eq!(page.imports, ["Theme.swift"]);
    assert_eq!(page.symbols.len(), 1);
}

#[test]
fn slashes_that_open_no_regular_expression_are_read_once() {
    for path in ["run.ts", "Run.swift"] {
        assert_maps_quickly(path, &"[/".repeat(100_000));
    }
}

#[test]
fn slashes_that_alternate_around_a_class_are_read_once() {
    assert_maps_quickly("run.ts", &"[/]".repeat(66_666));
}

#[test]
fn slashes_inside_a_template_interpolation_are_read_once() {
    for run in ["[/", "=/["] {
        let source = format!("const a=`${{{}", run.repeat(80_000));
        assert_maps_quickly("run.ts", &source);
    }
}

#[test]
fn raw_strings_without_a_closing_marker_are_read_once() {
    assert_maps_quickly("run.rs", &"r#\"".repeat(200_000));
    assert_maps_quickly("run.rs", &"r##\"x\"# ".repeat(100_000));
}
