//! The one way Kedvio asks a yes-or-no question.

use std::io::{self, IsTerminal};

use crate::core::error::KedvioError;

/// Asks `question`, starting on `initial`. Esc and Ctrl-C mean no.
///
/// # Errors
///
/// Returns [`KedvioError`] without a terminal: silence is never an answer.
pub(crate) fn confirm(question: &str, initial: bool) -> Result<bool, KedvioError> {
    if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
        return Err(KedvioError::Other(
            "This needs your confirmation; run it in a terminal, or add --yes".into(),
        ));
    }
    match cliclack::confirm(question)
        .initial_value(initial)
        .interact()
    {
        Ok(answer) => Ok(answer),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(false),
        Err(error) => Err(KedvioError::Other(format!("Prompt failed: {error}"))),
    }
}
