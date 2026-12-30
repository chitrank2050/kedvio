//! Licenses command: prints Kedvio's licence and those of the libraries built into it.

use std::io::{self, Read, Write};

/// Written by `scripts/release/licenses.py`. The texts travel inside the program because installed
/// versions of Kedvio refuse a release archive that holds anything but the program.
const TEXTS: &[u8] = include_bytes!("../../assets/licenses.txt.gz");

/// Prints every licence text to stdout.
///
/// # Errors
///
/// Returns an I/O error if the texts cannot be unpacked or written.
pub fn run() -> io::Result<()> {
    let mut text = Vec::new();
    flate2::read::GzDecoder::new(TEXTS).read_to_end(&mut text)?;
    match io::stdout().write_all(&text) {
        // `kedvio licenses | head` closes the pipe early.
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}
