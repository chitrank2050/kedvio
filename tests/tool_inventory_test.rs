//! Exercise the offline tool inventory against fresh and existing state.

#![allow(clippy::expect_used)]

#[cfg(unix)]
#[test]
fn json_inventory_reports_managed_versions_without_creating_state() {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let temp = tempfile::tempdir().expect("temporary directory");
    let root = temp.path().join("kedvio");
    let inventory = || {
        let output = Command::new(env!("CARGO_BIN_EXE_kedvio"))
            .args(["tools", "--json"])
            .env("KEDVIO_ROOT", &root)
            .output()
            .expect("run Kedvio");
        assert!(output.status.success(), "{:?}", output.stderr);
        let tools: Vec<serde_json::Value> =
            serde_json::from_slice(&output.stdout).expect("JSON inventory");
        tools
            .into_iter()
            .find(|tool| tool["id"] == "rtk")
            .expect("RTK catalogue entry")
    };

    let fresh = inventory();
    assert!(fresh["active_version"].is_null());
    assert!(!root.exists());

    let rtk = root.join("tools/rtk");
    fs::create_dir_all(rtk.join("0.1.0")).expect("tool directory");
    symlink("0.1.0", rtk.join("current")).expect("current link");
    let installed = inventory();
    assert_eq!(installed["active_version"], "0.1.0");
    assert_eq!(installed["version"], fresh["version"]);
    assert!(!installed["description"].as_str().unwrap_or("").is_empty());
}
