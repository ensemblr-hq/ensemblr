//! Inline file citations as paths relative to the Session's worktree or the Workspace root.

use std::path::Path;

use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{RepoPath, links::lexical};
use ensemblr_ui::markdown::paths::{candidate, code_spans};

use crate::model::chat::timeline::Row;

/// Returns the settled Markdown shown by `row` and the sequence used to render it.
pub(crate) fn settled_markdown(row: &Row) -> Option<(TimelineSeq, &str)> {
    let Row::Entry(row) = row else {
        return None;
    };
    let markdown = match &row.entry.kind {
        EntryKind::Text { text, .. } => text,
        EntryKind::SubagentStarted { .. } => {
            row.followers
                .iter()
                .find_map(|follower| match &follower.kind {
                    EntryKind::SubagentEnded { summary, .. } => Some(summary),
                    _ => None,
                })?
        }
        _ => return None,
    };
    Some((row.entry.seq, markdown))
}

/// Returns the eligible code spans in `markdown` paired with their cited paths.
pub(crate) fn path_candidates(markdown: &str) -> Vec<(&str, &Path)> {
    code_spans(markdown)
        .into_iter()
        .filter_map(|code| {
            let (path, _) = candidate(code)?;
            let path = Path::new(path);
            (!path.starts_with("~")).then_some((code, path))
        })
        .collect()
}

/// Resolves `candidates` relative to the lookup root.
/// `roots` gives the Session root first and lookup root second.
pub(crate) fn asked_paths(
    candidates: &[(&str, &Path)],
    roots: (&Path, &Path),
) -> Vec<(String, RepoPath)> {
    let (session, lookup) = (lexical(roots.0), lexical(roots.1));
    candidates
        .iter()
        .filter_map(|&(code, path)| {
            let relative =
                in_root(&session, path, &lookup).or_else(|| in_root(&lookup, path, &lookup))?;
            Some((code.to_owned(), relative))
        })
        .collect()
}

/// Returns `path`, anchored at `anchor`, as a validated path inside `root`.
fn in_root(anchor: &Path, path: &Path, root: &Path) -> Option<RepoPath> {
    let full = lexical(&anchor.join(path));
    let relative = full.strip_prefix(root).ok()?.to_str()?;
    RepoPath::parse(relative).ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{asked_paths, path_candidates};

    /// An escaped relative path can name a file in the other root, and unrelated paths are dropped.
    #[test]
    fn path_chip_requests_stay_in_one_of_the_roots() {
        let markdown =
            "`src/a.rs:20` `/workspace/root/lib.rs` `../root/notes.md` `~/x.rs` `/other/x.rs`";
        let child = Path::new("/workspace/child");
        let root = Path::new("/workspace/root");
        let candidates = path_candidates(markdown);
        let paths: Vec<_> = asked_paths(&candidates, (child, child))
            .into_iter()
            .chain(asked_paths(&candidates, (child, root)))
            .collect();
        let shown: Vec<_> = paths
            .iter()
            .map(|(code, path)| (code.as_str(), path.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("src/a.rs:20", "src/a.rs"),
                ("src/a.rs:20", "src/a.rs"),
                ("/workspace/root/lib.rs", "lib.rs"),
                ("../root/notes.md", "notes.md")
            ]
        );
    }
}
