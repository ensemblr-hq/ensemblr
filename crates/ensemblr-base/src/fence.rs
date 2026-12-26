//! Markdown's fenced code blocks, around text that may hold fences of its own.

/// The fewest backticks a fence has.
const FENCE: usize = 3;

/// Returns `text` as one code block in `lang` (`""` for none), its fence
/// longer than any run of backticks in `text`, with no newline after it.
#[must_use]
pub fn fenced(text: &str, lang: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(FENCE.max(longest + 1));
    format!("{fence}{lang}\n{text}\n{fence}")
}

#[cfg(test)]
mod tests {
    use super::fenced;

    #[test]
    fn a_fence_names_its_language_when_it_has_one() {
        assert_eq!(fenced("{}", "json"), "```json\n{}\n```");
        assert_eq!(fenced("plain", ""), "```\nplain\n```");
    }

    #[test]
    fn a_fence_stays_longer_than_the_backticks_inside() {
        assert_eq!(fenced("a ```` b", "bash"), "`````bash\na ```` b\n`````");
    }
}
