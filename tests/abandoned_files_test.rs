//! Temporary files of a killed Kedvio are removed later, and nothing else is.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used)]
use kedvio::config::atomic_write;
use kedvio::state::artifacts::ArtifactStore;
use std::path::Path;
use std::time::{Duration, SystemTime};

const DAY: u64 = 24 * 60 * 60;

fn aged(path: &Path, seconds: u64) {
    let file = std::fs::File::create(path).unwrap();
    file.set_modified(SystemTime::now() - Duration::from_secs(seconds))
        .unwrap();
}

/// The id of a process that has ended.
fn ended() -> u32 {
    let mut child = std::process::Command::new("true").spawn().unwrap();
    child.wait().unwrap();
    child.id()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_write_removes_only_old_files_of_ended_writers() {
    let dir = tempfile::tempdir().unwrap();
    let (gone, live) = (ended(), std::process::id());
    let abandoned = dir.path().join(format!(".kedvio-write-{gone}-3"));
    aged(&abandoned, DAY + 60);
    let kept = [
        (format!(".kedvio-write-{gone}-4"), DAY - 600),
        (format!(".kedvio-write-{live}-999"), 9 * DAY),
        (".kedvio-write-0-1".into(), 9 * DAY),
        (".kedvio-write-abandoned".into(), 9 * DAY),
        (format!(".kedvio-write-{gone}"), 9 * DAY),
        (format!(".kedvio-write-{gone}-"), 9 * DAY),
        (format!(".kedvio-write-{gone}-3.bak"), 9 * DAY),
        (format!("my.kedvio-write-{gone}-3"), 9 * DAY),
    ];
    for (name, age) in &kept {
        aged(&dir.path().join(name), *age);
    }
    let folder = dir.path().join(format!(".kedvio-write-{gone}-7"));
    std::fs::create_dir(&folder).unwrap();

    atomic_write(&dir.path().join("settings.json"), b"{}").unwrap();

    assert!(!abandoned.exists());
    for (name, _) in &kept {
        assert!(dir.path().join(name).exists(), "{name}");
    }
    assert!(folder.exists());
}

#[test]
fn saving_an_original_removes_only_old_files_of_ended_writers() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("artifacts");
    std::fs::create_dir(&dir).unwrap();
    let (gone, live, id) = (ended(), std::process::id(), "a".repeat(64));
    for name in [format!("{id}.tmp.{gone}"), format!("{id}.meta.tmp.{gone}")] {
        aged(&dir.join(name), DAY + 60);
    }
    let mut kept = vec![
        format!("{id}.tmp.{live}"),
        format!("{id}.tmp.{gone}x"),
        format!("notes.tmp.{gone}"),
    ];
    for name in &kept {
        aged(&dir.join(name), 9 * DAY);
    }
    kept.sort();

    ArtifactStore::new(&dir).prune_if_due().unwrap();

    assert_eq!(names(&dir), kept);
}
