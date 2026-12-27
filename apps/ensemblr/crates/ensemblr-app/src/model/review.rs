//! Builder C: what the review views show, as plain data folded from the
//! daemon's answers (plan §3.1): the Changes rows (flat or by folder,
//! Conflicts first), the All files tree, the code surface's rows (from
//! `ensemblr_core::review::rows`, with tabs expanded, hidden characters,
//! wrap segments and thread rows), the Checks sections, the merge dialog's
//! sections, a Markdown document's frontmatter and links, a file's
//! language, and a picture's zoom. No GPUI, no I/O.

pub(crate) mod changes;
pub(crate) mod checks;
pub(crate) mod deployment;
pub(crate) mod diff_rows;
pub(crate) mod files;
pub(crate) mod language;
pub(crate) mod markdown_doc;
pub(crate) mod merge;
pub(crate) mod notices;
pub(crate) mod strip;
pub(crate) mod text;
pub(crate) mod want;
pub(crate) mod zoom;

/// The right panel's four tabs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum PanelTab {
    /// The Workspace's agents, open and recently closed, in their
    /// delegation trees (`model::agents`). The panel opens on it.
    #[default]
    Agents,
    /// The worktree's files.
    AllFiles,
    /// What changed.
    Changes,
    /// The pull request, its checks, the comments and todos.
    Checks,
}

impl PanelTab {
    /// Every tab, in the strip's order.
    pub(crate) const ALL: [Self; 4] = [Self::Agents, Self::AllFiles, Self::Changes, Self::Checks];
}
