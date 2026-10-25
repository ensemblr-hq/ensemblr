//! How well a path matches what the user typed after `@`: Concierge's
//! subsequence scorer (`concierge-daemon`'s `files/search.rs`, same owner,
//! ADR 0102), ported, with the matched characters' positions for the
//! popup to bold.

/// How well a path matches: whether the query is in its last name, then
/// how tightly. Higher is better.
pub(super) type Score = (bool, i64);

/// How well `query`, lower case, matches `path`, and the positions of the
/// characters of `path` that matched; `None` when the query's characters
/// aren't all in it in order. A match in the last name beats one across
/// the directories, and a name that starts with the query gets more.
pub(super) fn score(query: &[char], path: &str) -> Option<(Score, Vec<u32>)> {
    let name_start = path.rfind('/').map_or(0, |slash| slash + 1);
    let name = path.get(name_start..).unwrap_or_default();
    if let Some((points, mut positions)) = subsequence(query, name) {
        let directories = path.get(..name_start).unwrap_or_default();
        let skipped = u32::try_from(directories.chars().count()).unwrap_or(u32::MAX);
        for position in &mut positions {
            *position = position.saturating_add(skipped);
        }
        let prefix = if starts_with(name, query) { 50 } else { 0 };
        return Some(((true, points + prefix), positions));
    }
    subsequence(query, path).map(|(points, positions)| ((false, points), positions))
}

/// Whether `text` starts with `query`, ignoring case.
fn starts_with(text: &str, query: &[char]) -> bool {
    let mut lower = text.chars().flat_map(char::to_lowercase);
    query.iter().all(|wanted| lower.next() == Some(*wanted))
}

/// Points for finding `query`'s characters in `text` in order, taking each
/// at the first place it fits: one per character, more for one that
/// follows the last match directly or starts a word; and the positions,
/// in characters, where they were found. `None` when not all are there.
fn subsequence(query: &[char], text: &str) -> Option<(i64, Vec<u32>)> {
    let mut points = 0_i64;
    let mut positions = Vec::with_capacity(query.len());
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
            positions.push(u32::try_from(index).unwrap_or(u32::MAX));
            wanted.next();
        }
        matched_previous = matches;
        previous = Some(character);
    }
    wanted.peek().is_none().then_some((points, positions))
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

#[cfg(test)]
mod tests {
    use super::score;

    fn query(text: &str) -> Vec<char> {
        text.chars().flat_map(char::to_lowercase).collect()
    }

    #[test]
    fn a_match_in_the_name_beats_one_across_the_directories() {
        let in_name = score(&query("lib"), "src/lib.rs").unwrap();
        let across = score(&query("lib"), "lists/item/b.rs").unwrap();
        assert!(in_name.0 > across.0, "{in_name:?} {across:?}");
        assert_eq!(in_name.1, vec![4, 5, 6]);
        assert_eq!(across.1, vec![0, 1, 11]);
    }

    #[test]
    fn a_name_that_starts_with_the_query_comes_first() {
        let prefix = score(&query("ma"), "src/main.rs").unwrap();
        let inside = score(&query("ma"), "src/format.rs").unwrap();
        assert!(prefix.0 > inside.0);
    }

    #[test]
    fn characters_out_of_order_dont_match() {
        assert_eq!(score(&query("bil"), "src/lib.rs"), None);
        assert!(score(&query("SRC"), "src/lib.rs").is_some());
    }

    #[test]
    fn positions_count_characters_not_bytes() {
        let found = score(&query("ü"), "dé/ü.txt").unwrap();
        assert_eq!(found.1, vec![3]);
    }
}
