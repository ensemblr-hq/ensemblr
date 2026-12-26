//! How well a path matches what the user typed after `@`: the subsequence
//! scorer both apps share ([`fuzzy`]), with the matched characters'
//! positions for the popup to bold.

use ensemblr_base::fuzzy;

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

/// [`fuzzy::subsequence`]'s points and the positions, in characters, where
/// `query` was found in `text`. `None` when not all of it is there.
fn subsequence(query: &[char], text: &str) -> Option<(i64, Vec<u32>)> {
    let mut positions = Vec::with_capacity(query.len());
    let points = fuzzy::subsequence(query, text, |index| {
        positions.push(u32::try_from(index).unwrap_or(u32::MAX));
    })?;
    Some((points, positions))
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
