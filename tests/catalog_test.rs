//! Tests for embedded catalog loading, schema validation, and the no-`latest` linter.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use kedvio::catalog::{self, ToolKind};

/// The set of tools that must be present in the catalog, mapped to their kind.
const EXPECTED_TOOLS: &[(&str, ToolKind)] = &[
    ("markitdown", ToolKind::Python),
    ("context7", ToolKind::Node),
    ("serena", ToolKind::Python),
    ("codebase-memory", ToolKind::Native),
    ("ponytail", ToolKind::Plugin),
    ("rtk", ToolKind::Native),
];

#[test]
fn catalog_embedded_and_parseable() {
    let catalog = catalog::load_catalog().expect("catalog should parse");
    assert_eq!(
        catalog.meta.schema_version,
        catalog::SUPPORTED_SCHEMA_VERSION
    );
    assert_eq!(catalog.tools.len(), EXPECTED_TOOLS.len());
}

#[test]
fn all_expected_tools_present_with_correct_kinds() {
    let catalog = catalog::load_catalog().expect("catalog should parse");
    for (id, kind) in EXPECTED_TOOLS {
        let entry = catalog.tools.get(*id).unwrap_or_else(|| {
            panic!(
                "tool `{id}` missing from catalog; found: {:?}",
                catalog.tools.keys().collect::<Vec<_>>()
            )
        });
        assert_eq!(entry.r#type, *kind, "tool `{id}` has wrong type");
        assert_eq!(entry.id, *id);
    }
}

#[test]
fn every_tool_has_exact_version_and_full_metadata() {
    let catalog = catalog::load_catalog().expect("catalog should parse");
    for (id, entry) in &catalog.tools {
        assert!(!entry.version.is_empty(), "tool `{id}` has empty version");
        assert!(
            !entry.version.trim().eq_ignore_ascii_case("latest"),
            "tool `{id}` must not be pinned to `latest`"
        );
        assert!(!entry.name.is_empty(), "tool `{id}` has empty name");
        assert!(
            !entry.install_strategy.is_empty(),
            "tool `{id}` is missing install_strategy"
        );
        assert!(
            !entry.health_check.is_empty(),
            "tool `{id}` is missing health_check command"
        );
        assert!(
            !entry.supported_clients.is_empty(),
            "tool `{id}` lists no supported clients"
        );
    }
}

#[test]
fn type_specific_options_are_typed() {
    let catalog = catalog::load_catalog().expect("catalog should parse");

    let markitdown = &catalog.tools["markitdown"];
    assert!(
        markitdown.python.is_some(),
        "markitdown should have python options"
    );
    assert!(markitdown.node.is_none());
    assert!(markitdown.native.is_none());

    let context7 = &catalog.tools["context7"];
    assert!(context7.node.is_some(), "context7 should have node options");

    let ponytail = &catalog.tools["ponytail"];
    assert!(
        ponytail.plugin.is_some(),
        "ponytail should have plugin options"
    );

    let codebase_memory = &catalog.tools["codebase-memory"];
    assert!(
        codebase_memory.native.is_some(),
        "codebase-memory should have native options"
    );
    assert!(
        !codebase_memory.checksums.is_empty(),
        "codebase-memory should carry per-platform checksums"
    );
    assert!(
        !codebase_memory.download_urls.is_empty(),
        "codebase-memory should carry per-platform download urls"
    );
}

/// Linter: the string `latest` must never appear anywhere in the embedded
/// catalog, because every tool must be pinned to an exact version.
#[test]
fn linter_forbids_latest_anywhere() {
    let needle = "latest";
    assert!(
        !catalog::CATALOG_SOURCE.contains(needle),
        "catalog must not contain the substring `{needle}`: found at {}",
        catalog::CATALOG_SOURCE.find(needle).unwrap()
    );
}

#[test]
fn installers_use_the_catalogued_packages_and_versions() {
    use kedvio::integrations::{context7, markitdown, serena};
    let catalog = catalog::load_catalog().expect("catalog should parse");
    let python = |id: &str| {
        let tool = &catalog.tools[id];
        let options = tool.python.as_ref().expect("python options");
        (options.pip_package.as_str(), tool.version.as_str())
    };
    assert_eq!(
        python("markitdown"),
        (
            markitdown::DEFAULT_MARKITDOWN_PACKAGE,
            markitdown::DEFAULT_MARKITDOWN_VERSION
        )
    );
    assert_eq!(
        python("serena"),
        (
            serena::DEFAULT_SERENA_PACKAGE,
            serena::DEFAULT_SERENA_VERSION
        )
    );
    let tool = &catalog.tools["context7"];
    let options = tool.node.as_ref().expect("node options");
    assert_eq!(
        (options.npm_package.as_str(), tool.version.as_str()),
        (
            context7::DEFAULT_CONTEXT7_PACKAGE,
            context7::DEFAULT_CONTEXT7_VERSION
        )
    );
}
