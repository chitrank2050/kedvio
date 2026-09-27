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

impl KedvioPaths {
    /// Resolves the platform-specific kedvio root and derives all subpaths.
    ///
    /// Respects the `KEDVIO_ROOT` environment variable when present, enabling
    /// isolated temporary state during testing and benchmarks.
    ///
    /// # Errors
    ///
    /// Returns [`crate::core::error::KedvioError::Other`] if no home directory can be resolved.
    pub fn new() -> Result<Self, crate::core::error::KedvioError> {
        if let Some(root) = std::env::var_os("KEDVIO_ROOT") {
            return Ok(Self::from_root(PathBuf::from(root)));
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
        for dir in [
            &self.root,
            &self.runtimes,
            &self.tools,
            &self.cache,
            &self.staging,
            &self.receipts,
            &self.backups,
            &self.logs,
            &self.artifacts,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Returns the staging root.
    pub fn staging_root(&self) -> &Path {
        &self.staging
    }
}
