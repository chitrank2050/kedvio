//! Managed directory layout for kedvio.

use std::path::{Path, PathBuf};

/// Root application-support directory name.
const APP_DIR: &str = "Kedvio";

/// All directories and files kedvio manages under the user's home.
#[derive(Debug, Clone)]
pub struct KedvioPaths {
    /// Root: `~/Library/Application Support/Kedvio/` (macOS).
    pub root: PathBuf,
    /// Bundled runtime toolchains.
    pub runtimes: PathBuf,
    /// Installed tools.
    pub tools: PathBuf,
    /// Download cache.
    pub cache: PathBuf,
    /// Staging area for in-flight installs (cleaned on exit).
    pub staging: PathBuf,
    /// Install receipts (ledger of client config changes).
    pub receipts: PathBuf,
    /// Pre-install config backups for rollback.
    pub backups: PathBuf,
    /// Log output.
    pub logs: PathBuf,
    /// Lockfile for process exclusivity.
    pub lock: PathBuf,
    /// State database (JSON).
    pub state: PathBuf,
    /// Optional local savings metrics ledger.
    pub metrics: PathBuf,
    /// Lockfile for serialized metrics updates.
    pub metrics_lock: PathBuf,
    /// Opt-in marker enabling the experimental Claude Code output optimizer.
    pub optimizer_enabled: PathBuf,
    /// Reversible breadcrumb artifact store.
    pub artifacts: PathBuf,
}

/// The user's home folder, where the agents keep their settings.
///
/// # Errors
///
/// Fails when `HOME` is unset or isn't a full path, which would mean the current folder.
pub fn home() -> Result<PathBuf, crate::core::error::KedvioError> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| home.is_absolute())
        .ok_or_else(|| {
            crate::core::error::KedvioError::Other(
                "HOME must be set to the full path of your home folder".into(),
            )
        })
}

impl KedvioPaths {
    /// Resolves the platform-specific kedvio root and derives all subpaths.
    ///
    /// Respects the `KEDVIO_ROOT` environment variable when present, enabling
    /// isolated temporary state during testing and benchmarks.
    ///
    /// # Errors
    ///
    /// Returns [`crate::core::error::KedvioError::Other`] if `KEDVIO_ROOT` is a relative path or no
    /// home directory can be resolved.
    pub fn new() -> Result<Self, crate::core::error::KedvioError> {
        // An empty value counts as unset. As a path it would mean whatever folder you are in.
        if let Some(root) = std::env::var_os("KEDVIO_ROOT").filter(|root| !root.is_empty()) {
            let root = PathBuf::from(root);
            if !root.is_absolute() {
                return Err(crate::core::error::KedvioError::Other(format!(
                    "KEDVIO_ROOT must be a full path, not '{}'",
                    root.display()
                )));
            }
            return Ok(Self::from_root(root));
        }
        let Some(project) = directories::ProjectDirs::from("", "", APP_DIR) else {
            return Err(crate::core::error::KedvioError::Other(
                "could not resolve kedvio home directory".into(),
            ));
        };
        Ok(Self::from_root(project.data_dir().to_path_buf()))
    }

    /// Builds paths from an explicit root (useful for tests).
    pub fn from_root(root: PathBuf) -> Self {
        Self {
            root: root.clone(),
            runtimes: root.join("runtimes"),
            tools: root.join("tools"),
            cache: root.join("cache"),
            staging: root.join("staging"),
            receipts: root.join("receipts"),
            backups: root.join("backups"),
            logs: root.join("logs"),
            lock: root.join("lock"),
            state: root.join("state.json"),
            metrics: root.join("metrics.jsonl"),
            metrics_lock: root.join("metrics.lock"),
            optimizer_enabled: root.join("optimizer.enabled"),
            artifacts: root.join("artifacts"),
        }
    }

    /// Creates all subdirectories if they do not already exist.
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        // Creating the first of these creates the root. An existing root keeps its mode, because
        // KEDVIO_ROOT can point at a folder with other uses.
        for dir in [
            &self.runtimes,
            &self.tools,
            &self.cache,
            &self.staging,
            &self.receipts,
            &self.backups,
            &self.logs,
            &self.artifacts,
        ] {
            create_private_dir(dir)?;
        }
        Ok(())
    }

    /// Returns the staging root.
    pub fn staging_root(&self) -> &Path {
        &self.staging
    }
}

/// Creates `dir` and any missing parents for this user only.
///
/// Backups, receipts and converted documents can hold secrets, so a folder that an earlier
/// version left readable by other users is closed too.
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        builder.mode(0o700).create(dir)?;
        // A linked folder is the user's own choice of place, perhaps shared, so it keeps its mode.
        let meta = std::fs::symlink_metadata(dir)?;
        if meta.is_dir() && meta.permissions().mode() & 0o077 != 0 {
            // A sandboxed agent may not change it; its command must still run.
            let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
        }
        Ok(())
    }
    #[cfg(not(unix))]
    builder.create(dir)
}

#[cfg(all(test, unix))]
#[allow(clippy::unwrap_used)]
mod private_dir_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn state_folders_are_closed_to_other_users() {
        let temp = tempfile::tempdir().unwrap();
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let paths = KedvioPaths::from_root(temp.path().join("new"));
        paths.ensure_dirs().unwrap();
        for dir in [&paths.root, &paths.backups, &paths.cache, &paths.receipts] {
            assert_eq!(mode(dir), 0o700, "{}", dir.display());
        }

        let open = |path: &Path| {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        open(&paths.root);
        open(&paths.backups);
        paths.ensure_dirs().unwrap();
        assert_eq!(
            mode(&paths.backups),
            0o700,
            "an older install is closed too"
        );
        assert_eq!(
            mode(&paths.root),
            0o755,
            "a root the user chose is left alone"
        );

        let shared = temp.path().join("shared");
        std::fs::create_dir(&shared).unwrap();
        open(&shared);
        std::fs::remove_dir(&paths.cache).unwrap();
        std::os::unix::fs::symlink(&shared, &paths.cache).unwrap();
        paths.ensure_dirs().unwrap();
        assert_eq!(mode(&shared), 0o755, "a linked folder is left alone");
    }
}
