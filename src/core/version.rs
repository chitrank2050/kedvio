//! Human-readable version labels for reports.

/// Formats a probed version for display.
///
/// Numeric versions get a single `v` prefix, whether or not the probe already
/// included one. Placeholders for versions that were not read become words, and
/// anything else (such as `Python 3.12.14`) is shown as reported.
#[must_use]
pub fn label(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed {
        "" | "unknown" => "version unknown".to_string(),
        "not_probed" => "version not checked".to_string(),
        _ => {
            let bare = trimmed
                .strip_prefix('v')
                .or_else(|| trimmed.strip_prefix('V'))
                .unwrap_or(trimmed);
            if bare.starts_with(|c: char| c.is_ascii_digit()) {
                format!("v{bare}")
            } else {
                trimmed.to_string()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::label;

    #[test]
    fn labels_are_readable() {
        assert_eq!(label("2.1.325"), "v2.1.325");
        assert_eq!(label("v22.23.2"), "v22.23.2");
        assert_eq!(label("V1.0"), "v1.0");
        assert_eq!(label("Python 3.12.14"), "Python 3.12.14");
        assert_eq!(label("not_probed"), "version not checked");
        assert_eq!(label("unknown"), "version unknown");
        assert_eq!(label(" "), "version unknown");
        assert_eq!(label("0.171.0-alpha.13.2"), "v0.171.0-alpha.13.2");
    }
}
