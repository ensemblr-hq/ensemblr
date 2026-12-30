//! Merging two versions of the index of a Memory, `MEMORY.md`, without a
//! conflict (ADR 0320).
//!
//! Tasks on two Machines that each save a memory add a line at the same
//! place, which a merge by position can't take. What a line of the index is
//! about is the Memory file it links to, so the lines are matched by that
//! file instead. This is pure: it reads nothing and writes nothing.

use std::collections::{HashMap, HashSet};
use std::iter::repeat_n;
use std::mem;
use std::path::{Component, Path};

/// What tells a line of an index from the others of its version, and finds
/// it in another version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Key<'a> {
    /// The Memory file the line links to, which no other line does.
    Memory(&'a str),
    /// The text of any other line, and how many lines had it so far.
    Text(&'a str, usize),
}

impl Key<'_> {
    /// Whether this is the line of a Memory file.
    fn is_memory(self) -> bool {
        matches!(self, Self::Memory(_))
    }
}

/// A line of an index that isn't blank.
#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    key: Key<'a>,
    text: &'a str,
    /// How many blank lines come before it.
    blanks: usize,
    /// Whether the line before it, blank ones aside, is a Memory file's.
    after_memory: bool,
}

/// Merges two versions of an index.
///
/// Edits to different places merge as they do in any other file. When they
/// don't, or when that would say something else of a memory than matching
/// the lines by the file they link to does, the matched lines are the merge:
/// each side's additions and removals are kept, and of two changes to one
/// file's line, the newer version's.
///
/// `base` is the version both were made from, empty when there is none,
/// `older` and `newer` the two. Returns the merged index.
pub(super) fn merge(base: &str, older: &str, newer: &str) -> String {
    let by_memory = merge_by_memory(base, older, newer);
    diffy::merge(base, older, newer)
        .ok()
        .filter(|by_place| memory_lines(by_place) == memory_lines(&by_memory))
        .unwrap_or(by_memory)
}

/// The lines of `index` that link to a Memory file, sorted.
fn memory_lines(index: &str) -> Vec<&str> {
    let mut lines: Vec<&str> = index
        .lines()
        .filter(|line| linked_file(line).is_some())
        .collect();
    lines.sort_unstable();
    lines
}

/// The Memory file `line` links to first, as `[Title](file.md)`,
/// `[Title](./file.md)` or `[Title](<file.md>)`, or `None` when it links to
/// none.
fn linked_file(line: &str) -> Option<&str> {
    line.get(line.find('[')?..)?
        .split("](")
        .skip(1)
        .filter_map(destination)
        .map(|target| target.trim_start_matches("./"))
        .find(|target| is_memory_file(target))
}

/// What a link points to, where `rest` is what follows its opening bracket:
/// everything up to the bracket that closes it, or `None` when none does. A
/// file's name may hold brackets of its own, in pairs, and may be put between
/// `<` and `>`.
fn destination(rest: &str) -> Option<&str> {
    if let Some(inner) = rest.strip_prefix('<') {
        return inner.split_once('>').map(|(target, _)| target);
    }
    let mut open = 0_usize;
    let end = rest.find(|character| match character {
        '(' => {
            open += 1;
            false
        }
        ')' if open > 0 => {
            open -= 1;
            false
        }
        other => other == ')',
    })?;
    rest.get(..end)
}

/// Whether `target`, where a link points, is a Markdown file in the Memory:
/// not a page on the web, and not a path that leaves the Memory.
fn is_memory_file(target: &str) -> bool {
    let path = Path::new(target);
    !target.contains("://")
        && path
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("md"))
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

/// The Memory files that more than one line of `index` links to.
fn listed_twice(index: &str) -> HashSet<&str> {
    let mut seen = HashSet::new();
    index
        .lines()
        .filter_map(linked_file)
        .filter(|file| !seen.insert(*file))
        .collect()
}

/// Merges `older` and `newer`, made from `base`, line by line, each line
/// matched by its [`Key`]. The lines of a file that `older` or `newer` lists
/// more than once are matched by their text, so that none is taken for
/// another. Returns the merged index.
///
/// The lines come in the older version's order, with the newer one's own
/// lines where it has them. When the newer version moved lines, as a user
/// does who groups them under headings, its order is the one kept.
fn merge_by_memory(base: &str, older: &str, newer: &str) -> String {
    let repeated: HashSet<&str> = [older, newer].into_iter().flat_map(listed_twice).collect();
    let [base, older, newer] = [base, older, newer].map(|index| lines(index, &repeated));
    let arranged = if moved_lines(&base, &newer) {
        interleave(&newer, &older)
    } else {
        interleave(&older, &newer)
    };
    let [base, older, newer] = [&base, &older, &newer].map(|lines| {
        lines
            .iter()
            .map(|line| (line.key, *line))
            .collect::<HashMap<_, _>>()
    });
    written(arranged.iter().filter_map(|key| {
        kept(
            base.get(key).copied(),
            older.get(key).copied(),
            newer.get(key).copied(),
        )
    }))
}

/// The lines of `index` that aren't blank, in order. The lines of the files
/// in `repeated` are told apart by their text.
fn lines<'a>(index: &'a str, repeated: &HashSet<&str>) -> Vec<Line<'a>> {
    let mut found = Vec::new();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut blanks = 0;
    let mut after_memory = false;
    for text in index.lines() {
        if text.trim().is_empty() {
            blanks += 1;
            continue;
        }
        let key = if let Some(file) = linked_file(text).filter(|file| !repeated.contains(file)) {
            Key::Memory(file)
        } else {
            let count = counts.entry(text).or_default();
            *count += 1;
            Key::Text(text, *count)
        };
        found.push(Line {
            key,
            text,
            blanks: mem::take(&mut blanks),
            after_memory,
        });
        after_memory = key.is_memory();
    }
    found
}

/// The keys of `lines`.
fn keys<'a>(lines: &[Line<'a>]) -> HashSet<Key<'a>> {
    lines.iter().map(|line| line.key).collect()
}

/// Whether the lines `version` still has of `base` are in another order.
fn moved_lines(base: &[Line<'_>], version: &[Line<'_>]) -> bool {
    let (in_base, in_version) = (keys(base), keys(version));
    let before = base.iter().filter(|line| in_version.contains(&line.key));
    let after = version.iter().filter(|line| in_base.contains(&line.key));
    !before.map(|line| line.key).eq(after.map(|line| line.key))
}

/// The keys of both versions, each once, in the order of `first`. A line
/// only `second` has goes before the next line there that both have, or to
/// the end when there is none.
fn interleave<'a>(first: &[Line<'a>], second: &[Line<'a>]) -> Vec<Key<'a>> {
    let in_first = keys(first);
    let mut before: HashMap<Key<'a>, Vec<Key<'a>>> = HashMap::new();
    let mut run = Vec::new();
    for line in second {
        if in_first.contains(&line.key) {
            before.insert(line.key, mem::take(&mut run));
        } else {
            run.push(line.key);
        }
    }
    first
        .iter()
        .flat_map(|line| {
            let added = before.remove(&line.key).unwrap_or_default();
            added.into_iter().chain([line.key])
        })
        .chain(run)
        .collect()
}

/// What is left of one line that is `base`, `older` and `newer` in the three
/// versions, `None` where a version doesn't have it: the side that changed
/// it wins, the newer when both did, and a change wins over a removal. It is
/// set apart from the line before it as in the version with more blank lines
/// there, so a heading one side put above it keeps its space.
fn kept<'a>(
    base: Option<Line<'a>>,
    older: Option<Line<'a>>,
    newer: Option<Line<'a>>,
) -> Option<Line<'a>> {
    let text = |line: Option<Line<'a>>| line.map(|line| line.text);
    let text = if text(older) == text(base) {
        text(newer)
    } else if text(newer) == text(base) {
        text(older)
    } else {
        text(newer.or(older))
    }?;
    let spaced = older
        .into_iter()
        .chain(newer)
        .max_by_key(|line| line.blanks)?;
    Some(Line { text, ..spaced })
}

/// The index that holds `lines`, each after the blank lines it had before
/// it. Blank lines that set a list off from its heading go when the line now
/// follows another Memory file's.
fn written<'a>(lines: impl Iterator<Item = Line<'a>>) -> String {
    let mut index = String::new();
    let mut after_memory = false;
    for line in lines {
        let is_memory = line.key.is_memory();
        if !(is_memory && after_memory && !line.after_memory) {
            index.extend(repeat_n('\n', line.blanks));
        }
        index.push_str(line.text);
        index.push('\n');
        after_memory = is_memory;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::merge;

    const TONE: &str = "- [Tone](tone.md) — brief\n";
    const UNITS: &str = "- [Units](units.md) — metric\n";
    const DATES: &str = "- [Dates](dates.md) — ISO\n";

    #[test]
    fn a_line_added_on_each_side_is_in_the_merged_index() {
        assert_eq!(
            merge(TONE, &format!("{TONE}{UNITS}"), &format!("{TONE}{DATES}")),
            format!("{TONE}{UNITS}{DATES}")
        );
    }

    #[test]
    fn two_first_versions_are_merged_into_one_list() {
        assert_eq!(merge("", UNITS, DATES), format!("{UNITS}{DATES}"));
        assert_eq!(
            merge(
                "",
                &format!("# Memory\n\n{UNITS}"),
                &format!("# Memory\n\n{DATES}")
            ),
            format!("# Memory\n\n{UNITS}{DATES}")
        );
    }

    #[test]
    fn a_line_removed_on_one_side_stays_removed_beside_one_added_on_the_other() {
        let base = format!("{TONE}{UNITS}");
        let added = format!("{TONE}{UNITS}{DATES}");

        assert_eq!(merge(&base, TONE, &added), format!("{TONE}{DATES}"));
        assert_eq!(merge(&base, &added, TONE), format!("{TONE}{DATES}"));
    }

    #[test]
    fn a_memorys_line_changed_on_both_sides_is_the_newer_versions() {
        assert_eq!(
            merge(
                TONE,
                "- [Tone](tone.md) — older\n",
                "- [Voice](./tone.md) — newer\n"
            ),
            "- [Voice](./tone.md) — newer\n"
        );
    }

    #[test]
    fn a_memorys_line_changed_on_one_side_and_removed_on_the_other_is_kept() {
        let changed = "- [Tone](tone.md) — changed\n";

        assert_eq!(merge(TONE, changed, ""), changed);
        assert_eq!(merge(TONE, "", changed), changed);
    }

    #[test]
    fn a_memory_listed_at_different_places_is_listed_once() {
        let base = format!("# Memory\n{TONE}{UNITS}");

        assert_eq!(
            merge(
                &base,
                &format!("# Memory\n- [Dates](dates.md) — older\n{TONE}{UNITS}"),
                &format!("# Memory\n{TONE}{UNITS}{DATES}")
            ),
            format!("# Memory\n{DATES}{TONE}{UNITS}")
        );
    }

    #[test]
    fn lines_that_link_to_no_memory_file_are_kept() {
        assert_eq!(
            merge(
                "Ask first.\n",
                "Ask Ada first.\nSee [the guide](https://example.com/guide.md).\n",
                "Ask Bo first.\n"
            ),
            "Ask Ada first.\nSee [the guide](https://example.com/guide.md).\nAsk Bo first.\n"
        );
    }

    #[test]
    fn a_line_added_beside_a_memorys_own_line_isnt_taken_for_it() {
        let note = "Read [this](tone.md) before you write.\n";
        let changed = "- [Tone](tone.md) — changed\n";

        assert_eq!(
            merge(TONE, &format!("{note}{TONE}"), changed),
            format!("{note}{changed}")
        );
    }

    #[test]
    fn a_memory_both_sides_listed_twice_before_is_listed_once_when_each_cleaned_it_up() {
        let (first, second) = ("- [Tone](tone.md) — a\n", "- [Tone](tone.md) — b\n");
        let base = format!("{first}{second}");

        assert_eq!(merge(&base, first, second), first);
        assert_eq!(
            merge(
                &base,
                "- [Tone](tone.md) — older\n",
                "- [Tone](tone.md) — newer\n"
            ),
            "- [Tone](tone.md) — newer\n"
        );
    }

    #[test]
    fn a_line_moved_on_one_side_and_removed_on_the_other_stays_removed() {
        let names = "- [Names](names.md)\n";
        let base = format!("{TONE}{UNITS}{DATES}{names}");
        let moved = format!("{UNITS}{DATES}{names}{TONE}");
        let removed = format!("{UNITS}{DATES}{names}");

        assert_eq!(merge(&base, &moved, &removed), removed);
        assert_eq!(merge(&base, &removed, &moved), removed);
    }

    #[test]
    fn a_file_name_with_brackets_or_spaces_is_read_whole() {
        for target in ["tone(v2).md", "<my tone.md>"] {
            let line = |hook: &str| format!("- [Tone]({target}) — {hook}\n");

            assert_eq!(merge("", &line("older"), &line("newer")), line("newer"));
        }
    }

    #[test]
    fn a_link_that_leaves_the_memory_and_text_that_is_no_link_arent_a_memorys() {
        for (older, newer) in [
            ("Read [A](../guide.md).\n", "Ask [B](../guide.md).\n"),
            ("Read ](tone.md) twice.\n", "Ask ](tone.md) first.\n"),
        ] {
            assert_eq!(merge("", older, newer), format!("{older}{newer}"));
        }
    }

    #[test]
    fn lines_moved_under_headings_stay_there_whichever_version_is_newer() {
        let base = format!("{TONE}{UNITS}");
        let grouped = format!("## Facts\n\n{UNITS}\n## Style\n\n{TONE}");
        let added = format!("{TONE}{UNITS}{DATES}");

        assert_eq!(
            merge(&base, &grouped, &added),
            format!("## Facts\n\n{UNITS}\n## Style\n\n{TONE}{DATES}")
        );
        assert_eq!(
            merge(&base, &added, &grouped),
            format!("## Facts\n\n{UNITS}\n## Style\n\n{TONE}{DATES}")
        );
    }

    #[test]
    fn a_section_added_on_each_side_keeps_its_lines_and_the_blank_ones_around_it() {
        assert_eq!(
            merge(
                TONE,
                &format!("{TONE}\n## Facts\n\n{UNITS}"),
                &format!("{TONE}\n## Formats\n\n{DATES}")
            ),
            format!("{TONE}\n## Facts\n\n{UNITS}\n## Formats\n\n{DATES}")
        );
    }

    #[test]
    fn a_last_line_without_its_line_break_is_still_a_line_of_its_own() {
        assert_eq!(
            merge(
                TONE.trim_end(),
                &format!("{TONE}{}", UNITS.trim_end()),
                &format!("{TONE}{}", DATES.trim_end())
            ),
            format!("{TONE}{UNITS}{DATES}")
        );
    }
}
