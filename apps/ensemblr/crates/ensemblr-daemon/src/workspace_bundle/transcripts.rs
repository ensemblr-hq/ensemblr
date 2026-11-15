//! Where each Harness keeps a Session's transcript on this Machine, for
//! phase 19's Move to put one there: Claude Code's entry is named after the
//! worktree's path, Codex finds a rollout by its thread wherever its date
//! directory is, and Pi opens a session by the name it was made with.

use std::path::{Path, PathBuf};

use ensemblr_core::session::HarnessId;

pub(crate) use crate::config::Homes;

/// Where Codex and Pi keep their sessions, below their homes.
const SESSIONS: &str = "sessions";

/// Where a Session's transcript is on this Machine, and the outermost
/// directory in which a link is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) path: PathBuf,
    pub(super) root: PathBuf,
}

/// Where `harness`'s transcript of its conversation `id` is for a turn in
/// `worktree`: `None` for the fake, which keeps none. Looks in Codex's and
/// Pi's directories, so it blocks.
pub(super) fn place(
    homes: &Homes,
    harness: HarnessId,
    id: ensemblr_base::SessionId,
    worktree: &Path,
) -> Option<Place> {
    match harness {
        HarnessId::ClaudeCode => {
            let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, worktree);
            Some(Place {
                path: entry.join(format!("{id}.jsonl")),
                root: entry,
            })
        }
        HarnessId::Codex => {
            let sessions = ensemblr_codex::sessions_directory(&homes.codex);
            Some(Place {
                path: ensemblr_codex::rollout_path(&sessions, id),
                root: sessions,
            })
        }
        HarnessId::Pi => {
            let directory = ensemblr_pi::session_directory(&homes.pi, id);
            Some(Place {
                path: ensemblr_pi::find_session_file(&directory, id)
                    .unwrap_or_else(|| directory.join(ensemblr_pi::session_file_name(None, id))),
                root: homes.pi.join(SESSIONS),
            })
        }
        HarnessId::Fake => None,
    }
}
