//! Where the daemon keeps things on disk: the history, every Project's
//! directory and every Task's Scratch (ADR 0006).
//!
//! All of it lives under one data directory, `$XDG_DATA_HOME/concierge` on
//! Linux and `~/Library/Application Support/Concierge` on macOS, where the
//! daemon's socket and the sandbox settings are too:
//!
//! ```text
//! concierge.db             the history (ADR 0007)
//! accounts.json            the Accounts this Machine is signed in to, and their tokens (ADR 0097)
//! projects/<project-id>/   a Project's directory; its CLAUDE.md is the Instructions
//! memory/<project-id>/     a Project's Memory, which every Harness reads and adds to (ADR 0090)
//! skills/                  the enabled Concierge Skills, as every Harness loads them (ADR 0090)
//! scratch/<task-id>/       a Task's Scratch, with its work folder `.work/` (ADR 0057)
//! codex/<task-id>/         a sandboxed Codex Task's own databases and logs (ADR 0087)
//! pi/concierge.ts           Concierge's Pi extension, Pi Tasks' approval gate (ADR 0089)
//! models/                  the speech models the Linux UI's dictation downloads (ADR 0027)
//! ```
//!
//! Directories are named by id, so renaming a Project never moves its
//! directory or its Memory. Every one is private to the user.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use concierge_core::{
    Instructions, Project, ProjectId, SessionId, Task, TaskId, WORK_FOLDER, WorkingDirectory,
};
use ensemblr_sandbox::claude_projects_entry;
use tokio::fs::{DirBuilder, OpenOptions};

/// The history database's file name.
const DATABASE: &str = "concierge.db";

/// Every Account this Machine is signed in to, with its tokens (ADR 0097).
const ACCOUNTS: &str = "accounts.json";

/// The directory that holds every Project's directory.
const PROJECTS: &str = "projects";

/// The directory that holds every Task's Scratch.
const SCRATCH: &str = "scratch";

/// The directory that holds each Task's cache of the pictures its answers
/// link to (ADR 0132).
const MEDIA: &str = "media";

/// The directory that holds every sandboxed Codex Task's own databases
/// and logs.
const CODEX_STATE: &str = "codex";

/// The data directory's folder of Muse Code's private data folders.
const MUSE_STATE: &str = "muse";

/// The data directory's folder of the state folders agents get (ADR 0325).
const AGENT_STATE: &str = "agents";

/// The directory that holds Concierge's Pi extension (ADR 0089).
const PI: &str = "pi";

/// The directory dictation keeps its speech models in, as
/// `ensemblr-dictation` names it under the same data directory.
const MODELS: &str = "models";

/// Claude Code's state file in the home directory, `.claude.json`, and the
/// backups and locks it keeps beside it.
const CLAUDE_STATE: &str = ".claude.json";

/// The directory Claude Code keeps its settings, Memory and transcripts in.
const CLAUDE_DIRECTORY: &str = ".claude";

/// What Claude Code calls the folder of a directory's entry that holds its
/// auto-memory, where a Project's Memory was before ADR 0090; and the
/// directory under the data directory that holds every Project's Memory
/// since.
const MEMORY: &str = "memory";

/// The directory the enabled Concierge Skills are written to (ADR 0090).
const SKILLS: &str = "skills";

/// What Concierge calls its own directories under the user's config and
/// runtime directories.
const OWN_NAME: &str = "concierge";

/// The directory beside the socket that holds every sandbox's session, as
/// the daemon names it: in the data directory on macOS.
const SANDBOX_SESSIONS: &str = "sandbox";

/// The user's trash, relative to the home directory: the XDG home trash
/// on Linux, Finder's on macOS.
const HOME_TRASH: &str = if cfg!(target_os = "macos") {
    ".Trash"
} else {
    ".local/share/Trash"
};

/// The paths the daemon works with.
#[derive(Debug, Clone)]
pub(crate) struct Layout {
    data: PathBuf,
    home: PathBuf,
    /// The user's home trash, which Storage moves files to (ADR 0051).
    trash: PathBuf,
    /// Directories whose contents are written by `claude` or by Concierge
    /// itself, never by the user: a watched Folder doesn't see them change.
    own_directories: Vec<PathBuf>,
}

impl Layout {
    /// A layout under `data`, for a user whose home directory is `home`.
    /// Claude Code's directory is `$CLAUDE_CONFIG_DIR` when that is set.
    /// Concierge's config and runtime directories follow the XDG variables
    /// on Linux; on macOS they are the data directory itself.
    pub(crate) fn new(data: PathBuf, home: PathBuf) -> Self {
        Self::with_environment(
            data,
            home,
            std::env::var_os("CLAUDE_CONFIG_DIR"),
            std::env::var_os("XDG_CONFIG_HOME"),
            std::env::var_os("XDG_RUNTIME_DIR"),
        )
    }

    /// [`Layout::new`], with the three variables given rather than read.
    fn with_environment(
        data: PathBuf,
        home: PathBuf,
        claude_config: Option<OsString>,
        xdg_config: Option<OsString>,
        xdg_runtime: Option<OsString>,
    ) -> Self {
        // inotify reports paths under the directory it was asked to watch,
        // which the daemon resolves; so resolve what is compared with them.
        let home = resolved(home);
        let data = resolved(data);
        let mut own_directories = vec![
            home.join(CLAUDE_DIRECTORY),
            data.join(PROJECTS),
            data.join(SCRATCH),
            data.join(CODEX_STATE),
            data.join(MUSE_STATE),
            data.join(AGENT_STATE),
            data.join(MEDIA),
            data.join(MODELS),
            data.join(PI),
            data.join(MEMORY),
            data.join(SKILLS),
        ];
        if cfg!(target_os = "macos") {
            // The sockets and the settings are files in the data directory,
            // which `is_own` counts; the sandbox sessions are beside them.
            own_directories.push(data.join(SANDBOX_SESSIONS));
        } else {
            let config = absolute(xdg_config).unwrap_or_else(|| home.join(".config"));
            own_directories.push(config.join(OWN_NAME));
            own_directories.extend(absolute(xdg_runtime).map(|runtime| runtime.join(OWN_NAME)));
        }
        own_directories.extend(absolute(claude_config));
        Self {
            trash: home.join(HOME_TRASH),
            data,
            home,
            own_directories,
        }
    }

    /// This layout moving what Storage removes to the home trash at
    /// `trash`, `$XDG_DATA_HOME/Trash`, rather than the one in the home
    /// directory: `.local/share/Trash` on Linux, `.Trash` on macOS.
    #[must_use]
    pub(crate) fn with_trash(self, trash: Option<PathBuf>) -> Self {
        match trash {
            Some(trash) => Self { trash, ..self },
            None => self,
        }
    }

    /// This layout knowing that `claude` runs with `CLAUDE_CONFIG_DIR` set
    /// to `directory` by the login shell's environment, which the daemon's
    /// own may not have (ADR 0013): what Claude Code writes there isn't the
    /// user's change either.
    #[must_use]
    pub(crate) fn with_claude_config(mut self, directory: Option<&OsString>) -> Self {
        if let Some(directory) = absolute(directory.cloned())
            && !self.own_directories.contains(&directory)
        {
            self.own_directories.push(directory);
        }
        self
    }

    /// The data directory, which holds every Task's history and Scratch.
    pub(crate) fn data(&self) -> &Path {
        &self.data
    }

    /// The history database.
    pub(crate) fn database(&self) -> PathBuf {
        self.data.join(DATABASE)
    }

    /// Every Account this Machine is signed in to, with its tokens.
    pub(crate) fn accounts(&self) -> PathBuf {
        self.data.join(ACCOUNTS)
    }

    /// Whether the daemon or the `claude` it runs writes `path` itself, so
    /// a watched Folder must not count it as the user's change: the history
    /// database and its journals, the signed-in Account, a Project's directory, a Task's Scratch,
    /// Claude Code's own directory and state file, `$CLAUDE_CONFIG_DIR`, and
    /// Concierge's config and runtime directories, which on macOS are the
    /// files and sandbox sessions in the data directory. A Run that writes
    /// its transcript under a watched home directory would otherwise start
    /// itself again.
    pub(crate) fn is_own(&self, path: &Path) -> bool {
        let file_starts_with = |directory: &Path, prefix: &str| {
            path.parent() == Some(directory)
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(prefix))
        };
        self.own_directories
            .iter()
            .any(|directory| path.starts_with(directory))
            || file_starts_with(&self.data, DATABASE)
            || file_starts_with(&self.data, ACCOUNTS)
            || file_starts_with(&self.home, CLAUDE_STATE)
            || (cfg!(target_os = "macos") && path.parent() == Some(self.data.as_path()))
    }

    /// The user's home directory: where a Task outside any Project runs at
    /// Home and Full access.
    pub(crate) fn home(&self) -> &Path {
        &self.home
    }

    /// The directory the daemon keeps for `project`. Every Task in the
    /// Project runs `claude` there.
    pub(crate) fn project_directory(&self, project: &Project) -> PathBuf {
        self.project_directory_of(project.id())
    }

    /// The directory the daemon keeps for the Project with this id, whether
    /// this Machine has made it yet or not.
    pub(crate) fn project_directory_of(&self, project: ProjectId) -> PathBuf {
        self.data.join(PROJECTS).join(project.to_string())
    }

    /// The directory `task`'s `claude` runs in: its Scratch, its Project's
    /// directory or the home directory, as [`Task::working_directory`]
    /// says.
    pub(crate) fn working_directory(&self, task: &Task) -> PathBuf {
        match task.working_directory() {
            WorkingDirectory::Home => self.home.clone(),
            WorkingDirectory::Scratch => self.scratch(task.id()),
            WorkingDirectory::Project(project) => self.project_directory_of(project),
        }
    }

    /// Where Claude Code keeps the transcripts and Memory of sessions that
    /// run in `directory`.
    pub(crate) fn claude_entry(&self, directory: &Path) -> PathBuf {
        claude_projects_entry(&self.home, directory)
    }

    /// Where the daemon keeps the Memory of the Project with this id,
    /// whether it exists yet or not (ADR 0090). Claude Code writes there
    /// through `autoMemoryDirectory`, and Codex and Pi are told where it is.
    pub(crate) fn memory_directory(&self, project: ProjectId) -> PathBuf {
        self.data.join(MEMORY).join(project.to_string())
    }

    /// The directory that holds every Project's Memory.
    pub(crate) fn memories(&self) -> PathBuf {
        self.data.join(MEMORY)
    }

    /// Where the files of an earlier Memory wait that the import of the
    /// Project with this id has copied but not yet put in its Memory. It is
    /// there only while an import isn't finished.
    pub(crate) fn pending_memory_import(&self, project: ProjectId) -> PathBuf {
        self.memories().join(format!(".import-{project}"))
    }

    /// Where Claude Code kept the Memory of the Project whose directory is
    /// `project_directory` before ADR 0090, which the daemon imports once.
    pub(crate) fn claude_memory_directory(&self, project_directory: &Path) -> PathBuf {
        self.claude_entry(project_directory).join(MEMORY)
    }

    /// Where the enabled Concierge Skills are written, as a Claude Code
    /// plugin whose `skills` directory Codex and Pi load too (ADR 0090).
    pub(crate) fn skills(&self) -> PathBuf {
        self.data.join(SKILLS)
    }

    /// Where the pictures `task`'s answers link to are cached, whether it
    /// exists yet or not (ADR 0132).
    pub(crate) fn media_cache(&self, task: TaskId) -> PathBuf {
        self.data.join(MEDIA).join(task.to_string())
    }

    /// `task`'s Scratch, whether it exists yet or not.
    pub(crate) fn scratch(&self, task: TaskId) -> PathBuf {
        self.data.join(SCRATCH).join(task.to_string())
    }

    /// Where `task`'s Codex keeps its databases and logs below Full access,
    /// in place of those in Codex's home, whether it exists yet or not
    /// (ADR 0087).
    pub(crate) fn codex_state(&self, task: TaskId) -> PathBuf {
        self.codex_states().join(task.to_string())
    }

    /// The directory every sandboxed Codex Task's [`Layout::codex_state`]
    /// is in.
    pub(crate) fn codex_states(&self) -> PathBuf {
        self.data.join(CODEX_STATE)
    }

    /// The directory that holds every agent's state folder (ADR 0325).
    pub(crate) fn agent_states(&self) -> PathBuf {
        self.data.join(AGENT_STATE)
    }

    /// The directory that holds the state folders of `task`'s agents.
    pub(crate) fn agent_states_of(&self, task: TaskId) -> PathBuf {
        self.agent_states().join(task.to_string())
    }

    /// Where the agent of `task` that `agent` names keeps what its Harness
    /// keeps per process: Codex its databases and logs, Muse Code its data
    /// folder. No other agent and no Task uses it.
    pub(crate) fn agent_state(&self, task: TaskId, agent: SessionId) -> PathBuf {
        self.agent_states_of(task).join(agent.to_string())
    }

    /// Makes `directory`, a Harness's state folder, if it isn't there, and
    /// returns it.
    ///
    /// # Errors
    ///
    /// When it can't be made.
    pub(crate) async fn prepare_state(&self, directory: PathBuf) -> io::Result<PathBuf> {
        prepared(directory).await
    }

    /// `task`'s private Muse Code data folder, at every Access level: Muse
    /// keeps the Task's session there.
    pub(crate) fn muse_state(&self, task: TaskId) -> PathBuf {
        self.muse_states().join(task.to_string())
    }

    /// The folder that holds every [`Layout::muse_state`].
    pub(crate) fn muse_states(&self) -> PathBuf {
        self.data.join(MUSE_STATE)
    }

    /// Makes `task`'s [`Layout::muse_state`] if it isn't there, and returns
    /// it.
    pub(crate) async fn prepare_muse_state(&self, task: TaskId) -> io::Result<PathBuf> {
        prepared(self.muse_state(task)).await
    }

    /// Where Concierge's Pi extension is written, which every Pi Task
    /// loads with `-e` (ADR 0089).
    pub(crate) fn pi_extension(&self) -> PathBuf {
        self.data.join(PI).join(ensemblr_pi::EXTENSION_FILE)
    }

    /// Writes Concierge's Pi extension at [`Layout::pi_extension`], as
    /// [`ensemblr_pi::install_extension`] does, and returns its path.
    pub(crate) async fn prepare_pi_extension(&self) -> io::Result<PathBuf> {
        ensemblr_pi::install_extension(&self.data.join(PI)).await
    }

    /// The directory every Project's directory is in.
    pub(crate) fn projects(&self) -> PathBuf {
        self.data.join(PROJECTS)
    }

    /// The directory every Task's Scratch is in.
    pub(crate) fn scratches(&self) -> PathBuf {
        self.data.join(SCRATCH)
    }

    /// The directory dictation keeps its speech models in.
    pub(crate) fn models(&self) -> PathBuf {
        self.data.join(MODELS)
    }

    /// Where Claude Code keeps every session's transcript, by the directory
    /// it ran in: `~/.claude/projects`, as the sandbox shows it.
    pub(crate) fn claude_projects(&self) -> PathBuf {
        self.home.join(CLAUDE_DIRECTORY).join("projects")
    }

    /// The user's home trash (ADR 0051).
    pub(crate) fn trash(&self) -> &Path {
        &self.trash
    }

    /// Makes `project`'s directory if it isn't there, and returns it.
    pub(crate) async fn prepare_project(&self, project: &Project) -> io::Result<PathBuf> {
        prepared(self.project_directory(project)).await
    }

    /// The work folder in `task`'s Scratch, whether it exists yet or not:
    /// where Claude keeps the files only it needs (ADR 0057).
    pub(crate) fn work_folder(&self, task: TaskId) -> PathBuf {
        self.scratch(task).join(WORK_FOLDER)
    }

    /// Makes `task`'s Scratch and its work folder if they aren't there, and
    /// returns the Scratch. A work folder that can't be made, because the
    /// Task put a file of that name there, leaves the Task to run without
    /// one.
    pub(crate) async fn prepare_scratch(&self, task: TaskId) -> io::Result<PathBuf> {
        let scratch = prepared(self.scratch(task)).await?;
        if let Err(error) = private_directory(&self.work_folder(task)).await {
            tracing::warn!(%task, %error, "couldn't make the Scratch's work folder");
        }
        Ok(scratch)
    }

    /// Makes `project`'s Instructions file, empty, if it isn't there, and
    /// returns it. Whatever it already says stays. Only a new file is made, so
    /// a link a Task left there is never written through.
    ///
    /// # Errors
    ///
    /// When the Project's directory or the file can't be made.
    pub(crate) async fn prepare_instructions(&self, project: &Project) -> io::Result<PathBuf> {
        let file = self
            .prepare_project(project)
            .await?
            .join(Instructions::FILE_NAME);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .await
        {
            Err(error) if error.kind() != io::ErrorKind::AlreadyExists => Err(error),
            _ => Ok(file),
        }
    }
}

/// Makes `directory` and any parent it lacks, readable by the user alone.
async fn private_directory(directory: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
        .await
}

/// Fails when `directory`, one the daemon makes for a Task, is a link: a
/// Task that could write around it put the link there, so nothing may be
/// written through it or shown where it leads.
pub(crate) fn refuse_link(directory: &Path) -> io::Result<()> {
    if std::fs::symlink_metadata(directory).is_ok_and(|metadata| metadata.is_symlink()) {
        return Err(io::Error::other(format!(
            "{} is a link where Concierge made a folder. Delete the link, then send the \
             message again.",
            directory.display()
        )));
    }
    Ok(())
}

/// [`private_directory`], then `directory` itself, unless it is a link
/// ([`refuse_link`]).
async fn prepared(directory: PathBuf) -> io::Result<PathBuf> {
    refuse_link(&directory)?;
    private_directory(&directory).await?;
    Ok(directory)
}

/// `path` with its symlinks resolved, as far as it exists: a directory not
/// made yet keeps the rest of its path under its resolved parent.
fn resolved(path: PathBuf) -> PathBuf {
    if let Ok(real) = std::fs::canonicalize(&path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if parent != path => resolved(parent.to_owned()).join(name),
        _ => path,
    }
}

/// `value` as a resolved path, when it is an absolute one.
fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(resolved)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use concierge_core::{Name, Project, ProjectId, TaskId};
    use uuid::Uuid;

    use super::Layout;

    fn layout(data: &std::path::Path) -> Layout {
        Layout::new(data.to_owned(), "/home/ada".into())
    }

    fn environment(claude: Option<&str>, config: Option<&str>, runtime: Option<&str>) -> Layout {
        Layout::with_environment(
            "/data".into(),
            "/home/ada".into(),
            claude.map(Into::into),
            config.map(Into::into),
            runtime.map(Into::into),
        )
    }

    fn project() -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(7)),
            Name::new("Taxes").unwrap(),
        )
    }

    #[test]
    fn everything_lives_under_the_data_directory_named_by_id() {
        let layout = layout("/data".as_ref());
        let task = TaskId::from_uuid(Uuid::from_u128(9));

        assert_eq!(
            layout.database(),
            std::path::Path::new("/data/concierge.db")
        );
        assert_eq!(
            layout.project_directory(&project()),
            std::path::Path::new("/data/projects").join(project().id().to_string())
        );
        assert_eq!(
            layout.scratch(task),
            std::path::Path::new("/data/scratch").join(task.to_string())
        );
        assert_eq!(
            layout.codex_state(task),
            std::path::Path::new("/data/codex").join(task.to_string())
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn what_the_daemon_and_claude_write_is_its_own() {
        let layout = environment(Some("/opt/claude-config"), None, Some("/run/user/1000"));

        for own in [
            "/data/concierge.db",
            "/data/concierge.db-wal",
            "/data/projects/p/CLAUDE.md",
            "/data/scratch/t/out.txt",
            "/data/codex/t/state_5.sqlite",
            "/data/muse/t/sessions/s.db",
            "/data/agents/t/a/state_5.sqlite",
            "/data/media/t/picture.png",
            "/data/models/speech.bin",
            "/data/pi/concierge.ts",
            "/home/ada/.claude/projects/x/session.jsonl",
            "/home/ada/.claude/settings.json",
            "/home/ada/.claude.json",
            "/home/ada/.claude.json.backup.1",
            "/home/ada/.config/concierge/config.toml",
            "/opt/claude-config/history.jsonl",
            "/run/user/1000/concierge/daemon.sock",
        ] {
            assert!(layout.is_own(own.as_ref()), "{own}");
        }
        for theirs in [
            "/home/ada/notes.txt",
            "/home/ada/.claudette/x",
            "/home/ada/.config/other/x",
            "/home/ada/sub/.claude.json",
            "/data/notes.txt",
            "/run/user/1000/other/x",
        ] {
            assert!(!layout.is_own(theirs.as_ref()), "{theirs}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn on_macos_the_files_and_sandbox_sessions_in_the_data_directory_are_the_daemons_own() {
        // `/home` resolves elsewhere on macOS; `/Users/ada` stays.
        let layout = Layout::with_environment(
            "/data".into(),
            "/Users/ada".into(),
            Some("/opt/claude-config".into()),
            Some("/srv/config".into()),
            None,
        );

        for own in [
            "/data/concierge.db-wal",
            "/data/daemon.sock",
            "/data/sandbox.json",
            "/data/sandbox/session/proxy.sock",
            "/data/scratch/t/out.txt",
            "/data/codex/t/state_5.sqlite",
            "/data/muse/t/sessions/s.db",
            "/data/agents/t/a/state_5.sqlite",
            "/data/media/t/picture.png",
            "/data/models/speech.bin",
            "/data/pi/concierge.ts",
            "/Users/ada/.claude/settings.json",
            "/Users/ada/.claude.json",
            "/opt/claude-config/history.jsonl",
        ] {
            assert!(layout.is_own(own.as_ref()), "{own}");
        }
        for theirs in [
            "/Users/ada/notes.txt",
            "/Users/ada/.config/concierge/x",
            "/srv/config/concierge/x",
            "/Users/ada/sub/.claude.json",
            "/data/folders/inbox/receipt.pdf",
        ] {
            assert!(!layout.is_own(theirs.as_ref()), "{theirs}");
        }
    }

    #[test]
    fn the_login_shells_claude_config_directory_is_claudes_own_too() {
        let login = std::ffi::OsString::from("/srv/ada/claude");
        let layout = environment(None, None, None).with_claude_config(Some(&login));

        assert!(layout.is_own("/srv/ada/claude/projects/x/session.jsonl".as_ref()));
        assert!(!environment(None, None, None).is_own("/srv/ada/claude/x".as_ref()));
        let relative = std::ffi::OsString::from("claude");
        let unchanged = environment(None, None, None).with_claude_config(Some(&relative));
        assert!(!unchanged.is_own("claude/x".as_ref()));
    }

    #[test]
    fn a_data_directory_behind_a_symlink_is_compared_resolved() {
        let directory = tempfile::tempdir().unwrap();
        let real = fs::canonicalize(directory.path()).unwrap().join("real");
        fs::create_dir(&real).unwrap();
        let link = directory.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        // The data directory doesn't have to exist yet below the link.
        let layout =
            Layout::with_environment(link.join("concierge"), "/home/ada".into(), None, None, None);

        assert!(layout.is_own(&real.join("concierge/scratch/t/out.txt")));
        assert!(layout.is_own(&real.join("concierge/concierge.db-wal")));
        assert!(!layout.is_own(&real.join("notes.txt")));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_config_directory_follows_xdg_config_home_when_it_is_absolute() {
        let moved = environment(None, Some("/etc/ada"), None);
        let relative = environment(None, Some("elsewhere"), None);

        assert!(moved.is_own("/etc/ada/concierge/x".as_ref()));
        assert!(!moved.is_own("/home/ada/.config/concierge/x".as_ref()));
        assert!(relative.is_own("/home/ada/.config/concierge/x".as_ref()));
    }

    #[test]
    fn the_trash_is_in_the_home_directory_unless_given() {
        let layout = layout("/data".as_ref());
        let moved = layout.clone().with_trash(Some("/srv/ada/Trash".into()));

        let home_trash = if cfg!(target_os = "macos") {
            ".Trash"
        } else {
            ".local/share/Trash"
        };
        assert_eq!(layout.trash(), layout.home().join(home_trash));
        assert_eq!(moved.trash(), std::path::Path::new("/srv/ada/Trash"));
        assert_eq!(
            layout.claude_projects(),
            layout.home().join(".claude/projects")
        );
        assert_eq!(layout.models(), std::path::Path::new("/data/models"));
    }

    #[tokio::test]
    async fn preparing_makes_private_directories_and_keeps_the_instructions() {
        let data = tempfile::tempdir().unwrap();
        let layout = layout(data.path());
        let task = TaskId::from_uuid(Uuid::from_u128(9));

        let scratch = layout.prepare_scratch(task).await.unwrap();
        let instructions = layout.prepare_instructions(&project()).await.unwrap();
        fs::write(&instructions, "Answer in German.").unwrap();
        let again = layout.prepare_instructions(&project()).await.unwrap();

        let work = scratch.join(".work");
        assert_eq!(layout.work_folder(task), work);
        for directory in [
            scratch.as_path(),
            work.as_path(),
            instructions.parent().unwrap(),
        ] {
            let mode = fs::metadata(directory).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", directory.display());
        }
        assert_eq!(again, instructions);
        assert_eq!(fs::read_to_string(&again).unwrap(), "Answer in German.");
    }

    #[tokio::test]
    async fn a_link_left_where_the_instructions_go_is_not_written_through() {
        let data = tempfile::tempdir().unwrap();
        let layout = layout(data.path());
        let directory = layout.prepare_project(&project()).await.unwrap();
        let outside = data.path().join("outside");
        std::os::unix::fs::symlink(&outside, directory.join("CLAUDE.md")).unwrap();

        layout.prepare_instructions(&project()).await.unwrap();

        assert!(!outside.exists());
    }

    #[tokio::test]
    async fn a_file_where_the_work_folder_goes_doesnt_stop_the_scratch() {
        let data = tempfile::tempdir().unwrap();
        let layout = layout(data.path());
        let task = TaskId::from_uuid(Uuid::from_u128(9));
        fs::create_dir_all(layout.scratch(task)).unwrap();
        fs::write(layout.work_folder(task), "not a folder").unwrap();

        let scratch = layout.prepare_scratch(task).await.unwrap();

        assert_eq!(scratch, layout.scratch(task));
        assert!(layout.work_folder(task).is_file());
    }
}
