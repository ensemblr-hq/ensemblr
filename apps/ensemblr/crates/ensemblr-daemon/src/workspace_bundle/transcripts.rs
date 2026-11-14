//! Where each Harness keeps a Session's transcript on this Machine, for
//! phase 19's Move to put one there: Claude Code's entry is named after the
//! worktree's path, Codex finds a rollout by its thread wherever its date
//! directory is, and Pi opens a session by the name it was made with.

use std::path::{Path, PathBuf};

use ensemblr_core::session::HarnessId;

/// Where Codex and Pi keep their sessions, below their homes.
const SESSIONS: &str = "sessions";

/// Where each Harness keeps its files on this Machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Homes {
    /// The user's home, where `~/.claude/projects` is.
    pub(crate) home: PathBuf,
    /// Codex's home, `$CODEX_HOME` or `~/.codex`.
    pub(crate) codex: PathBuf,
    /// Pi's, `$PI_CODING_AGENT_DIR` or `~/.pi/agent`.
    pub(crate) pi: PathBuf,
}

impl Homes {
    /// This daemon's: from its own environment.
    ///
    /// shortcut: the daemon's environment, not the login shell's that the
    /// Harness probe reads; upgrade when `sessions` hands its backends'
    /// homes out.
    pub(crate) fn here() -> Self {
        let variable = |name: &str| {
            std::env::var_os(name)
                .filter(|value| Path::new(value).is_absolute())
                .map(PathBuf::from)
        };
        let home = variable("HOME").unwrap_or_else(|| PathBuf::from("/"));
        Self {
            codex: variable("CODEX_HOME").unwrap_or_else(|| home.join(".codex")),
            pi: variable("PI_CODING_AGENT_DIR").unwrap_or_else(|| home.join(".pi/agent")),
            home,
        }
    }
}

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
