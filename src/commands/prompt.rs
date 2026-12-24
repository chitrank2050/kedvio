//! The one way Kedvio asks a yes-or-no question.

use std::io::{self, IsTerminal};

use crate::core::error::KedvioError;

/// Asks `question`, starting on `initial`. Esc and Ctrl-C mean no.
///
/// # Errors
///
/// Returns [`KedvioError`] without a terminal: silence is never an answer.
pub(crate) fn confirm(question: &str, initial: bool) -> Result<bool, KedvioError> {
    Ok(ask(question, initial)?.unwrap_or(false))
}

/// Like [`confirm`], but `None` when the person backed out instead of answering. Use it where
/// "no" still means "carry on".
///
/// # Errors
///
/// Returns [`KedvioError`] without a terminal.
pub(crate) fn ask(question: &str, initial: bool) -> Result<Option<bool>, KedvioError> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(KedvioError::Other(
            "This needs your confirmation; run it in a terminal, or add --yes".into(),
        ));
    }
    match cliclack::confirm(question)
        .initial_value(initial)
        .interact()
    {
        Ok(answer) => Ok(Some(answer)),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(error) => Err(KedvioError::Other(format!("Prompt failed: {error}"))),
    }
}
