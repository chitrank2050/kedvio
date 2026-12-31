//! What a person sees when they run setup in a terminal: pick tools, pick agents, review, apply.
//! Scripts, `--yes`, `--json` and `--dry-run` never reach this module.

use std::io;

use crate::clients::DetectedClient;
use crate::commands::plan::SetupPlan;
use crate::core::error::KedvioError;
use crate::core::paths::KedvioPaths;

/// Every catalogue tool as id, name and what it does for the person choosing it.
const TOOLS: [(&str, &str, &str); 6] = [
    (
        "rtk",
        "RTK",
        "recommended: shortens command output before your agent reads it",
    ),
    (
        "context7",
        "Context7",
        "recommended: looks up current library documentation",
    ),
    (
        "serena",
        "Serena",
        "recommended: finds and edits code by symbol instead of whole files",
    ),
    (
        "markitdown",
        "MarkItDown",
        "recommended: turns PDFs and Office files into Markdown",
    ),
    (
        "ponytail",
        "Ponytail",
        "recommended: asks your agent to write less code",
    ),
    (
        "codebase-memory",
        "Codebase Memory",
        "indexes your code; keeps a background process running",
    ),
];

fn prompt<T>(result: io::Result<T>) -> Result<Option<T>, KedvioError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(KedvioError::Other(format!("Setup prompt failed: {error}"))),
    }
}

pub(super) fn begin() -> Result<(), KedvioError> {
    Ok(cliclack::intro(" Kedvio setup ")?)
}

pub(super) fn cancelled() -> Result<(), KedvioError> {
    Ok(cliclack::outro_cancel("Nothing was changed.")?)
}

/// The chosen tool ids, or `None` when the person backed out.
pub(super) fn tools(paths: &KedvioPaths) -> Result<Option<Vec<String>>, KedvioError> {
    let mut select =
        cliclack::multiselect("Which tools do you want? Space selects, Enter continues");
    let catalogue =
        crate::catalog::load_catalog().map_err(|e| KedvioError::Other(e.to_string()))?;
    for (id, name, hint) in TOOLS {
        let installed = catalogue
            .tools
            .get(id)
            .is_some_and(|entry| super::verify_receipt(paths, id, name, &entry.version).verified);
        let hint = if installed {
            format!("installed; {hint}")
        } else {
            hint.to_string()
        };
        select = select.item(id.to_string(), name, hint);
    }
    prompt(select.interact())
}

/// The chosen agent ids, or `None` when the person backed out.
pub(super) fn clients(detected: &[DetectedClient]) -> Result<Option<Vec<String>>, KedvioError> {
    if detected.is_empty() {
        return Err(KedvioError::Other(
            "No supported agent found. Install Claude Code, Codex or OpenCode, then run `kedvio setup` again".into(),
        ));
    }
    let mut select =
        cliclack::multiselect("Which agents should use them? Space selects, Enter continues");
    for client in detected {
        select = select.item(client.id.to_string(), client.name, "");
    }
    prompt(select.interact())
}

/// The plan in plain words: who it is for, then each download with its size.
fn review(plan: &SetupPlan) -> String {
    let clients: Vec<_> = plan
        .clients
        .iter()
        .map(|client| client.name.as_str())
        .collect();
    let mut text = format!("For {}\n", clients.join(", "));
    let steps = || plan.tool_steps.iter().chain(&plan.runtime_steps);
    let width = steps().map(|step| step.name.len()).max().unwrap_or(0);
    for step in steps() {
        let size = step.estimated_size.as_deref().unwrap_or("");
        text.push_str(format!("\n{:<width$}  {size}", step.name).trim_end());
    }
    if plan
        .tool_steps
        .iter()
        .any(|step| step.name == "Codebase Memory")
    {
        text.push_str("\n\nCodebase Memory keeps a background process running for your user.\nIt may watch and index projects, and can serve a local web page.");
    }
    text
}

pub(super) fn confirm(plan: &SetupPlan) -> Result<bool, KedvioError> {
    // Nothing to download still means settings to change, so it still needs a yes.
    let question = if plan.is_empty() {
        "Everything is already installed. Update your agents' and Kedvio's settings to match?"
    } else {
        cliclack::note("Kedvio will install", review(plan))?;
        "Install these and update your agents' settings?"
    };
    Ok(prompt(cliclack::confirm(question).initial_value(false).interact())?.unwrap_or(false))
}

pub(super) fn finished(plan: &SetupPlan, seconds: f64) -> Result<(), KedvioError> {
    let clients: Vec<_> = plan
        .clients
        .iter()
        .map(|client| client.name.as_str())
        .collect();
    let next = if clients.is_empty() {
        "Run `kedvio doctor` to check the setup.".to_string()
    } else {
        format!(
            "Start a new session in {} to use them. `kedvio doctor` checks the setup.",
            clients.join(", ")
        )
    };
    Ok(cliclack::outro(format!(
        "Installed in {seconds:.0}s. {next}"
    ))?)
}

/// One step's spinner, in the guided style or the plain one.
pub(super) enum Progress {
    Guided(cliclack::ProgressBar),
    Plain(indicatif::ProgressBar),
}

impl Progress {
    pub(super) fn start(guided: bool, message: &str) -> Self {
        if guided {
            let bar = cliclack::spinner();
            bar.start(message);
            Self::Guided(bar)
        } else {
            Self::Plain(super::create_spinner(message))
        }
    }

    /// Reports how the step ended and hands its result back.
    pub(super) fn end<T>(
        self,
        result: Result<T, KedvioError>,
        name: &str,
        json: bool,
    ) -> Result<T, KedvioError> {
        match (&self, &result) {
            (Self::Guided(bar), Ok(_)) => bar.stop(format!("Installed {name}")),
            (Self::Guided(bar), Err(_)) => bar.error(format!("Couldn't install {name}")),
            (Self::Plain(bar), _) => {
                bar.finish_and_clear();
                if result.is_ok() && !json {
                    println!("  ✓ Installed {name}");
                }
            }
        }
        result
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::commands::plan::{RECOMMENDED_TOOLS, SUPPORTED_TOOLS, build_plan_for_tools};

    #[test]
    fn picker_offers_the_whole_catalogue_and_marks_the_recommended_bundle() {
        let mut offered: Vec<_> = TOOLS.iter().map(|tool| tool.0).collect();
        let mut catalogue = SUPPORTED_TOOLS.to_vec();
        offered.sort_unstable();
        catalogue.sort_unstable();
        assert_eq!(offered, catalogue);
        for (id, _, hint) in TOOLS {
            assert_eq!(
                hint.starts_with("recommended"),
                RECOMMENDED_TOOLS.contains(&id),
                "{id}"
            );
        }
    }

    #[test]
    fn review_names_agents_sizes_and_the_background_process() {
        let temp = tempfile::tempdir().unwrap();
        let paths = KedvioPaths::from_root(temp.path().join("kedvio"));
        let tools = ["markitdown", "codebase-memory"].map(String::from);
        let text = review(&build_plan_for_tools(&paths, None, Some("claude"), &tools).unwrap());
        assert!(
            text.contains("MarkItDown") && text.contains("~15 MB"),
            "{text}"
        );
        assert!(text.contains("background process"), "{text}");
        assert!(
            !text.contains("pip") && !text.contains("not_probed"),
            "{text}"
        );
    }
}
