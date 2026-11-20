//! Text from Claude, a tool or the daemon, made safe to print in a terminal.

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

/// Whether `character` could move the cursor, repaint the terminal or
/// change how the text around it reads: a control character other than a
/// newline or a tab, or an invisible formatting character such as a bidi
/// override, which can make a command look like something else.
fn is_hidden(character: char) -> bool {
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
    use super::visible;

    #[test]
    fn control_characters_other_than_newline_and_tab_are_written_out() {
        assert_eq!(
            visible("a\u{1b}[2Jb\r\u{9b}c\u{7f}\n\td"),
            "a\\u{1b}[2Jb\\u{d}\\u{9b}c\\u{7f}\n\td"
        );
        assert_eq!(visible("plain ✓ text"), "plain ✓ text");
    }

    #[test]
    fn a_bidi_override_and_other_invisible_formatting_are_written_out() {
        assert_eq!(visible("\u{202e}evil"), "\\u{202e}evil");
        assert_eq!(visible("a\u{200b}b"), "a\\u{200b}b");
    }
}
