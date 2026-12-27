//! Where a link written inside a sentence ends.

/// Returns `link` without the sentence's punctuation after it, or a closing
/// `)`, `]` or `}` that nothing inside it opens.
///
/// Brackets are counted once and kept as characters drop: recounting at each
/// one would make a long run of closing brackets quadratic.
#[must_use]
pub fn trim_link(link: &str) -> &str {
    let count = |c: char| link.matches(c).count();
    let mut parens = (count('('), count(')'));
    let mut brackets = (count('['), count(']'));
    let mut braces = (count('{'), count('}'));
    let mut end = link.len();
    for last in link.chars().rev() {
        let drops = match last {
            ')' => parens.1 > parens.0,
            ']' => brackets.1 > brackets.0,
            '}' => braces.1 > braces.0,
            _ => ".,;:!?'".contains(last),
        };
        if !drops {
            break;
        }
        match last {
            ')' => parens.1 -= 1,
            ']' => brackets.1 -= 1,
            '}' => braces.1 -= 1,
            _ => {}
        }
        end -= last.len_utf8();
    }
    link.get(..end).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::trim_link;

    #[test]
    fn only_the_sentences_marks_and_unopened_brackets_drop() {
        for (written, link) in [
            ("https://a.example/x.", "https://a.example/x"),
            ("https://a.example/x?!'", "https://a.example/x"),
            ("https://a.example/a_(b)).", "https://a.example/a_(b)"),
            ("https://a.example/{id}}]", "https://a.example/{id}"),
            ("", ""),
        ] {
            assert_eq!(trim_link(written), link, "{written:?}");
        }
    }
}
