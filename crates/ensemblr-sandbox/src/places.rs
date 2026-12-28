//! Where things are on this machine, as the daemon knows them.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::Harness;

/// The paths a Task's sandbox is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The user's home directory.
    pub home: PathBuf,
    /// The harness the Task runs on. The sandbox shows that harness's state
    /// (Claude Code's `~/.claude`, Codex's home or Pi's) and lets its hosts
    /// through, and nothing of the others' (ADR 0087, ADR 0089).
    pub harness: Harness,
    /// Where Claude Code keeps its state: `CLAUDE_CONFIG_DIR`, as the user's
    /// login shell sets it. `None` means `~/.claude`. A Codex or Pi Task's
    /// sandbox hides it; a relative path, or one that holds the home
    /// directory, is ignored.
    pub claude_home: Option<PathBuf>,
    /// Where Codex keeps its state: `CODEX_HOME`, as the user's login shell
    /// sets it. `None` means `~/.codex`. A Codex Task's sandbox shows it;
    /// every other Task's hides it. A relative path, or one that holds the
    /// home directory, is ignored.
    pub codex_home: Option<PathBuf>,
    /// The directory of the Task's own where a Codex Task keeps its
    /// databases and logs (`sqlite_home` and `log_dir`) in place of those
    /// in Codex's home, which its sandbox doesn't show. A Codex Task's
    /// sandbox can write it, even inside a [`Places::private`] directory;
    /// the daemon makes it first, since a missing one isn't shown. Any
    /// other Task's ignores it.
    pub codex_state: Option<PathBuf>,
    /// Where Pi keeps its state: `PI_CODING_AGENT_DIR`, as the user's login
    /// shell sets it. `None` means `~/.pi/agent`. A relative path, or one
    /// that holds the home directory, is ignored. A Pi Task's sandbox shows
    /// it read-only; every other Task's hides it (ADR 0089).
    pub pi_home: Option<PathBuf>,
    /// The directory of the Task's own in Pi's `sessions` where a Pi Task
    /// keeps its session (`--session-dir`). A Pi Task's sandbox can write
    /// it and no other session; the daemon makes it first, since a missing
    /// one isn't shown. One that is a link, or that isn't in Pi's
    /// `sessions`, is ignored. Any other Task's ignores it.
    pub pi_session: Option<PathBuf>,
    /// Concierge's Pi extension, the approval gate a Pi Task loads with
    /// `-e`. A Pi Task's sandbox can read it, even inside a
    /// [`Places::private`] directory, and never write it. Any other Task's
    /// ignores it.
    pub pi_extension: Option<PathBuf>,
    /// The Memory of the Task's Project, the daemon's directory every
    /// Harness reads and adds to (ADR 0090). A Task's sandbox can write
    /// it, even inside a [`Places::private`] directory, and no other
    /// Project's; the daemon makes it first, since a missing one isn't
    /// shown. `None` for a Task in no Project.
    pub memory: Option<PathBuf>,
    /// Concierge Skills, the directory the daemon writes the enabled ones
    /// to (ADR 0090). A Task's sandbox can read it, even inside a
    /// [`Places::private`] directory, and never write it, so a Task can't
    /// plant a Skill the next unsandboxed Task loads.
    pub skills: Option<PathBuf>,
    /// The Task's Scratch. Every level can write it.
    pub scratch: PathBuf,
    /// The directory of the Task's Project, if it's in one. Every level can
    /// write it (ADR 0006).
    pub project: Option<PathBuf>,
    /// The Task's Folders, its Project's and its own. Folder access and up
    /// can write them, but for those in [`Places::read_only`].
    pub folders: Vec<PathBuf>,
    /// Those of [`Places::folders`] the Task only reads (ADR 0093), and
    /// any other path it must not write that it may reach, such as
    /// Ensemblr's root. Every level that reaches Folders shows them
    /// read-only where it shows them at all, and Full access, which
    /// otherwise has no sandbox, gets one that keeps everything as it is but
    /// these.
    pub read_only: Vec<PathBuf>,
    /// Paths, such as the installed Ensemblr root, whose write restriction
    /// beats attached Folders, even when the root itself is a Folder.
    /// No writable exceptions apply inside these paths. Required Task state
    /// inside one prevents the sandbox from starting.
    pub mandatory_read_only: Vec<PathBuf>,
    /// Directories no sandbox sees, except for the Scratch and the Project
    /// directory inside them: the daemon's data directory, which holds every
    /// Task's history and Scratch, and the directory of its socket.
    pub private: Vec<PathBuf>,
    /// Where the user's programs are: the directories of the login shell's
    /// `PATH` and the one `claude` itself is in. Every level can read them.
    pub programs: Vec<PathBuf>,
    /// The program of the Harness the Task runs on, where it was found. Only
    /// this one brings the packages around it, when npm or pnpm installed it
    /// (ADR 0298).
    pub harness_program: Option<PathBuf>,
    /// Where the harness runs. For Claude Code, its entry in
    /// `~/.claude/projects`, the one [`claude_projects_entry`] names, is
    /// writable; the daemon makes it first, since a missing one isn't shown.
    pub working_directory: PathBuf,
    /// The Claude Code session the Task resumes, if it has one. Its
    /// transcript is writable where an earlier working directory left it, so
    /// a Task whose level moved its working directory keeps its
    /// conversation. Anything but letters, digits, `-` and `_` is ignored.
    /// A Codex Task has no use for it: its `sessions` directory is writable
    /// whole. Nor has a Pi Task, whose session is in
    /// [`Places::pi_session`].
    pub session: Option<String>,
    /// Other directories the Task may have run in before: those of Projects
    /// it may have moved out of. Its session's transcript is writable in
    /// their entries too, and nothing else of theirs.
    pub earlier: Vec<PathBuf>,
}

/// Where Claude Code keeps the transcripts and memory of sessions that run
/// in `directory`: `~/.claude/projects/` and the directory's absolute path,
/// links resolved, with every character but an ASCII letter or digit
/// replaced by `-`.
///
/// It looks at the file system to resolve links; a `directory` that isn't
/// there is used as it is.
#[must_use]
pub fn claude_projects_entry(home: &Path, directory: &Path) -> PathBuf {
    let directory = fs::canonicalize(directory).unwrap_or_else(|_| directory.to_owned());
    home.join(".claude")
        .join("projects")
        .join(encode(&directory))
}

/// `directory` as Claude Code names its entry. It replaces each UTF-16
/// unit, so a character outside the Basic Multilingual Plane becomes two
/// dashes.
fn encode(directory: &Path) -> String {
    directory
        .to_string_lossy()
        .chars()
        .flat_map(|character| {
            let (kept, dashes) = if character.is_ascii_alphanumeric() {
                (Some(character), 0)
            } else {
                (None, character.len_utf16())
            };
            kept.into_iter().chain(std::iter::repeat_n('-', dashes))
        })
        .collect()
}

/// Whether `id` can name a file in a projects entry without leaving it.
pub(crate) fn is_session_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{claude_projects_entry, encode, is_session_id};

    #[test]
    fn everything_but_letters_and_digits_becomes_a_dash() {
        assert_eq!(
            encode(Path::new("/tmp/cc-e2e/data/x")),
            "-tmp-cc-e2e-data-x"
        );
        assert_eq!(
            encode(Path::new("/home/ada/My Notes_2.d/é")),
            "-home-ada-My-Notes-2-d--"
        );
        assert_eq!(encode(Path::new("/x/🦀")), "-x---");
    }

    #[test]
    fn the_entry_is_under_claude_projects_in_the_home_directory() {
        assert_eq!(
            claude_projects_entry(Path::new("/home/ada"), Path::new("/no/such/dir")),
            Path::new("/home/ada/.claude/projects/-no-such-dir")
        );
    }

    #[test]
    fn a_session_id_is_a_plain_file_name() {
        assert!(is_session_id("0b6c2f3e-4a1d-4c55-9b0e-2f1f7d0c9a11"));
        for id in ["", "..", "a/b", "a b", "x.jsonl", &"a".repeat(129)] {
            assert!(!is_session_id(id), "{id}");
        }
    }
}
