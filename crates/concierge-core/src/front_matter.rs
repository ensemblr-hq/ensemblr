//! The front matter at the top of a Markdown file: a `---` line, `key:
//! value` lines, then `---`. Memory files and Skills carry one, and every
//! Harness reads it the same way.

/// The trimmed, unquoted value of `key:` in `text`'s front matter, if it
/// has a non-empty one. A value written as a block (`>`, `|-` and the
/// like) has no text on its own line, so it has none. A byte order mark
/// before the front matter is skipped, and a front matter never closed
/// still counts for the keys it reached.
#[must_use]
pub fn front_matter_value(text: &str, key: &str) -> Option<String> {
    let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    for line in lines {
        if line.trim_end() == "---" {
            return None;
        }
        let Some(value) = line
            .strip_prefix(key)
            .and_then(|rest| rest.strip_prefix(':'))
        else {
            continue;
        };
        let value = unquoted(value.trim());
        return (!value.is_empty() && !is_block_marker(value)).then(|| value.to_owned());
    }
    None
}

/// `value` without the quotes around it. A quote with no partner at the
/// other end is dropped alone.
fn unquoted(value: &str) -> &str {
    let quotes = ['"', '\''];
    quotes
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .or_else(|| value.strip_prefix(quotes))
        .or_else(|| value.strip_suffix(quotes))
        .unwrap_or(value)
        .trim()
}

/// Whether `value` is a YAML block scalar header: `>` or `|`, then an
/// optional chomping sign and indentation digit.
fn is_block_marker(value: &str) -> bool {
    value
        .strip_prefix(['>', '|'])
        .is_some_and(|rest| rest.chars().all(|c| matches!(c, '+' | '-' | '0'..='9')))
}

#[cfg(test)]
mod tests {
    use super::front_matter_value;

    fn description(text: &str) -> Option<String> {
        front_matter_value(text, "description")
    }

    #[test]
    fn a_value_is_read_from_the_front_matter() {
        let text = "---\nname: tone\ndescription: \"Keep replies short\"\n---\nBody\n";
        assert_eq!(description(text).as_deref(), Some("Keep replies short"));
        assert_eq!(front_matter_value(text, "name").as_deref(), Some("tone"));
        let single = "---\ndescription:   'Use metric'  \n---\n";
        assert_eq!(description(single).as_deref(), Some("Use metric"));
    }

    #[test]
    fn a_key_is_matched_whole() {
        let text = "---\nnames: wrong\nname: right\n---\n";
        assert_eq!(front_matter_value(text, "name").as_deref(), Some("right"));
    }

    #[test]
    fn a_byte_order_mark_before_the_front_matter_is_skipped() {
        let text = "\u{feff}---\ndescription: Keep replies short\n---\n";
        assert_eq!(description(text).as_deref(), Some("Keep replies short"));
    }

    #[test]
    fn a_quote_with_no_partner_is_dropped() {
        let opening = "---\ndescription: \"Keep replies short\n---\n";
        assert_eq!(description(opening).as_deref(), Some("Keep replies short"));
        let closing = "---\ndescription: Use metric'\n---\n";
        assert_eq!(description(closing).as_deref(), Some("Use metric"));
    }

    #[test]
    fn a_file_without_the_key_in_its_front_matter_has_no_value() {
        for text in [
            "",
            "# Notes\ndescription: not front matter\n",
            "---\nname: tone\n---\ndescription: after it\n",
            "---\ndescription:   \n---\n",
            "---\ndescription: \"\"\n---\n",
            "---\ndescription: >\n  folded text\n---\n",
            "---\ndescription: |-\n  literal text\n---\n",
            "---\ndescription: >2+\n  text\n---\n",
            "---\ndescription: \"\n---\n",
        ] {
            assert_eq!(description(text), None, "{text:?}");
        }
    }

    #[test]
    fn an_unclosed_front_matter_counts_for_what_it_reached() {
        assert_eq!(
            description("---\ndescription: never closed").as_deref(),
            Some("never closed")
        );
    }
}
