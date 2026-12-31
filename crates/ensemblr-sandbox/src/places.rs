//! Where things are on this machine, as the daemon knows them.

use std::fs;
use std::path::{Path, PathBuf};

use ensemblr_base::{Harness, lexical};

use crate::lists::{
    CLAUDE_HOME, CODEX_HOME, MUSE_CONFIG, PI_HOME, PI_ROOT, PLATFORM_SECRETS, PLATFORM_STARTUP,
    SECRETS, STARTUP,
};

/// The paths a Task's sandbox is built from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The user's home directory.
    pub home: PathBuf,
    /// The harness the Task runs on. The sandbox shows that harness's state
    /// (Claude Code's `~/.claude`, Codex's home, Pi's or Muse's) and lets its
    /// hosts through, and nothing of the others' (ADR 0087, ADR 0089).
    pub harness: Harness,
    /// Where Claude Code keeps its state: `CLAUDE_CONFIG_DIR`, as the user's
    /// login shell sets it. `None` means `~/.claude`. A Claude Code Task's
    /// sandbox gives it the rules of `~/.claude` (ADR 0301), a Codex or Pi
    /// Task's hides it; a relative path, or one that holds the home
    /// directory, or one at or below startup or secret places other than
    /// Harness homes, is ignored.
    pub claude_home: Option<PathBuf>,
    /// Where Codex keeps its state: `CODEX_HOME`, as the user's login shell
    /// sets it. `None` means `~/.codex`. A Codex Task's sandbox shows it;
    /// every other Task's hides it. A relative path, or one that holds the
    /// home directory, or one at or below startup or secret places other
    /// than Harness homes, is ignored.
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
    /// Where Muse keeps its configuration and login when the user moved it
    /// from `~/.config/muse`: `$XDG_CONFIG_HOME/muse`, as their login shell
    /// sets it. `None` means `~/.config/muse`. A Muse Task's sandbox shows
    /// it, its configuration read-only; every other Task's hides it. A
    /// relative path, or one that holds the home directory, or one at or
    /// below startup or secret places other than Muse's own, is ignored.
    pub muse_config: Option<PathBuf>,
    /// Muse's data folder of the user's own when they moved it from
    /// `~/.local/share/muse`: `$XDG_DATA_HOME/muse`, where their login shell
    /// sets the variable. `None` means `~/.local/share/muse`. A Muse Task's
    /// sandbox reads its `skills` and nothing else of it; every other Task's
    /// hides it. A relative path, or one that holds the home directory, is
    /// ignored.
    pub muse_user_data: Option<PathBuf>,
    /// The directory of the Task's own where a Muse Task keeps its data and
    /// sessions: `<daemon data>/muse/<task id>`, which the daemon hands Muse
    /// as `XDG_DATA_HOME` and makes first, at every level, since a missing
    /// one isn't shown. A Muse Task's sandbox can write it, even inside a
    /// [`Places::private`] directory, and never the folders beside it, which
    /// are other Tasks'. One with a link on its way is ignored, and any other
    /// Harness's Task ignores it.
    pub muse_data: Option<PathBuf>,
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
    /// Where the harness runs. For Claude Code, its entry in the home's
    /// `projects`, the one [`Places::transcripts`] names, is writable; the
    /// daemon makes it first, since a missing one isn't shown.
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

impl Places {
    /// Where the Task's Claude Code writes its transcript: the working
    /// directory's entry in the moved home, else in `~/.claude`.
    #[must_use]
    pub fn transcripts(&self) -> PathBuf {
        match moved(&self.home, self.claude_home.as_deref()) {
            Some(claude) => projects_entry_in(claude, &self.working_directory),
            None => claude_projects_entry(&self.home, &self.working_directory),
        }
    }

    /// Returns this Task's resolved transcript directory if its entry is not
    /// a link and stays beneath its Claude home, including before creation.
    ///
    /// # Errors
    /// Returns an I/O error when validation or ancestor lookup fails.
    pub fn checked_transcripts(&self) -> std::io::Result<PathBuf> {
        let claude = moved(&self.home, self.claude_home.as_deref())
            .map_or_else(|| self.home.join(CLAUDE_HOME), Path::to_owned);
        let current = checked_transcript(&claude, &self.transcripts())?;
        if self.session.as_deref().is_some_and(is_session_id) {
            for directory in std::iter::once(&self.scratch)
                .chain(&self.project)
                .chain(std::iter::once(&self.home))
                .chain(&self.earlier)
            {
                let entry = projects_entry_in(&claude, directory);
                checked_transcript(&claude, &entry).map_err(|error| {
                    std::io::Error::other(format!("{}: {error}", entry.display()))
                })?;
            }
        }
        Ok(current)
    }
}

/// Resolves a transcript `path` beneath `claude`, rejecting leaf links and
/// paths outside the resolved home. Missing entries retain their resolved
/// ancestors. Returns an I/O error for invalid entries or lookup failures.
pub(crate) fn checked_transcript(claude: &Path, path: &Path) -> std::io::Result<PathBuf> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_symlink() => {
            return Err(std::io::Error::other("transcript entry is a symbolic link"));
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let home = resolve_missing(claude)?;
    let real = resolve_missing(path)?;
    if real == home || !real.starts_with(&home) {
        return Err(std::io::Error::other(
            "transcript entry is outside its Claude home",
        ));
    }
    Ok(real)
}

/// Returns an absolute moved Harness home from `value` under user `home`,
/// excluding the home directory, its ancestors, startup and secret places.
/// Harness homes may overlap each other; their shared rules still apply.
pub(crate) fn moved<'a>(home: &Path, value: Option<&'a Path>) -> Option<&'a Path> {
    value.filter(|path| {
        if !path.is_absolute() || holds_home(home, path) {
            return false;
        }
        let Ok(real) = resolve_missing(path) else {
            return false;
        };
        let user_home = resolve_missing(home).unwrap_or_else(|_| home.to_owned());
        if user_home.starts_with(&real) {
            return false;
        }
        let startup = STARTUP.iter().chain(PLATFORM_STARTUP);
        let secrets = SECRETS.iter().chain(PLATFORM_SECRETS).filter(|relative| {
            let harness = match **relative {
                CODEX_HOME => Some(CODEX_HOME),
                PI_ROOT => Some(PI_HOME),
                MUSE_CONFIG => Some(MUSE_CONFIG),
                _ => None,
            };
            !harness.is_some_and(|own| {
                resolve_missing(&home.join(own)).is_ok_and(|own| real.starts_with(own))
            })
        });
        !startup.chain(secrets).any(|relative| {
            resolve_missing(&home.join(relative)).is_ok_and(|protected| real.starts_with(protected))
        })
    })
}

/// Resolves links in existing ancestors of `path`, retaining missing components.
/// Returns the resolved path, or the filesystem error for an inaccessible ancestor.
fn resolve_missing(path: &Path) -> std::io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Ok(real) => Ok(real),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_symlink()) {
                return Err(error);
            }
            let parent = path.parent().ok_or(error)?;
            let name = path
                .file_name()
                .ok_or_else(|| std::io::Error::other("missing path name"))?;
            Ok(lexical(&resolve_missing(parent)?.join(name)))
        }
        Err(error) => Err(error),
    }
}

/// Whether `path` is the home directory `home` or holds it, links resolved.
/// `false` for a path that isn't there.
pub(crate) fn holds_home(home: &Path, path: &Path) -> bool {
    let real = fs::canonicalize(home).unwrap_or_else(|_| home.to_owned());
    fs::canonicalize(path).is_ok_and(|path| real.starts_with(&path) || home.starts_with(&path))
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
    projects_entry_in(&home.join(CLAUDE_HOME), directory)
}

/// `directory`'s entry in the Claude Code home at `claude`, as
/// [`claude_projects_entry`] names it.
pub(crate) fn projects_entry_in(claude: &Path, directory: &Path) -> PathBuf {
    let directory = fs::canonicalize(directory).unwrap_or_else(|_| directory.to_owned());
    claude
        .join("projects")
        .join(claude_projects_name(&directory))
}

/// `directory` as Claude Code names its entry. It replaces each UTF-16
/// unit, so a character outside the Basic Multilingual Plane becomes two
/// dashes.
#[must_use]
pub fn claude_projects_name(directory: &Path) -> String {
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

    use super::{claude_projects_entry, claude_projects_name, is_session_id};

    #[test]
    fn everything_but_letters_and_digits_becomes_a_dash() {
        assert_eq!(
            claude_projects_name(Path::new("/tmp/cc-e2e/data/x")),
            "-tmp-cc-e2e-data-x"
        );
        assert_eq!(
            claude_projects_name(Path::new("/home/ada/My Notes_2.d/é")),
            "-home-ada-My-Notes-2-d--"
        );
        assert_eq!(claude_projects_name(Path::new("/x/🦀")), "-x---");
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
