//! Text from Claude, a tool or the daemon, made safe to print in a terminal,
//! and an error with its causes written as one line.

use std::borrow::Cow;
use std::error::Error;

/// `text` with every control character but newline and tab written out as
/// an escape such as `\u{1b}`, so text from Claude or a tool can't move
/// the cursor or repaint the terminal. Character by character, so a
/// sequence split across two pieces of streamed text is caught too.
#[must_use]
pub fn visible(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for character in text.chars() {
        if is_hidden(character) {
            shown.extend(character.escape_unicode());
        } else {
            shown.push(character);
        }
    }
    shown
}

/// Text an agent or a repository wrote, as stdout gets it: on a terminal
/// [`visible`], so it can't repaint the screen; piped, untouched, so a patch
/// or a plan round-trips. `terminal` says which. Returns the text to print.
#[must_use]
pub fn for_stdout(text: &str, terminal: bool) -> Cow<'_, str> {
    if terminal {
        Cow::Owned(visible(text))
    } else {
        Cow::Borrowed(text)
    }
}

/// `error` and every cause under it, joined with ": ". Returns the line.
#[must_use]
pub fn describe(error: &dyn Error) -> String {
    std::iter::successors(Some(error), |&error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

/// `error` and its sources for a terminal: joined with ": " and made
/// [`visible`]. A cause the text already ends with is left out, since
/// thiserror's `transparent` repeats the inner message. Returns the line.
#[must_use]
pub fn error_chain(error: &dyn Error) -> String {
    let causes = std::iter::successors(error.source(), |&cause| cause.source());
    let text = causes.fold(error.to_string(), |mut text, cause| {
        let cause = cause.to_string();
        if !text.ends_with(&cause) {
            text.push_str(": ");
            text.push_str(&cause);
        }
        text
    });
    visible(&text)
}

/// Whether `character` could move the cursor, repaint the terminal or
/// change how the text around it reads: a control character other than a
/// newline or a tab, or an invisible formatting character such as a bidi
/// override, which can make a command look like something else.
#[must_use]
pub fn is_hidden(character: char) -> bool {
    (character.is_control() && character != '\n' && character != '\t')
        || matches!(
            character,
            '\u{00AD}'
                | '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{2069}'
                | '\u{FEFF}'
        )
}

#[cfg(test)]
mod tests {
    use super::{for_stdout, visible};

    #[test]
    fn control_characters_other_than_newline_and_tab_are_written_out() {
        assert_eq!(
            visible("a\u{1b}[2Jb\r\u{9b}c\u{7f}\n\td"),
            "a\\u{1b}[2Jb\\u{d}\\u{9b}c\\u{7f}\n\td"
        );
        assert_eq!(visible("plain ✓ text"), "plain ✓ text");
    }

    #[test]
    fn text_on_a_terminal_cannot_repaint_it_but_piped_it_is_untouched() {
        let patch = "+evil\u{1b}[2J\r\n";

        assert_eq!(for_stdout(patch, true), "+evil\\u{1b}[2J\\u{d}\n");
        assert_eq!(for_stdout(patch, false), patch);

        let notes = "# Notes\n\t\u{1b}[2J\u{7}done\n";

        assert!(!for_stdout(notes, true).contains('\u{1b}'));
        assert!(for_stdout(notes, true).starts_with("# Notes\n\t"));
        assert_eq!(for_stdout(notes, false), notes);
    }

    #[test]
    fn a_bidi_override_and_other_invisible_formatting_are_written_out() {
        assert_eq!(visible("\u{202e}evil"), "\\u{202e}evil");
        assert_eq!(visible("a\u{200b}b"), "a\\u{200b}b");
    }
}
