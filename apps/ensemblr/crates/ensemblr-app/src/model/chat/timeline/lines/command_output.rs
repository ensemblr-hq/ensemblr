//! A local command's printed output as the timeline shows it (phase 22):
//! bounded in lines, like a tool's input, so a long listing never takes the
//! column. The entry keeps the whole bounded output: the preview shows its
//! first lines and a disclosure under it adds the rest.

use ensemblr_ui::timeline::Printed;

/// The most lines of a command's output the preview shows.
const OUTPUT_LINES: usize = 8;

/// `command`'s output as the timeline's printed card: headed by `/command`
/// or `fallback`, `markdown` cut after [`OUTPUT_LINES`] lines unless
/// `open`, when it shows whole. `sent` is the prompt the user sent: when the prompt is that command, the user's bubble already
/// shows it and the card carries no header.
pub(super) fn printed(
    (command, sent): (Option<&str>, Option<&str>),
    markdown: &str,
    fallback: &str,
    open: bool,
) -> Printed {
    let repeats = command.is_some_and(|command| {
        sent.is_some_and(|sent| sent.trim().strip_prefix('/') == Some(command))
    });
    Printed {
        label: if repeats {
            String::new()
        } else {
            command.map_or_else(|| fallback.to_owned(), |command| format!("/{command}"))
        }
        .into(),
        markdown: preview(markdown, open).into(),
    }
}

/// How many lines of `markdown` the preview leaves out: none for a short
/// output.
pub(crate) fn hidden_lines(markdown: &str) -> usize {
    markdown.lines().count().saturating_sub(OUTPUT_LINES)
}

/// `markdown` whole when it fits or when `open`, else its first
/// [`OUTPUT_LINES`] lines.
fn preview(markdown: &str, open: bool) -> String {
    if open || hidden_lines(markdown) == 0 {
        return markdown.to_owned();
    }
    markdown
        .lines()
        .take(OUTPUT_LINES)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(count: usize) -> String {
        (1..=count)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn short_output_is_kept_whole() {
        assert_eq!(preview("one\ntwo", false), "one\ntwo");
        assert_eq!(hidden_lines("one\ntwo"), 0);
    }

    #[test]
    fn long_output_previews_its_first_lines_and_counts_the_rest() {
        let long = lines(15);
        let shown = preview(&long, false);
        assert!(shown.ends_with("\n8"));
        assert!(!shown.contains('9'));
        assert_eq!(hidden_lines(&long), 7);
    }

    #[test]
    fn an_opened_output_keeps_every_line_it_was_given() {
        let long = lines(40);
        assert_eq!(preview(&long, true), long);
        assert_eq!(hidden_lines(&long), 32);
    }

    #[test]
    fn an_unnamed_command_takes_the_fallback_label() {
        assert_eq!(
            printed((None, None), "x", "Command output", false).label,
            "Command output"
        );
        assert_eq!(
            printed((Some("usage"), None), "x", "", false).label,
            "/usage"
        );
    }

    #[test]
    fn a_header_that_repeats_the_prompt_is_left_out() {
        assert_eq!(
            printed((Some("usage"), Some("/usage")), "x", "", false).label,
            ""
        );
        assert_eq!(
            printed((Some("usage"), Some("/changes")), "x", "", false).label,
            "/usage"
        );
    }
}
