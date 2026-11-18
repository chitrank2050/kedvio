//! Explicit local Rust import bindings resolve without guessing across ambiguous scopes.
#![allow(clippy::unwrap_used)]

use kedvio::commands::map::{MapOptions, build_graph};
use std::{fs, path::Path};
use tempfile::TempDir;

fn write(root: &Path, path: &str, source: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, source).unwrap();
}

fn linked(root: &TempDir, path: &str) -> Vec<String> {
    let graph = build_graph(&MapOptions {
        dir: root.path().into(),
        max_tokens: 4000,
        max_file_size: 1_048_576,
        json: true,
    })
    .unwrap();
    graph
        .modules
        .into_iter()
        .find(|module| module.path == path)
        .unwrap()
        .imports
}

#[test]
fn crate_root_import_binding_leads_to_its_declaring_file() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/lib.rs",
        "mod db; mod command; use db::Db;\n",
    );
    write(root.path(), "src/db.rs", "pub struct Db;\n");
    write(root.path(), "src/command.rs", "use crate::Db;\n");
    assert_eq!(linked(&root, "src/command.rs"), ["src/db.rs"]);
}

#[test]
fn grouped_aliases_and_explicit_local_binding_chains_are_followed() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/lib.rs",
        "mod db; mod api; mod command; pub use crate::api::{Database as Store};\n",
    );
    write(root.path(), "src/db.rs", "pub struct Db;\n");
    write(
        root.path(),
        "src/api.rs",
        "pub use crate::db::{self, Db as Database};\n",
    );
    write(root.path(), "src/command.rs", "use crate::Store;\n");
    assert_eq!(linked(&root, "src/command.rs"), ["src/db.rs"]);
}

#[test]
fn explicit_module_aliases_keep_their_known_owner() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/lib.rs", "mod db; mod api; mod command;\n");
    write(root.path(), "src/db.rs", "pub struct Thing;\n");
    write(root.path(), "src/api.rs", "pub use crate::db as storage;\n");
    write(
        root.path(),
        "src/command.rs",
        "use crate::api::storage::Thing;\n",
    );
    assert_eq!(linked(&root, "src/command.rs"), ["src/db.rs"]);
}

#[test]
fn self_and_super_aliases_forward_only_within_known_modules() {
    let root = TempDir::new().unwrap();
    write(root.path(), "src/lib.rs", "mod db; mod api; mod command;\n");
    write(root.path(), "src/db.rs", "pub struct Db;\n");
    write(
        root.path(),
        "src/api/mod.rs",
        "mod storage; mod nested; pub use self::storage::Thing as Local; pub use self::nested::ParentAlias;\n",
    );
    write(root.path(), "src/api/storage.rs", "pub struct Thing;\n");
    write(
        root.path(),
        "src/api/nested.rs",
        "pub use super::super::db::Db as ParentAlias;\n",
    );
    write(
        root.path(),
        "src/command.rs",
        "use crate::api::{Local, ParentAlias};\n",
    );
    assert_eq!(
        linked(&root, "src/command.rs"),
        ["src/api/storage.rs", "src/db.rs"]
    );
}

#[test]
fn shared_source_with_competing_crate_bindings_stays_unlinked() {
    let root = TempDir::new().unwrap();
    write(
        root.path(),
        "src/lib.rs",
        "mod shared; mod left; use crate::left::Thing;\n",
    );
    write(
        root.path(),
        "src/main.rs",
        "mod shared; mod right; use crate::right::Thing;\n",
    );
    write(root.path(), "src/left.rs", "pub struct Thing;\n");
    write(root.path(), "src/right.rs", "pub struct Thing;\n");
    write(root.path(), "src/shared.rs", "use crate::Thing;\n");
    assert!(linked(&root, "src/shared.rs").is_empty());
}

#[test]
fn cycles_duplicates_and_local_declaration_collisions_stay_unlinked() {
    for root_source in [
        "mod a; mod b; mod command; use crate::a::Thing; use crate::b::Thing;",
        "mod a; mod b; mod command; struct Thing; use crate::a::Thing;",
    ] {
        let root = TempDir::new().unwrap();
        write(root.path(), "src/lib.rs", root_source);
        write(root.path(), "src/a.rs", "pub struct Thing;\n");
        write(root.path(), "src/b.rs", "pub struct Thing;\n");
        write(root.path(), "src/command.rs", "use crate::Thing;\n");
        assert!(linked(&root, "src/command.rs").is_empty());
    }
    let root = TempDir::new().unwrap();
    write(root.path(), "src/lib.rs", "mod a; mod b; mod command;\n");
    write(root.path(), "src/a.rs", "pub use crate::b::Thing;\n");
    write(root.path(), "src/b.rs", "pub use crate::a::Thing;\n");
    write(root.path(), "src/command.rs", "use crate::a::Thing;\n");
    assert!(linked(&root, "src/command.rs").is_empty());
}

#[test]
fn glob_external_conditional_and_nested_unanchored_bindings_are_not_inferred() {
    for binding in [
        "pub use crate::db::*;",
        "pub use external::Thing;",
        "#[cfg(feature = \"optional\")] pub use crate::db::Thing;",
        "#[custom({})] pub use crate::db::Thing;",
        "pub use db::Thing;",
    ] {
        let root = TempDir::new().unwrap();
        write(root.path(), "src/lib.rs", "mod db; mod api; mod command;\n");
        write(root.path(), "src/db.rs", "pub struct Thing;\n");
        write(root.path(), "src/api.rs", binding);
        write(root.path(), "src/command.rs", "use crate::api::Thing;\n");
        assert!(linked(&root, "src/command.rs").is_empty(), "{binding}");
        write(root.path(), "src/command.rs", "use crate::db::*;\n");
        assert_eq!(linked(&root, "src/command.rs"), ["src/db.rs"]);
    }
}

#[test]
fn long_import_binding_chains_are_bounded() {
    for length in [4, 17, 18, 20] {
        let root = TempDir::new().unwrap();
        let declarations: String = (0..length).map(|n| format!("mod m{n}; ")).collect();
        write(
            root.path(),
            "src/lib.rs",
            &format!("{declarations} mod command;"),
        );
        for n in 0..length {
            let source = if n + 1 == length {
                "pub struct Thing;".to_string()
            } else {
                format!("pub use crate::m{}::Thing;", n + 1)
            };
            write(root.path(), &format!("src/m{n}.rs"), &source);
        }
        write(root.path(), "src/command.rs", "use crate::m0::Thing;\n");
        let imports = linked(&root, "src/command.rs");
        if length <= 17 {
            assert_eq!(imports, [format!("src/m{}.rs", length - 1)]);
        } else {
            assert!(imports.is_empty());
        }
    }
}
