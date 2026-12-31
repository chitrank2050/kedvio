//! Text from files shown in a terminal.

use std::borrow::Cow;
use std::io::IsTerminal;

/// `text` as it should go to standard output: unchanged for a program, and without control
/// sequences for a person. A file can hold ones that hide text or change the terminal.
pub(crate) fn for_stdout(text: &str) -> Cow<'_, str> {
    if std::io::stdout().is_terminal() {
        visible(text)
    } else {
        Cow::Borrowed(text)
    }
}

/// Writes control characters out as escapes. Line ends and tabs stay. Colours, which can also hide
/// text, are dropped.
fn visible(text: &str) -> Cow<'_, str> {
    let harmless = |ch: char| !ch.is_control() || matches!(ch, '\n' | '\t');
    if text.chars().all(harmless) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        let colour = colour_length(rest);
        if colour > 0 {
            rest = &rest[colour..];
            continue;
        }
        let kept = if harmless(ch) {
            ch.len_utf8()
        } else if rest.starts_with("\r\n") {
            2
        } else {
            0
        };
        if kept == 0 {
            // Valid in JSON too, which some commands print.
            out.push_str(&format!("\\u{:04x}", u32::from(ch)));
        } else {
            out.push_str(&rest[..kept]);
        }
        rest = &rest[kept.max(ch.len_utf8())..];
    }
    Cow::Owned(out)
}

/// The length of the colour sequence `text` starts with, or 0.
fn colour_length(text: &str) -> usize {
    let Some(body) = text.strip_prefix("\u{1b}[") else {
        return 0;
    };
    let end = body.trim_start_matches(|ch: char| ch.is_ascii_digit() || matches!(ch, ';' | ':'));
    if end.starts_with('m') {
        text.len() - end.len() + 1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_sequences_are_written_out_and_colours_dropped() {
        assert_eq!(
            visible("a\u{1b}]0;title\u{7}b\u{1b}[2Jc\rd\u{9b}2J"),
            "a\\u001b]0;title\\u0007b\\u001b[2Jc\\u000dd\\u009b2J"
        );
        let plain = "error\tcaf\u{e9}\r\nnext\n";
        assert_eq!(visible(plain), plain);
        assert_eq!(visible("\u{1b}[1;31ma\u{1b}[8mhidden\u{1b}[0m"), "ahidden");
    }
}
