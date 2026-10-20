//! Synthetic evaluation evidence must remain tied to its reviewed fixture inputs.
#![allow(clippy::unwrap_used)]

use sha2::{Digest, Sha256};

#[test]
fn evaluation_manifest_matches_public_fixture_bytes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/pack-evaluation")
        .canonicalize()
        .unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("manifest.json")).unwrap()).unwrap();
    let records = manifest["records"].as_array().unwrap();
    assert_eq!(records.len(), 70);
    for record in records {
        let relative = record["path"].as_str().unwrap();
        let path = root.join(relative).canonicalize().unwrap();
        assert!(path.starts_with(&root), "fixture escapes corpus");
        assert_eq!(
            hex::encode(Sha256::digest(std::fs::read(path).unwrap())),
            record["sha256"].as_str().unwrap(),
            "unrecorded fixture change: {relative}"
        );
        assert!(
            record["provenance"]
                .as_str()
                .unwrap()
                .starts_with("Synthetic")
        );
    }
}
