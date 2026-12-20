//! Quality commands a project supports, read from its manifest files.

use std::io::Read;
use std::path::Path;

/// Longest `package.json` or `pyproject.toml` that is read; larger manifests name no command.
const MANIFEST_LIMIT: u64 = 1024 * 1024;

/// A command to suggest, and the part of it that shows existing guidance already covers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ProjectCommand {
    pub(super) text: &'static str,
    pub(super) stem: &'static str,
}

const fn command(text: &'static str, stem: &'static str) -> ProjectCommand {
    ProjectCommand { text, stem }
}

/// Lint, test and fast check commands of a project; a list is empty when none is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectCommands {
    pub(super) lint: Vec<ProjectCommand>,
    pub(super) test: Vec<ProjectCommand>,
    pub(super) check: Vec<ProjectCommand>,
    pub(super) cargo: bool,
}

impl ProjectCommands {
    /// Reads the manifests nearest to `directory`, up to the root of its git repository.
    ///
    /// A project with several manifests gets the commands of each. Unreadable or malformed
    /// manifests contribute only the commands that do not depend on their contents.
    #[must_use]
    pub fn detect(directory: &Path) -> Self {
        // A relative path such as `.` has no parents to search.
        let directory = directory
            .canonicalize()
            .unwrap_or_else(|_| directory.to_path_buf());
        let in_repository = directory.ancestors().any(|path| path.join(".git").exists());
        for path in directory.ancestors() {
            let commands = Self::in_directory(path);
            if commands.is_some() || !in_repository || path.join(".git").exists() {
                return commands.unwrap_or_default();
            }
        }
        Self::default()
    }

    /// Returns `None` when the directory holds no recognised manifest.
    fn in_directory(directory: &Path) -> Option<Self> {
        let has = |name: &str| directory.join(name).is_file();
        let mut commands = Self::default();
        let mut found = false;
        if has("Cargo.toml") {
            found = true;
            commands.cargo = true;
            commands.lint.extend([
                command("cargo clippy --all-targets", "cargo clippy"),
                command("cargo fmt --check", "cargo fmt"),
            ]);
            commands
                .test
                .push(command("cargo test <target>", "cargo test"));
            commands.check.push(command("cargo check", "cargo check"));
        }
        if has("Package.swift") {
            found = true;
            commands
                .test
                .push(command("swift test --filter <target>", "swift test"));
            commands.check.push(command("swift build", "swift build"));
        }
        if has("package.json") {
            found = true;
            commands.add_node_scripts(&read_manifest(&directory.join("package.json")));
        }
        if has("pyproject.toml") {
            found = true;
            // Ruff is optional, so it is named only where the project mentions it.
            if read_manifest(&directory.join("pyproject.toml")).contains("ruff") {
                commands.lint.push(command("ruff check", "ruff check"));
            }
            commands.test.push(command("pytest <target>", "pytest"));
        }
        if has("go.mod") {
            found = true;
            commands.lint.extend([
                command("go vet ./...", "go vet"),
                command("gofmt -l .", "gofmt"),
            ]);
            commands
                .test
                .push(command("go test ./<package>", "go test"));
            commands.check.push(command("go build ./...", "go build"));
        }
        found.then_some(commands)
    }

    /// Adds only scripts the package defines, since npm has no built-in lint, test or check.
    fn add_node_scripts(&mut self, manifest: &str) {
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(manifest) else {
            return;
        };
        let script = |name: &str| manifest["scripts"][name].as_str();
        if script("lint").is_some() {
            self.lint.push(command("npm run lint", "npm run lint"));
        }
        // `npm init` writes a placeholder test script that always fails.
        if script("test").is_some_and(|body| !body.contains("no test specified")) {
            self.test.push(command("npm test", "npm test"));
        }
        if script("typecheck").is_some() {
            self.check
                .push(command("npm run typecheck", "npm run typecheck"));
        } else if script("build").is_some() {
            self.check.push(command("npm run build", "npm run build"));
        }
    }
}

/// Reads a manifest as text, or nothing when it is unreadable or too large.
fn read_manifest(path: &Path) -> String {
    let mut text = String::new();
    let read = std::fs::File::open(path)
        .and_then(|file| file.take(MANIFEST_LIMIT + 1).read_to_string(&mut text));
    match read {
        Ok(length) if length as u64 <= MANIFEST_LIMIT => text,
        _ => String::new(),
    }
}
