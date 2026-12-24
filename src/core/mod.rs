//! Core domain modules for kedvio.

pub(crate) mod bounded_output;
pub mod diagnostics;
pub mod error;
pub mod paths;
#[cfg(unix)]
pub(crate) mod process_group;
pub mod transaction;
pub mod version;
