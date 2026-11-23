//! The words of where a child worktree shows outside the Agents panel
//! (phase 21, ADR 0205, 0206): a chat tab's tip, a sub-agent's header,
//! the title band's chip, the count on a sidebar row and a Board card,
//! and the timeline's cards. Use the Glossary's terms: Root worktree,
//! Child worktree, Merge back.

use std::fmt::Write as _;

use ensemblr_client::WorktreeSummary;

/// The arrow between a child's branch and the root's, in the title band.
pub(crate) const INTO: &str = "\u{2192}";

/// A chat tab's tip line, and the title band's tip: the child and its
/// branch.
pub(crate) fn works_in(name: &str, branch: &str) -> String {
    format!("Worktree {name} on {branch}")
}

/// A sub-agent's header line.
pub(crate) fn header(name: &str, branch: &str, root_branch: &str) -> String {
    format!("Works in {name} on {branch} \u{b7} merges into {root_branch}")
}

/// The title band's chip tip: where the open tab runs and what it merges
/// into.
pub(crate) fn chip_tip(name: &str, branch: &str, root_branch: &str) -> String {
    format!("Worktree {name}\n{branch}\nMerges into {root_branch}")
}

/// The tip of a row's or card's worktree count: one line per live child,
/// its name and branch, and how many of its Sessions work.
pub(crate) fn count_tip(children: &[&WorktreeSummary]) -> String {
    let mut tip = match children.len() {
        1 => "1 child worktree".to_owned(),
        count => format!("{count} child worktrees"),
    };
    for child in children {
        let _ = write!(tip, "\n{} \u{b7} {}", child.name, child.branch);
        if child.working > 0 {
            let _ = write!(tip, " \u{b7} {} working", child.working);
        }
    }
    tip
}

/// The accessible name of a worktree count.
pub(crate) fn count_name(count: usize) -> String {
    match count {
        1 => "1 child worktree".to_owned(),
        count => format!("{count} child worktrees"),
    }
}

/// A timeline card's line: `start_conversation` cut a worktree.
pub(crate) fn cut(running: bool, name: &str, root_branch: Option<&str>) -> String {
    let verb = if running { "Cutting" } else { "Cut" };
    match root_branch {
        Some(root) => format!("{verb} worktree {name} from {root}"),
        None => format!("{verb} worktree {name}"),
    }
}

/// A timeline card's line: `merge_worktree` merged a child back.
pub(crate) fn merged(name: &str, root_branch: Option<&str>, files: Option<u32>) -> String {
    let mut line = format!("Merged {name}");
    if let Some(root) = root_branch {
        let _ = write!(line, " into {root}");
    }
    match files {
        Some(1) => line.push_str(": 1 file"),
        Some(count) => {
            let _ = write!(line, ": {count} files");
        }
        None => {}
    }
    line
}

/// The same card while the call runs.
pub(crate) fn merging(name: &str, root_branch: Option<&str>) -> String {
    match root_branch {
        Some(root) => format!("Merging {name} into {root}"),
        None => format!("Merging {name}"),
    }
}

/// A refused merge, with the files it names.
pub(crate) fn refused(name: &str, reason: &str, files: &[String]) -> String {
    let mut line = format!("Merge of {name} refused: {reason}");
    if !files.is_empty() {
        let _ = write!(line, " ({})", files.join(", "));
    }
    line
}

/// A timeline card's line: `discard_worktree` discarded a child.
pub(crate) fn discarded(name: &str, snapshot: Option<&str>) -> String {
    match snapshot {
        Some(snapshot) => format!("Discarded {name}, kept as {snapshot}"),
        None => format!("Discarded {name}"),
    }
}

/// The same card while the call runs.
pub(crate) fn discarding(name: &str) -> String {
    format!("Discarding {name}")
}

/// A Dock terminal tab's label in a child: the child's name before it.
pub(crate) fn terminal_label(name: &str, label: &str) -> String {
    format!("{name} \u{b7} {label}")
}
