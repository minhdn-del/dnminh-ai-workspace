//! Anthropic API list prices, used to show what local Claude Code usage would
//! have cost through the API. Unknown models get no price instead of a guess.

/// USD per million tokens. Cache writes are derived from the input price.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClaudeRate {
    pub input: f64,
    pub output: f64,
    pub cache_read: f64,
}

/// (family and version, input, output, cache read)
const RATES: &[(&str, f64, f64, f64)] = &[
    ("fable-5-2", 8.0, 40.0, 0.20),
    ("mythos-5-2", 8.0, 40.0, 0.20),
    ("fable-5-1", 10.0, 50.0, 0.25),
    ("mythos-5-1", 10.0, 50.0, 0.25),
    ("fable-5", 10.0, 50.0, 1.0),
    ("mythos-5", 10.0, 50.0, 1.0),
    ("opus-5-6", 4.0, 20.0, 0.20),
    ("opus-5-5", 4.0, 20.0, 0.20),
    ("opus-5", 5.0, 25.0, 0.50),
    ("opus-4-8", 5.0, 25.0, 0.50),
    ("opus-4-7", 5.0, 25.0, 0.50),
    ("opus-4-6", 5.0, 25.0, 0.50),
    ("sonnet-5-6", 2.0, 10.0, 0.10),
    ("sonnet-5-5", 2.0, 10.0, 0.10),
    ("sonnet-5", 2.0, 10.0, 0.20),
    ("sonnet-4-6", 3.0, 15.0, 0.30),
    ("haiku-4-5", 1.0, 5.0, 0.10),
];

const LONG_PROMPT: u64 = 100_000;

/// Whether what follows the version is only a snapshot date or a context marker,
/// so that a newer version is never priced as an older one.
fn same_version(rest: &str) -> bool {
    rest.is_empty()
        || rest.starts_with('[')
        || rest.starts_with('@')
        || rest.strip_prefix('-').is_some_and(|date| {
            let digits = date.split('[').next().unwrap_or_default();
            digits.len() == 8 && digits.bytes().all(|c| c.is_ascii_digit())
        })
}

/// The rate for one request. `prompt_tokens` includes cached input.
pub fn claude_rate(model: &str, prompt_tokens: u64) -> Option<ClaudeRate> {
    let lower = model.trim().to_ascii_lowercase();
    let name = &lower[lower.find("claude-")? + "claude-".len()..];
    if name.strip_prefix("haiku-5-5").is_some_and(same_version) {
        return Some(if prompt_tokens > LONG_PROMPT {
            ClaudeRate { input: 0.50, output: 2.50, cache_read: 0.05 }
        } else {
            ClaudeRate { input: 0.10, output: 0.50, cache_read: 0.01 }
        });
    }
    RATES
        .iter()
        .find(|(version, ..)| name.strip_prefix(*version).is_some_and(same_version))
        .map(|&(_, input, output, cache_read)| ClaudeRate { input, output, cache_read })
}

/// Token counts of one request, each counted once.
#[derive(Clone, Copy, Debug, Default)]
pub struct ClaudeTokens {
    pub fresh_input: u64,
    pub output: u64,
    pub cache_read: u64,
    /// Written for five minutes.
    pub cache_write: u64,
    /// Written for one hour.
    pub cache_write_long: u64,
}

/// `(cost, what the cache saved)` in USD.
pub fn claude_cost(model: &str, tokens: ClaudeTokens) -> Option<(f64, f64)> {
    let written = tokens.cache_write.saturating_add(tokens.cache_write_long);
    let prompt = tokens.fresh_input.saturating_add(tokens.cache_read).saturating_add(written);
    let rate = claude_rate(model, prompt)?;
    let usd = |count: u64, price: f64| count as f64 * price / 1_000_000.0;
    let cost = usd(tokens.fresh_input, rate.input)
        + usd(tokens.output, rate.output)
        + usd(tokens.cache_read, rate.cache_read)
        + usd(tokens.cache_write, rate.input * 1.25)
        + usd(tokens.cache_write_long, rate.input * 2.0);
    let without_cache = usd(prompt, rate.input) + usd(tokens.output, rate.output);
    Some((cost, without_cache - cost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_matched_whole() {
        assert_eq!(claude_rate("claude-opus-5-6", 0).unwrap().input, 4.0);
        assert_eq!(claude_rate("claude-opus-5", 0).unwrap().input, 5.0);
        assert_eq!(claude_rate("claude-haiku-4-5-20251001", 0).unwrap().output, 5.0);
        assert_eq!(claude_rate("us.anthropic.claude-fable-5-2[1m]", 0).unwrap().output, 40.0);
        assert_eq!(claude_rate("claude-opus-5-9", 0), None);
        assert_eq!(claude_rate("<synthetic>", 0), None);
    }

    #[test]
    fn long_haiku_prompts_cost_more() {
        assert_eq!(claude_rate("claude-haiku-5-5", 100_000).unwrap().input, 0.10);
        assert_eq!(claude_rate("claude-haiku-5-5", 100_001).unwrap().input, 0.50);
    }

    #[test]
    fn cost_counts_each_kind_of_token_once() {
        let tokens = ClaudeTokens {
            fresh_input: 1_000_000, output: 1_000_000, cache_read: 1_000_000,
            cache_write: 1_000_000, cache_write_long: 1_000_000,
        };
        let (cost, saved) = claude_cost("claude-opus-5-6", tokens).unwrap();
        assert!((cost - (4.0 + 20.0 + 0.2 + 5.0 + 8.0)).abs() < 1e-9);
        assert!((saved - (36.0 - cost)).abs() < 1e-9);
    }
}
