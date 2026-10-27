//! A message as the user typed it, for a Markdown view: both apps fence
//! the user's own text this way.

/// The fewest backticks a Markdown code fence takes.
const FENCE: usize = 3;

/// `text` as a Markdown code block, so a Markdown view shows it exactly as
/// the user typed it: line breaks, spaces and `*`, `_` or `#` stay what they
/// are, and selecting it copies the same text back. The fence is longer than
/// any run of backticks in `text`, so nothing in it closes the block.
#[must_use]
pub fn verbatim(text: &str) -> String {
    let longest = text
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(FENCE.max(longest + 1));
    format!("{fence}\n{text}\n{fence}")
}

#[cfg(test)]
mod tests {
    use super::verbatim;

    #[test]
    fn a_message_is_fenced_as_it_was_typed() {
        assert_eq!(
            verbatim("Sort *these*\n  # by date"),
            "```\nSort *these*\n  # by date\n```"
        );
    }

    #[test]
    fn the_fence_outlasts_every_run_of_backticks_in_the_message() {
        assert_eq!(
            verbatim("Run `ls`, then:\n```\nmake\n```"),
            "````\nRun `ls`, then:\n```\nmake\n```\n````"
        );
        assert_eq!(verbatim("`````"), "``````\n`````\n``````");
    }
}
