//! What both apps read in the label of a Question's option.

/// The suffix an agent adds to the label of the option it recommends.
pub const RECOMMENDED: &str = "(Recommended)";

/// `label` without a trailing [`RECOMMENDED`] and the space before it.
#[must_use]
pub fn plain_label(label: &str) -> &str {
    label.strip_suffix(RECOMMENDED).map_or(label, str::trim_end)
}

#[cfg(test)]
mod tests {
    use super::plain_label;

    #[test]
    fn the_recommended_suffix_comes_off_the_label_shown() {
        assert_eq!(plain_label("Summary (Recommended)"), "Summary");
        assert_eq!(plain_label("Tabs(Recommended)"), "Tabs");
        assert_eq!(plain_label("Summary"), "Summary");
    }
}
