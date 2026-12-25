//! Core domain modules for kedvio.

pub mod error;
pub mod paths;
#[cfg(unix)]
pub(crate) mod process_group;
pub mod version;
