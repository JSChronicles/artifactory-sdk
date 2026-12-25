//! Summaries for regional health events.

use std::collections::BTreeMap;

/// Counts one event per region name, ignoring surrounding whitespace and blank lines.
/// Results are ordered by region name.
///
/// ```
/// use foundry_rust_template::count_events;
///
/// let counts = count_events("us-east-1\nus-east-1\n");
/// assert_eq!(counts["us-east-1"], 2);
/// ```
pub fn count_events(input: &str) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for region in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        *counts.entry(region).or_default() += 1;
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_empty_records() {
        assert!(count_events(" \r\n\t\n").is_empty());
    }

    #[test]
    fn groups_trimmed_names() {
        assert_eq!(
            count_events(" west \r\neast\nwest"),
            BTreeMap::from([("east", 1), ("west", 2)])
        );
    }
}
