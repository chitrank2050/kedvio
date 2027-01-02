//! Published list prices, kept in the binary so the bill check works offline.
//!
//! Sources: <https://platform.claude.com/docs/en/about-claude/pricing> and
//! <https://developers.openai.com/api/docs/pricing>. Update `CHECKED` with the table.

/// Day the table was last compared with the published prices.
pub const CHECKED: &str = "2027-01-02";

/// Prices in USD per million tokens, before any cache-save, long-prompt or fast-mode factor.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    /// Input read outside the cache.
    pub input: f64,
    /// Input read from the cache.
    pub read: f64,
    /// Everything the model wrote, its thinking included.
    pub output: f64,
    /// Whether saving to the cache costs more than reading the input once.
    pub charges_saves: bool,
}
/// Prompts larger than `over` tokens cost this much more, for the whole request.
struct Long {
    over: u64,
    input: f64,
    output: f64,
}
const HAIKU: Long = Long {
    over: 100_000,
    input: 5.0,
    output: 5.0,
};
const GPT: Long = Long {
    over: 272_000,
    input: 2.0,
    output: 1.5,
};
/// Model, input, cache read, output.
const CLAUDE: &[(&str, f64, f64, f64)] = &[
    ("claude-fable-5-2", 8.0, 0.2, 40.0),
    ("claude-mythos-5-2", 8.0, 0.2, 40.0),
    ("claude-fable-5-1", 10.0, 0.25, 50.0),
    ("claude-mythos-5-1", 10.0, 0.25, 50.0),
    ("claude-fable-5", 10.0, 1.0, 50.0),
    ("claude-mythos-5", 10.0, 1.0, 50.0),
    ("claude-opus-5-6", 4.0, 0.2, 20.0),
    ("claude-opus-5-5", 4.0, 0.2, 20.0),
    ("claude-opus-5", 5.0, 0.5, 25.0),
    ("claude-opus-4-8", 5.0, 0.5, 25.0),
    ("claude-opus-4-7", 5.0, 0.5, 25.0),
    ("claude-opus-4-6", 5.0, 0.5, 25.0),
    ("claude-opus-4-5", 5.0, 0.5, 25.0),
    ("claude-opus-4-1", 15.0, 1.5, 75.0),
    ("claude-opus-4", 15.0, 1.5, 75.0),
    ("claude-sonnet-5-6", 2.0, 0.1, 10.0),
    ("claude-sonnet-5-5", 2.0, 0.1, 10.0),
    ("claude-sonnet-5", 2.0, 0.2, 10.0),
    ("claude-sonnet-4-6", 3.0, 0.3, 15.0),
    ("claude-sonnet-4-5", 3.0, 0.3, 15.0),
    ("claude-sonnet-4", 3.0, 0.3, 15.0),
    ("claude-haiku-5-5", 0.1, 0.01, 0.5),
    ("claude-haiku-4-5", 1.0, 0.1, 5.0),
];
/// Models that charge for saving to the cache.
const GPT_SAVES: &[(&str, f64, f64, f64)] = &[
    ("gpt-6.3-astra", 8.0, 0.4, 40.0),
    ("gpt-6.2-astra", 8.0, 0.4, 40.0),
    ("gpt-6-astra", 10.0, 1.0, 50.0),
    ("gpt-6.2-sol", 2.0, 0.1, 10.0),
    ("gpt-6.1-sol", 2.0, 0.1, 10.0),
    ("gpt-6-sol", 2.0, 0.2, 10.0),
    ("gpt-6.1-terra", 1.0, 0.05, 5.0),
    ("gpt-6-luna", 0.1, 0.01, 0.5),
    ("gpt-5.6-sol", 5.0, 0.5, 30.0),
    ("gpt-5.6-terra", 2.0, 0.2, 12.0),
    ("gpt-5.6-luna", 0.2, 0.02, 1.2),
];
const GPT_LONG: &[(&str, f64, f64, f64)] =
    &[("gpt-5.5", 5.0, 0.5, 30.0), ("gpt-5.4", 2.5, 0.25, 15.0)];
const GPT_FLAT: &[(&str, f64, f64, f64)] = &[
    ("gpt-5.4-mini", 0.75, 0.075, 4.5),
    ("gpt-5.4-nano", 0.2, 0.02, 1.25),
    ("gpt-5.2", 1.75, 0.175, 14.0),
    ("gpt-5.1", 1.25, 0.125, 10.0),
];

/// The price of one request, or `None` for a model that isn't in the table.
pub fn price(model: &str, prompt: u64) -> Option<Price> {
    // A snapshot name ends in its date: `claude-haiku-4-5-20251001`.
    let name = match model.rsplit_once('-') {
        Some((name, day)) if day.len() == 8 && day.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    };
    let tables = [
        (CLAUDE, None, true),
        (GPT_SAVES, Some(GPT), true),
        (GPT_LONG, Some(GPT), false),
        (GPT_FLAT, None, false),
    ];
    let (row, long, charges_saves) = tables.into_iter().find_map(|(table, long, saves)| {
        let row = table.iter().find(|row| row.0 == name)?;
        Some((row, long, saves))
    })?;
    let long = if name == "claude-haiku-5-5" {
        Some(HAIKU)
    } else {
        long
    };
    let (input, output) = long
        .filter(|l| prompt > l.over)
        .map_or((1.0, 1.0), |l| (l.input, l.output));
    Some(Price {
        input: row.1 * input,
        read: row.2 * input,
        output: row.3 * output,
        charges_saves,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn reads_snapshot_names_and_never_guesses_a_neighbour() {
        assert!((price("claude-haiku-4-5-20251001", 0).unwrap().input - 1.0).abs() < 1e-9);
        assert!((price("claude-opus-5", 0).unwrap().input - 5.0).abs() < 1e-9);
        assert!(price("claude-opus-5-7", 0).is_none());
        assert!(price("other", 0).is_none());
    }
    #[test]
    fn long_prompts_change_price_only_above_the_limit() {
        assert!((price("claude-haiku-5-5", 100_000).unwrap().input - 0.1).abs() < 1e-9);
        assert!((price("claude-haiku-5-5", 100_001).unwrap().output - 2.5).abs() < 1e-9);
        assert!((price("claude-opus-5-6", 900_000).unwrap().input - 4.0).abs() < 1e-9);
        assert!((price("gpt-6.2-sol", 272_001).unwrap().read - 0.2).abs() < 1e-9);
    }
}
