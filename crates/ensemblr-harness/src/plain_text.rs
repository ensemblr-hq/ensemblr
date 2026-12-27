//! What is left of a program's output once its terminal escapes are taken out.

/// Removes terminal escape sequences and control characters from `text`, a
/// program's output. Returns what is left, with its newlines and tabs.
///
/// CAN and SUB cancel an unfinished sequence, as in a terminal (ECMA-48), so
/// output that cancels one isn't swallowed with it.
#[must_use]
pub fn plain_text(text: &str) -> String {
    let mut chars = text.chars();
    let mut clean = String::with_capacity(text.len());
    while let Some(character) = chars.next() {
        let control = if character == '\u{1b}' {
            chars.next()
        } else {
            Some(character)
        };
        match (character, control) {
            ('\u{1b}', Some('[')) | ('\u{9b}', _) => {
                chars
                    .by_ref()
                    .find(|ch| matches!(ch, '\u{18}' | '\u{1a}' | '\u{40}'..='\u{7e}'));
            }
            ('\u{1b}', Some(']' | 'P' | 'X' | '^' | '_'))
            | ('\u{90}' | '\u{98}' | '\u{9d}'..='\u{9f}', _) => {
                while let Some(ch) = chars.next() {
                    if matches!(ch, '\u{07}' | '\u{18}' | '\u{1a}' | '\u{9c}')
                        || (ch == '\u{1b}' && chars.as_str().starts_with('\\'))
                    {
                        if ch == '\u{1b}' {
                            chars.next();
                        }
                        break;
                    }
                }
            }
            ('\u{1b}', Some('\u{20}'..='\u{2f}')) => {
                chars
                    .by_ref()
                    .find(|ch| !('\u{20}'..='\u{2f}').contains(ch));
            }
            ('\u{1b}', _) => {}
            (ch, _) if !ch.is_control() || matches!(ch, '\n' | '\t') => clean.push(ch),
            _ => {}
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::plain_text;

    #[test]
    fn titles_colours_and_controls_are_left_out() {
        assert_eq!(
            plain_text("\u{1b}]0;title\u{7}\u{1b}[31mready\u{1b}[0m\u{1b}(B\r\n\t!\u{8}"),
            "ready\n\t!"
        );
    }

    #[test]
    fn a_cancelled_escape_sequence_keeps_the_output_after_it() {
        for cancel in ['\u{18}', '\u{1a}'] {
            assert_eq!(plain_text(&format!("a\u{1b}]0;title{cancel}done")), "adone");
            assert_eq!(plain_text(&format!("a\u{1b}[1;{cancel}done")), "adone");
        }
    }
}
