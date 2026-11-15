//! Where each Harness keeps a Session's transcript on this Machine, for
//! phase 19's Move to put one there: Claude Code's entry is named after the
//! worktree's path, Codex finds a rollout by its thread wherever its date
//! directory is, and Pi opens a session by the name it was made with.

use std::io;
use std::path::{Path, PathBuf};

use ensemblr_core::session::HarnessId;

use super::{Found, file_of, walk};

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

/// The files of `harness`'s conversation `id` for a turn in `worktree` that
/// a Move carries, each named relative to the Harness's own place for it,
/// `/`-separated: Claude Code's `<id>.jsonl` and the `<id>/` folder beside
/// it, Codex's rollout and all of Pi's session directory. The fake keeps
/// none, and a Session whose Harness never wrote a file sends none. Links,
/// sockets and pipes are left out. Blocks.
///
/// # Errors
///
/// What reading a directory failed with.
pub(super) fn files_of(
    homes: &Homes,
    harness: HarnessId,
    id: ensemblr_base::SessionId,
    worktree: &Path,
) -> io::Result<Vec<Found>> {
    let Some(place) = place(homes, harness, id, worktree) else {
        return Ok(Vec::new());
    };
    match harness {
        HarnessId::ClaudeCode => {
            let mut found: Vec<Found> = file_of(&place.path, &format!("{id}.jsonl"))?
                .into_iter()
                .collect();
            found.extend(walk(&place.root.join(id.to_string()), &id.to_string())?.files);
            Ok(found)
        }
        HarnessId::Codex => {
            let name = place
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            Ok(file_of(&place.path, &name)?.into_iter().collect())
        }
        HarnessId::Pi => Ok(walk(&ensemblr_pi::session_directory(&homes.pi, id), "")?.files),
        HarnessId::Fake => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use ensemblr_core::session::HarnessId;

    use super::{Homes, files_of};

    fn id(n: u128) -> ensemblr_base::SessionId {
        ensemblr_base::SessionId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn homes(top: &Path) -> Homes {
        Homes {
            home: top.join("home"),
            codex: top.join("codex"),
            pi: top.join("pi"),
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn names(found: &[super::Found]) -> Vec<&str> {
        found.iter().map(|found| found.name.as_str()).collect()
    }

    #[test]
    fn claude_codes_transcript_and_its_folder_are_found_under_the_worktrees_entry() {
        let top = tempfile::tempdir().unwrap();
        let homes = homes(top.path());
        let worktree = top.path().join("work");
        fs::create_dir_all(&worktree).unwrap();
        let session = id(7);
        let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, &worktree);
        write(&entry.join(format!("{session}.jsonl")), "{}\n");
        write(
            &entry.join(format!("{session}/subagents/agent-1.jsonl")),
            "{}\n",
        );
        write(&entry.join(format!("{}.jsonl", id(8))), "another session\n");

        let found = files_of(&homes, HarnessId::ClaudeCode, session, &worktree).unwrap();

        assert_eq!(
            names(&found),
            [
                format!("{session}.jsonl"),
                format!("{session}/subagents/agent-1.jsonl")
            ]
        );
    }

    #[test]
    fn codexs_rollout_is_found_wherever_its_date_directory_is() {
        let top = tempfile::tempdir().unwrap();
        let homes = homes(top.path());
        let thread = id(9);
        let name = format!("rollout-2026-01-02T03-04-05-{thread}.jsonl");
        write(&homes.codex.join("sessions/2026/01/02").join(&name), "{}\n");
        write(
            &homes.codex.join("sessions/2026/01/02/rollout-other.jsonl"),
            "{}\n",
        );

        let found = files_of(&homes, HarnessId::Codex, thread, top.path()).unwrap();

        assert_eq!(names(&found), [name.as_str()]);
    }

    #[test]
    fn pis_whole_session_directory_is_found() {
        let top = tempfile::tempdir().unwrap();
        let homes = homes(top.path());
        let session = id(11);
        let directory = ensemblr_pi::session_directory(&homes.pi, session);
        write(
            &directory.join(ensemblr_pi::session_file_name(None, session)),
            "{}\n",
        );
        write(&directory.join("extra/notes.txt"), "notes\n");

        let found = files_of(&homes, HarnessId::Pi, session, top.path()).unwrap();

        assert_eq!(found.len(), 2);
        assert!(names(&found).contains(&"extra/notes.txt"));
    }

    #[test]
    fn the_fake_and_a_session_that_never_wrote_a_file_send_nothing() {
        let top = tempfile::tempdir().unwrap();
        let homes = homes(top.path());

        for harness in [
            HarnessId::Fake,
            HarnessId::ClaudeCode,
            HarnessId::Codex,
            HarnessId::Pi,
        ] {
            let found = files_of(&homes, harness, id(1), top.path()).unwrap();
            assert!(found.is_empty(), "{harness:?}");
        }
    }

    #[test]
    fn a_link_in_a_transcript_folder_is_left_out() {
        let top = tempfile::tempdir().unwrap();
        let homes = homes(top.path());
        let worktree = top.path().join("work");
        fs::create_dir_all(&worktree).unwrap();
        let session = id(7);
        let entry = ensemblr_sandbox::claude_projects_entry(&homes.home, &worktree);
        write(&entry.join(format!("{session}/real.jsonl")), "{}\n");
        std::os::unix::fs::symlink("/etc/hosts", entry.join(format!("{session}/link.jsonl")))
            .unwrap();

        let found = files_of(&homes, HarnessId::ClaudeCode, session, &worktree).unwrap();

        assert_eq!(names(&found), [format!("{session}/real.jsonl")]);
    }
}
