//! The words of where a child worktree shows outside the Agents panel
//! (phase 21, ADR 0205, 0206): a chat tab's tip, a sub-agent's header,
//! the title band's chip, the count on a sidebar row and a Board card,
//! and the timeline's cards. Use the Glossary's terms: Root worktree,
//! Child worktree, Merge back.

use ensemblr_client::WorktreeSummary;
use ensemblr_lang::Msg;

use crate::strings::{msg, tr_with};

/// The arrow between a child's branch and the root's, in the title band.
pub(crate) const INTO: Msg = msg("worktree-marks-into");

/// A chat tab's tip line, and the title band's tip: the child and its
/// branch.
pub(crate) fn works_in(name: &str, branch: &str) -> String {
    tr_with(
        "worktree-marks-works-in",
        &[("name", name.into()), ("branch", branch.into())],
    )
}

/// A sub-agent's header line.
pub(crate) fn header(name: &str, branch: &str, root_branch: &str) -> String {
    tr_with(
        "worktree-marks-header",
        &[
            ("name", name.into()),
            ("branch", branch.into()),
            ("root", root_branch.into()),
        ],
    )
}

/// The title band's chip tip: where the open tab runs and what it merges
/// into.
pub(crate) fn chip_tip(name: &str, branch: &str, root_branch: &str) -> String {
    tr_with(
        "worktree-marks-chip-tip",
        &[
            ("name", name.into()),
            ("branch", branch.into()),
            ("root", root_branch.into()),
        ],
    )
}

/// The tip of a row's or card's worktree count: one line per live child,
/// its name and branch, and how many of its Sessions work.
pub(crate) fn count_tip(children: &[&WorktreeSummary]) -> String {
    let mut tip = tr_with(
        "worktree-marks-count-tip",
        &[("count", children.len().into())],
    );
    for child in children {
        let line = if child.working > 0 {
            tr_with(
                "worktree-marks-count-child-working",
                &[
                    ("name", child.name.as_str().into()),
                    ("branch", child.branch.as_str().into()),
                    ("working", child.working.into()),
                ],
            )
        } else {
            tr_with(
                "worktree-marks-count-child",
                &[
                    ("name", child.name.as_str().into()),
                    ("branch", child.branch.as_str().into()),
                ],
            )
        };
        tip.push('\n');
        tip.push_str(&line);
    }
    tip
}

/// A timeline card's line: `start_conversation` cut a worktree.
pub(crate) fn cut(running: bool, name: &str, root_branch: Option<&str>) -> String {
    let args = |root: &str| vec![("name", name.into()), ("root", root.into())];
    match (running, root_branch) {
        (true, Some(root)) => tr_with("worktree-marks-cutting-from", &args(root)),
        (true, None) => tr_with("worktree-marks-cutting", &[("name", name.into())]),
        (false, Some(root)) => tr_with("worktree-marks-cut-from", &args(root)),
        (false, None) => tr_with("worktree-marks-cut", &[("name", name.into())]),
    }
}

/// A timeline card's line: `merge_worktree` merged a child back.
pub(crate) fn merged(name: &str, root_branch: Option<&str>, files: Option<u32>) -> String {
    match (root_branch, files) {
        (Some(root), Some(count)) => tr_with(
            "worktree-marks-merged-into-files",
            &[
                ("name", name.into()),
                ("root", root.into()),
                ("count", count.into()),
            ],
        ),
        (Some(root), None) => tr_with(
            "worktree-marks-merged-into",
            &[("name", name.into()), ("root", root.into())],
        ),
        (None, Some(count)) => tr_with(
            "worktree-marks-merged-files",
            &[("name", name.into()), ("count", count.into())],
        ),
        (None, None) => tr_with("worktree-marks-merged", &[("name", name.into())]),
    }
}

/// The same card while the call runs.
pub(crate) fn merging(name: &str, root_branch: Option<&str>) -> String {
    match root_branch {
        Some(root) => tr_with(
            "worktree-marks-merging-into",
            &[("name", name.into()), ("root", root.into())],
        ),
        None => tr_with("worktree-marks-merging", &[("name", name.into())]),
    }
}

/// A refused merge, with the files it names.
pub(crate) fn refused(name: &str, reason: &str, files: &[String]) -> String {
    if files.is_empty() {
        tr_with(
            "worktree-marks-refused",
            &[("name", name.into()), ("reason", reason.into())],
        )
    } else {
        tr_with(
            "worktree-marks-refused-files",
            &[
                ("name", name.into()),
                ("reason", reason.into()),
                ("files", files.join(", ").into()),
            ],
        )
    }
}

/// A timeline card's line: `discard_worktree` discarded a child.
pub(crate) fn discarded(name: &str, snapshot: Option<&str>) -> String {
    match snapshot {
        Some(snapshot) => tr_with(
            "worktree-marks-discarded-kept",
            &[("name", name.into()), ("snapshot", snapshot.into())],
        ),
        None => tr_with("worktree-marks-discarded", &[("name", name.into())]),
    }
}

/// The same card while the call runs.
pub(crate) fn discarding(name: &str) -> String {
    tr_with("worktree-marks-discarding", &[("name", name.into())])
}

/// The action a Child worktree call attempted, given its operation's verb and name.
pub(crate) fn attempt(verb: &str, name: &str) -> String {
    tr_with(
        "worktree-marks-attempt",
        &[("verb", verb.into()), ("name", name.into())],
    )
}
