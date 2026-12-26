//! How well what the user typed matches a name, for both apps' `@` popups.

/// Points for finding `query`'s characters, lowercase, in `text` in order,
/// taking each at the first place it fits: one per character, more for one
/// that follows the last match directly or starts a word. `found` gets the
/// position of each match, in characters. `None` when not all are there.
pub fn subsequence(query: &[char], text: &str, mut found: impl FnMut(usize)) -> Option<i64> {
    let mut points = 0_i64;
    let mut wanted = query.iter().peekable();
    let mut previous: Option<char> = None;
    let mut matched_previous = false;
    for (index, character) in text.chars().enumerate() {
        let Some(&&next) = wanted.peek() else {
            break;
        };
        let matches = character.to_lowercase().eq(std::iter::once(next));
        if matches {
            points += 1;
            if matched_previous {
                points += 4;
            }
            if starts_word(previous, character) {
                points += 6;
            }
            found(index);
            wanted.next();
        }
        matched_previous = matches;
        previous = Some(character);
    }
    wanted.peek().is_none().then_some(points)
}

/// Whether `character` starts a word after `previous`: at the start, after
/// a separator, or an upper-case letter after a lower-case one.
fn starts_word(previous: Option<char>, character: char) -> bool {
    match previous {
        None => true,
        Some(previous) => {
            matches!(previous, '/' | '_' | '-' | '.' | ' ')
                || (previous.is_lowercase() && character.is_uppercase())
        }
    }
}
