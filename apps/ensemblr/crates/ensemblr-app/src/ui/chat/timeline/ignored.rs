//! The edited files git leaves out of the worktree, `.context/` and the
//! rest of what it ignores, which no diff summary lists. The daemon says
//! which, once for each file; until it has, a file shows, so an answer
//! that never comes hides nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::Context;

use super::TimelineView;

/// The most paths one question names, as the daemon takes them.
const MOST_PATHS: usize = 500;

/// What git leaves out of a timeline's edited files.
#[derive(Default)]
pub(super) struct Ignored {
    /// The files git leaves out, as the calls name them.
    files: HashSet<PathBuf>,
    /// Every file asked about, answered or not.
    asked: HashSet<PathBuf>,
    /// The timeline's revision whose files were last asked about.
    pub(super) seen: Option<u64>,
    /// Counts each answer, so the lines are laid out again.
    pub(super) revision: u64,
}

impl Ignored {
    /// The files git leaves out, as the calls name them.
    pub(super) const fn files(&self) -> &HashSet<PathBuf> {
        &self.files
    }

    /// Asks the daemon about the files of `edited` not asked about yet,
    /// `workspace`'s worktrees at `roots`, the Session's Child one first; a
    /// file outside them all is left to be asked about later. A Child worktree's
    /// path is asked about as the same path of the Workspace's, whose ignore
    /// rules they share.
    /// `cx` runs the question.
    pub(super) fn ask(
        &mut self,
        edited: Vec<PathBuf>,
        (workspace, roots): (WorkspaceId, &[PathBuf]),
        cx: &mut Context<'_, TimelineView>,
    ) {
        let fresh: Vec<(PathBuf, RepoPath)> = edited
            .into_iter()
            .filter_map(|file| {
                let path = roots.iter().find_map(|root| repo_path(&file, root))?;
                Some((file, path))
            })
            .filter(|(file, _)| self.asked.insert(file.clone()))
            .collect();
        if fresh.is_empty() {
            return;
        }
        let Some(app) = super::row::app(cx) else {
            return;
        };
        let app = app.read(cx);
        let (Some(client), Some(io)) = (
            app.client_of_workspace(workspace).cloned(),
            app.io().cloned(),
        ) else {
            return;
        };
        for chunk in fresh.chunks(MOST_PATHS) {
            let chunk = chunk.to_vec();
            let paths = chunk.iter().map(|(_, path)| path.clone()).collect();
            let client = client.clone();
            let asking = io.run(async move { client.ignored_paths(workspace, paths).await });
            cx.spawn(async move |view, cx| {
                let Some(Ok(ignored)) = asking.await else {
                    return;
                };
                let _gone = view.update(cx, |view, cx| {
                    let files = &mut view.ignored.files;
                    files.extend(
                        chunk
                            .into_iter()
                            .filter(|(_, path)| ignored.contains(path))
                            .map(|(file, _)| file),
                    );
                    view.ignored.revision += 1;
                    cx.notify();
                });
            })
            .detach();
        }
    }
}

/// `file`, as a call names it, as a path of the worktree at `root`; `None`
/// for one outside it.
pub(super) fn repo_path(file: &Path, root: &Path) -> Option<RepoPath> {
    let inside = if file.is_absolute() {
        file.strip_prefix(root).ok()?
    } else {
        file
    };
    RepoPath::parse(&inside.to_string_lossy()).ok()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::repo_path;

    #[test]
    fn a_file_is_asked_about_as_a_path_of_the_worktree() {
        let root = Path::new("/w/lully");
        let shown =
            |file: &str| repo_path(Path::new(file), root).map(|path| path.as_str().to_owned());
        assert_eq!(
            shown("/w/lully/.context/plan.md").as_deref(),
            Some(".context/plan.md")
        );
        assert_eq!(
            shown("src/a.rs").as_deref(),
            Some("src/a.rs"),
            "relative to the worktree"
        );
        assert_eq!(shown("/elsewhere/notes.md"), None, "outside it");
    }
}
