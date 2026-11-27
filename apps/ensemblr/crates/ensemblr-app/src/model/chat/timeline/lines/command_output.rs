//! A local command's printed output as the timeline shows it (phase 22):
//! bounded in lines, like a tool's input, so a long listing never takes the
//! column.

use ensemblr_ui::timeline::Printed;

/// The most lines of a command's output the timeline shows.
const OUTPUT_LINES: usize = 12;

/// `command`'s output as the timeline's printed card: headed by `/command`
/// or `fallback`, `markdown` cut after [`OUTPUT_LINES`] lines with a count
/// of those left out.
pub(super) fn printed(command: Option<&str>, markdown: &str, fallback: &str) -> Printed {
    Printed {
        label: command
            .map_or_else(|| fallback.to_owned(), |command| format!("/{command}"))
            .into(),
        markdown: bounded(markdown).into(),
    }
}

/// `markdown` whole, or its first [`OUTPUT_LINES`] lines and "… N more lines"
/// in a paragraph of its own.
fn bounded(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    if lines.len() <= OUTPUT_LINES {
        return markdown.to_owned();
    }
    let kept = lines.get(..OUTPUT_LINES).unwrap_or_default().join("\n");
    format!("{kept}\n\n… {} more lines", lines.len() - OUTPUT_LINES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_output_is_kept_whole() {
        assert_eq!(bounded("one\ntwo"), "one\ntwo");
    }

    #[test]
    fn long_output_ends_with_the_count_left_out() {
        let long = (1..=15)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join("\n");
        let shown = bounded(&long);
        assert!(shown.ends_with("\n\n… 3 more lines"));
        assert!(shown.contains("\n12\n"));
        assert!(!shown.contains("13"));
    }

    #[test]
    fn an_unnamed_command_takes_the_fallback_label() {
        assert_eq!(printed(None, "x", "Command output").label, "Command output");
        assert_eq!(printed(Some("usage"), "x", "").label, "/usage");
    }
}
