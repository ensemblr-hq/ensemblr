//! The file an Automation's prompt goes into when the user opens it in
//! their own editor (ADR 0062): what it is called and what it holds. Plain
//! data; `state::automation` writes the file and watches it.

/// The file's name for the Automation with `slug`, or for one that isn't
/// saved yet. The `.md` makes the editor highlight it as Markdown.
pub(crate) fn file_name(slug: Option<&str>) -> String {
    format!("{}.md", slug.unwrap_or("new-automation"))
}

/// What the file holds for `prompt`: the prompt and a line break after it,
/// as a text file ends, so an editor that adds one changes nothing.
pub(crate) fn file_text(prompt: &str) -> String {
    format!("{prompt}\n")
}

/// The prompt a file holding `text` gives: the text without the one line
/// break [`file_text`] put after the prompt.
pub(crate) fn prompt_of(text: &str) -> String {
    let text = text.strip_suffix('\n').unwrap_or(text);
    text.strip_suffix('\r').unwrap_or(text).to_owned()
}

#[cfg(test)]
mod tests {
    use super::{file_name, file_text, prompt_of};

    #[test]
    fn a_prompt_comes_back_from_its_file_as_it_went() {
        for prompt in ["", "Sort them", "# Step 1\n\nRead\n", "Two\n\n"] {
            assert_eq!(prompt_of(&file_text(prompt)), prompt);
        }
    }

    #[test]
    fn a_file_saved_without_its_last_line_break_is_the_whole_prompt() {
        assert_eq!(prompt_of("Sort them"), "Sort them");
        assert_eq!(prompt_of("Sort them\r\n"), "Sort them");
    }

    #[test]
    fn the_file_is_named_for_the_automation() {
        assert_eq!(file_name(Some("aa-triage")), "aa-triage.md");
        assert_eq!(file_name(None), "new-automation.md");
    }
}
