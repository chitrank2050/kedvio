//! Where Claude Code and Codex keep their settings.
//!
//! `CLAUDE_CONFIG_DIR` and `CODEX_HOME` can move them. The Mac app and other terminals may not see
//! those variables, so the folder an agent is set up in is recorded, and stays in use until
//! nothing of Kedvio's is left there.

use crate::core::paths::KedvioPaths;
use crate::state::lock::StateLock;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

struct Agent {
    client: &'static str,
    variable: &'static str,
    folder: &'static str,
    instructions: &'static str,
    record: &'static str,
    /// Records where the agent keeps the plugins Kedvio installed.
    plugins: &'static str,
}

const AGENTS: [Agent; 2] = [
    Agent {
        client: "claude",
        variable: "CLAUDE_CONFIG_DIR",
        folder: ".claude",
        instructions: "CLAUDE.md",
        record: "folder-claude",
        plugins: "plugins-claude",
    },
    Agent {
        client: "codex",
        variable: "CODEX_HOME",
        folder: ".codex",
        instructions: "AGENTS.md",
        record: "folder-codex",
        plugins: "plugins-codex",
    },
];

/// Whether `name` is a record this module keeps among the receipts.
pub(crate) fn is_record(name: &str) -> bool {
    AGENTS
        .iter()
        .any(|agent| agent.record == name || agent.plugins == name)
}

/// The full path of `relative`, a path under `home` such as `.codex/config.toml`.
pub(crate) fn path(home: &Path, relative: impl AsRef<Path>) -> PathBuf {
    let relative = relative.as_ref();
    for (agent, moved) in AGENTS.iter().zip(moved(home)) {
        let Some(folder) = moved else { continue };
        // Claude Code keeps this one beside its folder, or inside a folder that was moved.
        if agent.client == "claude" && relative == Path::new(".claude.json") {
            return folder.join(relative);
        }
        if let Ok(rest) = relative.strip_prefix(agent.folder) {
            return if rest.as_os_str().is_empty() {
                folder.clone()
            } else {
                folder.join(rest)
            };
        }
    }
    home.join(relative)
}

/// The path under `home` that [`path`] turns into `path`.
pub(crate) fn relative(home: &Path, path: &Path) -> Option<PathBuf> {
    for (agent, moved) in AGENTS.iter().zip(moved(home)) {
        if let Some(Ok(rest)) = moved.as_ref().map(|folder| path.strip_prefix(folder)) {
            return Some(if rest == Path::new(".claude.json") {
                rest.into()
            } else {
                Path::new(agent.folder).join(rest)
            });
        }
    }
    path.strip_prefix(home).ok().map(Into::into)
}

/// The folders under which files of `home` are kept.
pub(crate) fn roots(home: &Path) -> impl Iterator<Item = &Path> + use<'_> {
    std::iter::once(home).chain(moved(home).iter().flatten().map(PathBuf::as_path))
}

/// Takes Kedvio's lock for a change, and records the agents' folders the change will use.
pub(crate) fn lock(paths: &KedvioPaths) -> std::io::Result<StateLock> {
    let lock = StateLock::acquire(&paths.lock)?;
    remember(paths)?;
    Ok(lock)
}

/// Records the folder of each agent that nothing is set up for yet.
pub(crate) fn remember(paths: &KedvioPaths) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Ok(());
    };
    if !KedvioPaths::new().is_ok_and(|own| own.root == paths.root) {
        return Ok(());
    }
    for (agent, moved) in AGENTS.iter().zip(moved(&home)) {
        // Earlier versions didn't record this.
        if plugin(paths, agent)
            && !paths.receipts.join(agent.plugins).exists()
            && !plugins_unclear(&home, agent.client)
        {
            remember_plugins(paths, agent.client)?;
        }
        let record = paths.receipts.join(agent.record);
        if in_use(&home, paths, agent) {
            continue;
        }
        match moved.as_ref().and_then(|folder| folder.to_str()) {
            Some(folder) => {
                paths.ensure_dirs()?;
                crate::config::atomic_write(&record, folder.as_bytes())?;
            }
            None => match std::fs::remove_file(&record) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
                _ => {}
            },
        }
    }
    Ok(())
}

/// Says that `client` reads another folder than the one Kedvio uses.
pub(crate) fn unread(home: &Path, client: &str, name: &str) -> Option<String> {
    let (agent, moved) = AGENTS
        .iter()
        .zip(moved(home))
        .find(|(agent, _)| agent.client == client)?;
    if std::env::var_os("HOME").is_none_or(|real| Path::new(&real) != home) {
        return None;
    }
    let variable = agent.variable;
    let ours = path(home, agent.folder);
    let Some(set) = std::env::var_os(variable).filter(|value| !value.is_empty()) else {
        // The Mac app never has the variable, so only someone at a terminal can be missing it.
        return (moved.is_some() && std::io::stdout().is_terminal()).then(|| {
            format!(
                "Kedvio is set up in {}, but {variable} isn't set in this terminal. {name} started here reads its usual folder, where Kedvio has no effect",
                ours.display()
            )
        });
    };
    if !Path::new(&set).is_absolute() {
        return Some(format!(
            "{variable} is not a full path, so Kedvio uses {}. {name} may read another folder",
            ours.display()
        ));
    }
    // Setting Claude Code's variable moves `.claude.json`, even when it names the usual folder.
    let same = super::reads_folder(variable, &ours) && (client != "claude" || moved.is_some());
    (!same).then(|| {
        format!(
            "{variable} points {name} to another folder, but Kedvio is set up in {}. What it set up there has no effect while {variable} is set. To move it, run `kedvio uninstall --keep-cache`, then `kedvio setup`",
            ours.display()
        )
    })
}

/// The folder of each agent, where it isn't the usual one. A variable applies only to the user's
/// real home, and the answer stays the same for as long as this process runs.
fn moved(home: &Path) -> &'static [Option<PathBuf>; 2] {
    static MOVED: OnceLock<[Option<PathBuf>; 2]> = OnceLock::new();
    static USUAL: [Option<PathBuf>; 2] = [None, None];
    if std::env::var_os("HOME").is_none_or(|real| Path::new(&real) != home) {
        return &USUAL;
    }
    MOVED.get_or_init(|| {
        let Ok(paths) = KedvioPaths::new() else {
            return [None, None];
        };
        AGENTS.each_ref().map(|agent| {
            let full = |path: PathBuf| path.is_absolute().then_some(path);
            let set = std::env::var_os(agent.variable)
                .and_then(|value| full(value.into()))
                .filter(|path| agent.client == "claude" || *path != home.join(agent.folder));
            let recorded = recorded(&paths, agent.record);
            if set.is_none() && recorded.is_none() {
                return None;
            }
            if in_use(home, &paths, agent) {
                recorded
            } else {
                set
            }
        })
    })
}

fn recorded(paths: &KedvioPaths, record: &str) -> Option<PathBuf> {
    let folder = std::fs::read_to_string(paths.receipts.join(record)).ok()?;
    Some(PathBuf::from(folder)).filter(|folder| folder.is_absolute())
}

/// The folder an agent keeps its plugins in: the one recorded when Kedvio installed a plugin there,
/// or else the one the agent reads now.
pub(crate) fn plugins(home: &Path, client: &str) -> PathBuf {
    let Some((agent, moved)) = AGENTS
        .iter()
        .zip(moved(home))
        .find(|(agent, _)| agent.client == client)
    else {
        return home.to_path_buf();
    };
    let usual = || path(home, agent.folder);
    if std::env::var_os("HOME").is_none_or(|real| Path::new(&real) != home) {
        return usual();
    }
    KedvioPaths::new()
        .ok()
        .filter(|paths| plugin(paths, agent))
        .and_then(|paths| {
            recorded(&paths, agent.plugins).or_else(|| match holding(home, agent).as_slice() {
                [only] => Some(only.clone()),
                _ => None,
            })
        })
        .or_else(|| {
            std::env::var_os(agent.variable)
                .filter(|set| moved.is_none() && !set.is_empty())
                .map(Into::into)
        })
        .unwrap_or_else(usual)
}

/// Whether an earlier version installed Ponytail without recording where, and it is now both in
/// the usual folder and in the one the variable names. One of them can be the user's own.
pub(crate) fn plugins_unclear(home: &Path, client: &str) -> bool {
    std::env::var_os("HOME").is_some_and(|real| Path::new(&real) == home)
        && AGENTS
            .iter()
            .find(|agent| agent.client == client)
            .zip(KedvioPaths::new().ok())
            .is_some_and(|(agent, paths)| {
                plugin(&paths, agent)
                    && recorded(&paths, agent.plugins).is_none()
                    && holding(home, agent).len() > 1
            })
}

/// Which of the folder the variable names and the usual one have Ponytail.
fn holding(home: &Path, agent: &Agent) -> Vec<PathBuf> {
    let usual = home.join(agent.folder);
    std::env::var_os(agent.variable)
        .filter(|set| !set.is_empty())
        .map(PathBuf::from)
        .filter(|_| !super::reads_folder(agent.variable, &usual))
        .into_iter()
        .chain([usual])
        .filter(|folder| folder.join("plugins/cache/ponytail").is_dir())
        .collect()
}

/// Records the folder `client` keeps its plugins in, before Kedvio installs one there.
pub(crate) fn remember_plugins(paths: &KedvioPaths, client: &str) -> std::io::Result<()> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Ok(());
    };
    let Some(agent) = AGENTS.iter().find(|agent| agent.client == client) else {
        return Ok(());
    };
    if !KedvioPaths::new().is_ok_and(|own| own.root == paths.root) {
        return Ok(());
    }
    let folder = std::path::absolute(plugins(&home, client))?;
    if let Some(folder) = folder.to_str() {
        paths.ensure_dirs()?;
        crate::config::atomic_write(&paths.receipts.join(agent.plugins), folder.as_bytes())?;
    }
    Ok(())
}

/// The variables that make an agent started by Kedvio use the folder its plugins are in, or that
/// must be unset for that.
pub(crate) fn plugin_variables(home: &Path) -> [(&'static str, Option<PathBuf>); 2] {
    AGENTS.each_ref().map(|agent| {
        let folder = plugins(home, agent.client);
        // Naming Claude Code's usual folder moves its JSON file, so that is only done if the
        // user did.
        let named = std::env::var_os(agent.variable).is_some_and(|set| Path::new(&set) == folder);
        let usual = folder == home.join(agent.folder);
        (agent.variable, (named || !usual).then_some(folder))
    })
}

/// Whether Kedvio installed a plugin in `agent`. The agent keeps it in the folder it reads itself,
/// so this doesn't say where the rest is.
fn plugin(paths: &KedvioPaths, agent: &Agent) -> bool {
    receipts(paths).any(|(name, path)| name.starts_with("ponytail-") && lists(&path, agent))
}

fn receipts(paths: &KedvioPaths) -> impl Iterator<Item = (String, PathBuf)> + use<> {
    std::fs::read_dir(&paths.receipts)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| (entry.file_name().to_string_lossy().into(), entry.path()))
}

/// Whether the receipt of a tool at `path` names `agent`.
fn lists(path: &Path, agent: &Agent) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "json")
        && std::fs::read(path)
            .ok()
            .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok())
            .is_some_and(|receipt| receipt["clients"].get(agent.client).is_some())
}

/// Whether anything but a plugin is set up for `agent`.
fn in_use(home: &Path, paths: &KedvioPaths, agent: &Agent) -> bool {
    let folder = recorded(paths, agent.record).unwrap_or_else(|| home.join(agent.folder));
    if std::fs::read(folder.join(agent.instructions))
        .is_ok_and(|text| String::from_utf8_lossy(&text).contains("BEGIN KEDVIO "))
    {
        return true;
    }
    receipts(paths).any(|(name, path)| match name.strip_prefix(agent.client) {
        // Claude Desktop is another program. Locks and backups stay after a removal.
        Some(rest) => {
            !rest.starts_with("_desktop")
                && !rest.starts_with("%5Fdesktop")
                && !rest.ends_with(".lock")
                && !rest.ends_with(".bak")
        }
        None => !name.starts_with("ponytail-") && lists(&path, agent),
    })
}
