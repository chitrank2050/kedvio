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

#[test]
fn a_refresh_removes_only_old_temporary_snapshots() {
    use kedvio::{core::paths::KedvioPaths, metrics::transcripts};
    let temp = tempfile::tempdir().unwrap();
    let paths = KedvioPaths::from_root(temp.path().join("state"));
    let source = temp.path().join("source");
    std::fs::create_dir(&source).unwrap();
    transcripts::enable(&paths, &source, transcripts::History::Existing).unwrap();
    let dir = std::fs::read_dir(&paths.root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.join("snapshot.json").exists())
        .unwrap();
    let id = "0a".repeat(16);
    let abandoned = dir.join(format!("snapshot-{id}.tmp"));
    aged(&abandoned, DAY + 60);
    let fresh = dir.join(format!("snapshot-{}.tmp", "1b".repeat(16)));
    aged(&fresh, DAY - 600);
    let mut kept = vec![fresh];
    for name in [
        format!("snapshot-{id}0.tmp"),
        format!("snapshot-{}.tmp", "4D".repeat(16)),
        format!("snapshot-{id}.tmp.bak"),
        format!("my-snapshot-{id}.tmp"),
        "snapshot-notes.tmp".into(),
    ] {
        aged(&dir.join(&name), 9 * DAY);
        kept.push(dir.join(name));
    }
    let folder = dir.join(format!("snapshot-{}.tmp", "2c".repeat(16)));
    std::fs::create_dir(&folder).unwrap();
    std::fs::File::open(&folder)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(9 * DAY))
        .unwrap();
    kept.push(folder);
    // An old link to an old file: neither goes.
    let target = temp.path().join("target");
    aged(&target, 9 * DAY);
    let link = dir.join(format!("snapshot-{}.tmp", "3d".repeat(16)));
    std::os::unix::fs::symlink(&target, &link).unwrap();
    let touched = std::process::Command::new("touch")
        .args(["-h", "-t", "202001010000"])
        .arg(&link)
        .status()
        .unwrap();
    assert!(touched.success());
    kept.extend([link, target]);

    transcripts::refresh(&paths, &source).unwrap();

    assert!(!abandoned.exists());
    for path in kept {
        assert!(path.symlink_metadata().is_ok(), "{}", path.display());
    }
}
