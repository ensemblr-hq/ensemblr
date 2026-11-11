//! A Workspace's preview tabs (phase 10, plan §1.4): a file, a diff or a
//! conflict that review opens shows in the centre's strip after the chat
//! tabs, one file a tab. The tab not kept gives its place to the next file
//! opened; Keep Preview Tab Open (⌘⇧O) keeps the one in front.

use ensemblr_client::FileRef;

use crate::state::review::Preview;

/// A preview tab's label, its file's name, and its tooltip, the whole path.
pub(crate) fn label(preview: &Preview) -> (String, String) {
    let path = match preview {
        Preview::Diff { path, .. }
        | Preview::Conflict { path, .. }
        | Preview::File {
            file: FileRef::Workspace { path },
            ..
        } => path.to_string(),
        Preview::File {
            file: FileRef::External { path },
            ..
        } => path.display().to_string(),
    };
    let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
    (name, path)
}

/// One preview tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PreviewTab {
    /// What it shows.
    pub(crate) preview: Preview,
    /// Kept: the next file opens in a tab of its own.
    pub(crate) kept: bool,
}

/// One Workspace's preview tabs, and the one in front while a chat tab
/// isn't.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Previews {
    tabs: Vec<PreviewTab>,
    shown: Option<usize>,
}

impl Previews {
    /// The tabs, in the strip's order.
    pub(crate) fn tabs(&self) -> &[PreviewTab] {
        &self.tabs
    }

    /// The place of the one in front, if one is.
    pub(crate) const fn shown(&self) -> Option<usize> {
        self.shown
    }

    /// What the one in front shows.
    pub(crate) fn shown_preview(&self) -> Option<&Preview> {
        self.tabs.get(self.shown?).map(|tab| &tab.preview)
    }

    /// Brings `preview` to the front: the tab that shows it, else in place
    /// of the tab not kept, else in a new tab at the end.
    pub(crate) fn open(&mut self, preview: Preview) {
        let at = if let Some(at) = self.tabs.iter().position(|tab| tab.preview == preview) {
            at
        } else if let Some((at, tab)) = self.tabs.iter_mut().enumerate().find(|(_, tab)| !tab.kept)
        {
            *tab = PreviewTab {
                preview,
                kept: false,
            };
            at
        } else {
            self.tabs.push(PreviewTab {
                preview,
                kept: false,
            });
            self.tabs.len() - 1
        };
        self.shown = Some(at);
    }

    /// Keeps the tab in front; whether that changed anything.
    pub(crate) fn keep(&mut self) -> bool {
        match self.shown.and_then(|at| self.tabs.get_mut(at)) {
            Some(tab) if !tab.kept => {
                tab.kept = true;
                true
            }
            _ => false,
        }
    }

    /// Brings the `at`th to the front.
    pub(crate) fn show(&mut self, at: usize) {
        if at < self.tabs.len() {
            self.shown = Some(at);
        }
    }

    /// Whether moving the `from`th into the gap before the `to`th (`to`
    /// the count: last) would change the order.
    pub(crate) fn moves(&self, from: usize, to: usize) -> bool {
        from < self.tabs.len() && to <= self.tabs.len() && to != from && to != from + 1
    }

    /// Moves the `from`th into the gap before the `to`th (`to` the count:
    /// last); the one in front stays in front. Whether anything moved.
    pub(crate) fn move_tab(&mut self, from: usize, to: usize) -> bool {
        if !self.moves(from, to) {
            return false;
        }
        let shown = self.shown_preview().cloned();
        let tab = self.tabs.remove(from);
        self.tabs.insert(if to > from { to - 1 } else { to }, tab);
        self.shown = shown.and_then(|shown| self.tabs.iter().position(|tab| tab.preview == shown));
        true
    }

    /// A chat tab comes to the front; whether a preview was.
    pub(crate) const fn hide(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// Closes the `at`th; the chat tab comes to the front if it was there.
    pub(crate) fn close(&mut self, at: usize) {
        if at >= self.tabs.len() {
            return;
        }
        self.tabs.remove(at);
        self.shown = match self.shown {
            Some(shown) if shown == at => None,
            Some(shown) if shown > at => Some(shown - 1),
            shown => shown,
        };
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::DiffSource;

    use super::{PreviewTab, Previews, label};
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::review::Preview;

    fn diff(path: &str) -> Preview {
        Preview::Diff {
            workspace: workspace_id(1),
            source: DiffSource::AllChanges,
            path: RepoPath::parse(path).unwrap(),
        }
    }

    fn files(previews: &Previews) -> Vec<(Preview, bool)> {
        previews
            .tabs()
            .iter()
            .map(|PreviewTab { preview, kept }| (preview.clone(), *kept))
            .collect()
    }

    #[test]
    fn the_next_file_takes_the_preview_tabs_place_until_it_is_kept() {
        let mut previews = Previews::default();

        previews.open(diff("a.rs"));
        previews.open(diff("b.rs"));
        assert_eq!(files(&previews), [(diff("b.rs"), false)]);

        assert!(previews.keep());
        assert!(!previews.keep(), "kept already");
        previews.open(diff("c.rs"));
        assert_eq!(
            files(&previews),
            [(diff("b.rs"), true), (diff("c.rs"), false)]
        );
        assert_eq!(previews.shown_preview(), Some(&diff("c.rs")));
    }

    #[test]
    fn a_file_already_open_comes_to_the_front_in_its_own_tab() {
        let mut previews = Previews::default();
        previews.open(diff("a.rs"));
        previews.keep();
        previews.open(diff("b.rs"));

        previews.open(diff("a.rs"));

        assert_eq!(previews.tabs().len(), 2);
        assert_eq!(previews.shown(), Some(0));
    }

    #[test]
    fn a_preview_tab_is_labelled_with_its_files_name() {
        assert_eq!(
            label(&diff("src/state/review.rs")),
            ("review.rs".to_owned(), "src/state/review.rs".to_owned())
        );
        assert_eq!(label(&diff("README.md")).0, "README.md");
    }

    #[test]
    fn a_preview_tab_moves_into_a_gap_and_the_one_in_front_stays_in_front() {
        let mut previews = Previews::default();
        for path in ["a.rs", "b.rs", "c.rs"] {
            previews.open(diff(path));
            previews.keep();
        }
        previews.show(1);
        let order = |previews: &Previews| -> Vec<Preview> {
            files(previews)
                .into_iter()
                .map(|(preview, _)| preview)
                .collect()
        };

        // a into the gap after c: last.
        assert!(previews.move_tab(0, 3));
        assert_eq!(order(&previews), [diff("b.rs"), diff("c.rs"), diff("a.rs")]);
        assert_eq!(previews.shown_preview(), Some(&diff("b.rs")));

        // a back into the gap before b: first.
        assert!(previews.move_tab(2, 0));
        assert_eq!(order(&previews), [diff("a.rs"), diff("b.rs"), diff("c.rs")]);
        assert_eq!(previews.shown(), Some(1));

        // Into the gap on either side of itself, or out of range: nothing.
        assert!(!previews.move_tab(1, 1));
        assert!(!previews.move_tab(1, 2));
        assert!(!previews.move_tab(3, 0));
        assert!(!previews.move_tab(0, 4));
        assert_eq!(order(&previews), [diff("a.rs"), diff("b.rs"), diff("c.rs")]);
    }

    #[test]
    fn closing_the_tab_in_front_brings_the_chat_back() {
        let mut previews = Previews::default();
        previews.open(diff("a.rs"));
        previews.keep();
        previews.open(diff("b.rs"));

        previews.close(0);
        assert_eq!(previews.shown(), Some(0), "b moved into a's place");
        previews.close(0);
        assert_eq!((previews.shown(), previews.tabs().len()), (None, 0));

        previews.open(diff("c.rs"));
        assert!(previews.hide());
        assert!(!previews.hide());
        assert_eq!(previews.shown_preview(), None);
        previews.show(0);
        assert_eq!(previews.shown_preview(), Some(&diff("c.rs")));
        previews.show(5);
        assert_eq!(previews.shown(), Some(0));
    }
}
