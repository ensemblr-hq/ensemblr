//! The edited files git leaves out of the worktree, `.context/` and the
//! rest of what it ignores, which no diff summary lists. The daemon says
//! which, once for each file; until it has, a file shows, so an answer
//! that never comes hides nothing.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use ensemblr_core::{RepoPath, WorkspaceId, WorktreeId};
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

    /// Asks the daemon about the files of `edited` not asked about yet, each
    /// of the worktree of `workspace` that holds it: the root's folder, or the
    /// Session's Child worktree with its own. A file outside both is left to
    /// be asked about later. `cx` runs the questions.
    pub(super) fn ask(
        &mut self,
        edited: Vec<PathBuf>,
        workspace: WorkspaceId,
        (root, child): (Option<&Path>, Option<&(WorktreeId, PathBuf)>),
        cx: &mut Context<'_, TimelineView>,
    ) {
        let fresh: Vec<(PathBuf, Asked)> = edited
            .into_iter()
            .filter_map(|file| {
                let asked = asked_as(&file, root, child)?;
                Some((file, asked))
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
        let (in_root, in_child): (Vec<_>, Vec<_>) = fresh
            .into_iter()
            .partition(|(_, asked)| asked.worktree.is_none());
        for chunk in in_root
            .chunks(MOST_PATHS)
            .chain(in_child.chunks(MOST_PATHS))
        {
            let chunk = chunk.to_vec();
            let worktree = chunk.first().and_then(|(_, asked)| asked.worktree);
            let paths = chunk.iter().map(|(_, asked)| asked.path.clone()).collect();
            let client = client.clone();
            let asking =
                io.run(async move { client.ignored_paths_in(workspace, worktree, paths).await });
            cx.spawn(async move |view, cx| {
                let Some(Ok(ignored)) = asking.await else {
                    return;
                };
                let _gone = view.update(cx, |view, cx| {
                    let files = &mut view.ignored.files;
                    files.extend(
                        chunk
                            .into_iter()
                            .filter(|(_, asked)| ignored.contains(&asked.path))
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

/// How the daemon is asked about a file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asked {
    /// The Child worktree whose rules answer; `None` for the root's.
    worktree: Option<WorktreeId>,
    /// The file's path in that worktree.
    path: RepoPath,
}

/// How to ask the daemon about `file`, given the `root` worktree's folder and
/// the Session's `child` worktree with its own. A Child's `.context/` is a link
/// to the Workspace's, so the root answers for it. Returns `None` for a file
/// outside both.
fn asked_as(
    file: &Path,
    root: Option<&Path>,
    child: Option<&(WorktreeId, PathBuf)>,
) -> Option<Asked> {
    let in_child = child.and_then(|(id, folder)| Some((*id, repo_path(file, folder)?)));
    match in_child {
        Some((id, path)) => Some(Asked {
            worktree: (!path.as_str().starts_with(".context/")).then_some(id),
            path,
        }),
        None => Some(Asked {
            worktree: None,
            path: repo_path(file, root?)?,
        }),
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

    use ensemblr_core::WorktreeId;

    use super::{asked_as, repo_path};

    #[test]
    fn each_file_is_asked_of_the_worktree_that_holds_it() {
        let id = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
        let (root, child) = (Path::new("/w/lully"), (id, "/w/parser".into()));
        let asked = |file: &str| {
            asked_as(Path::new(file), Some(root), Some(&child))
                .map(|asked| (asked.worktree, asked.path.as_str().to_owned()))
        };
        let of = |worktree, path: &str| Some((worktree, path.to_owned()));
        assert_eq!(
            asked("/w/parser/.context/plan.md"),
            of(None, ".context/plan.md"),
            "a link to the Workspace's"
        );
        assert_eq!(
            asked("/w/parser/generated/a.rs"),
            of(Some(id), "generated/a.rs")
        );
        assert_eq!(asked("generated/a.rs"), of(Some(id), "generated/a.rs"));
        assert_eq!(asked("/w/lully/src/a.rs"), of(None, "src/a.rs"));
        assert_eq!(asked("/elsewhere/a.rs"), None);
    }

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
