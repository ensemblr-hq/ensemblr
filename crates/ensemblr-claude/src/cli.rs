//! The user's `claude` binary and what it says about itself.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use ensemblr_harness::{
    ChildRun, CliError, CliVersion, LineSink, LocateError, Located, LoginStatus, Wrapper,
    apply_environment, find_quickly, locate_program, probe,
};
use tokio::process::Command;
use tokio::sync::OnceCell;

use crate::auth::{AuthStatus, parse_auth_status};
use crate::sign_in::{SignIn, SignInMethod};
use crate::version::TESTED_VERSIONS;

/// The binary's name.
const PROGRAM: &str = "claude";

/// The user's own `claude` CLI and the environment its processes run with.
///
/// The environment matters as much as the binary. The MCP servers and hooks
/// Claude Code starts look up `node`, `uvx` and the rest on the `PATH`; an
/// API key, a cloud provider's credentials or a proxy often live only in the
/// user's shell startup files; and a daemon started by systemd or launchd
/// has none of it. So the processes get the login shell's whole environment
/// on top of the daemon's own.
///
/// The variables can be secrets, so `Debug` prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Cli {
    program: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Cli {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Cli")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

impl Cli {
    /// Finds `claude` the way the user's login shell would.
    ///
    /// Asks the login shell for its environment and searches its `PATH`,
    /// then this process's own `PATH`, then the places Claude Code's
    /// installers and Nix put it. Its processes get the login shell's whole
    /// environment, layered over this process's own. When the shell won't
    /// give the environment, they get its `PATH` alone.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when none of those has an executable
    /// `claude`.
    pub async fn locate() -> Result<Self, LocateError> {
        let Located {
            program,
            environment,
        } = locate_program(PROGRAM).await?;
        Ok(Self::with_environment(program, environment))
    }

    /// Where `claude` is, looking only at this process's `PATH` and where
    /// the installers put it. Unlike [`Cli::locate`] it starts no login
    /// shell, so it is cheap enough to repeat every few seconds, and it
    /// misses a `claude` that only the login shell's `PATH` has.
    pub async fn find_without_login_shell() -> Option<PathBuf> {
        find_quickly(PROGRAM).await
    }

    /// A `claude` at a known path, run with this process's own environment.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            environment: Vec::new(),
        }
    }

    /// A `claude` run with `environment` on top of this process's own.
    pub(crate) const fn with_environment(
        program: PathBuf,
        environment: Vec<(OsString, OsString)>,
    ) -> Self {
        Self {
            program,
            environment,
        }
    }

    /// The binary.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The `PATH` its processes get, or `None` for this process's own. The
    /// rest of the login shell's environment isn't exposed: it can hold
    /// secrets.
    #[must_use]
    pub fn path(&self) -> Option<&OsString> {
        self.environment
            .iter()
            .find_map(|(name, value)| (name == "PATH").then_some(value))
    }

    /// The `CLAUDE_CONFIG_DIR` the login shell gives its processes, where
    /// Claude Code then keeps its settings and transcripts, or `None` when
    /// the shell sets none.
    #[must_use]
    pub fn config_directory(&self) -> Option<&OsString> {
        self.environment
            .iter()
            .find_map(|(name, value)| (name == "CLAUDE_CONFIG_DIR").then_some(value))
    }

    /// A command that runs the binary with the right environment, without
    /// the AppImage runtime's variables.
    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.envs(self.environment.iter().map(|(name, value)| (name, value)));
        ensemblr_base::appimage::scrub(command.as_std_mut());
        command
    }

    /// A command that runs the binary through `wrapper`, when there is one,
    /// with the right environment, without the AppImage runtime's
    /// variables, and the wrapper's variables on top. Arguments added to it
    /// go to `claude`.
    pub(crate) fn command_through(&self, wrapper: Option<&Wrapper>) -> Command {
        let Some(wrapper) = wrapper else {
            return self.command();
        };
        let mut command = Command::new(&wrapper.program);
        command
            .args(&wrapper.arguments)
            .arg(&self.program)
            .envs(self.environment.iter().map(|(name, value)| (name, value)));
        ensemblr_base::appimage::scrub(command.as_std_mut());
        command.envs(
            wrapper
                .environment
                .iter()
                .map(|(name, value)| (name, value)),
        );
        command
    }

    /// The version `claude --version` reports, cached for the current binary.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something that isn't a version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let Some(identity) = BinaryIdentity::of(&self.program).await else {
            return self.probe_version().await;
        };
        identity
            .version_cell()
            .get_or_try_init(|| self.probe_version())
            .await
            .copied()
    }

    /// Runs the version probe and parses its stdout.
    async fn probe_version(&self) -> Result<CliVersion, CliError> {
        let output = self.probe(&["--version"]).await?;
        let text = String::from_utf8_lossy(&output.stdout);
        text.parse().map_err(|_| self.unexpected(&output))
    }

    /// The version, with a warning in the log when it's outside
    /// [`TESTED_VERSIONS`]. The daemon calls this once at startup.
    ///
    /// # Errors
    ///
    /// The same as [`Cli::version`].
    pub async fn check_version(&self) -> Result<CliVersion, CliError> {
        ensemblr_harness::check_version(self.version(), &TESTED_VERSIONS, "Claude Code").await
    }

    /// Whether the user is logged in, from `claude auth status --json`.
    ///
    /// # Errors
    ///
    /// The same as [`Cli::auth_status`].
    pub async fn login_status(&self) -> Result<LoginStatus, CliError> {
        self.auth_status().await.map(|status| status.login())
    }

    /// [`Cli::login_status`] asked as a Session's launch runs: in
    /// `directory`, with `environment` applied last, so a Workspace's own
    /// `CLAUDE_CONFIG_DIR` (a relative one included) or key is the login
    /// asked about.
    ///
    /// # Errors
    ///
    /// The same as [`Cli::auth_status`].
    pub async fn login_status_with(
        &self,
        environment: &[(OsString, Option<OsString>)],
        directory: &Path,
    ) -> Result<LoginStatus, CliError> {
        self.auth_status_in(environment, Some(directory))
            .await
            .map(|status| status.login())
    }

    /// Whether the user is logged in, and as whom, from
    /// `claude auth status --json`.
    ///
    /// Claude Code checks its own credentials and reports only the
    /// outcome; Concierge never reads them (ADR 0001).
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something this crate can't read.
    pub async fn auth_status(&self) -> Result<AuthStatus, CliError> {
        self.auth_status_in(&[], None).await
    }

    /// The one `claude auth status --json` both checks run, with
    /// `environment` applied last and in `directory` when there is one.
    async fn auth_status_in(
        &self,
        environment: &[(OsString, Option<OsString>)],
        directory: Option<&Path>,
    ) -> Result<AuthStatus, CliError> {
        let mut command = self.command();
        command.args(["auth", "status", "--json"]);
        apply_environment(&mut command, environment);
        if let Some(directory) = directory {
            command.current_dir(directory);
        }
        let output = probe(command, &self.program).await?;
        parse_auth_status(&output.stdout).ok_or_else(|| self.unexpected(&output))
    }

    /// Starts `claude auth login` for `method`. Claude Code opens the
    /// browser for the user to sign in, and keeps the credentials itself
    /// (ADR 0050). Call it inside the runtime.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] when the binary can't be started.
    pub fn sign_in(&self, method: SignInMethod) -> Result<SignIn, CliError> {
        self.sign_in_run(method, None).map(SignIn::new)
    }

    /// As [`Cli::sign_in`], as the [`ChildRun`] an Install returns too, with
    /// `on_line` hearing each line it prints. [`sign_in_end`] says in words
    /// how it ended.
    ///
    /// [`sign_in_end`]: crate::sign_in_end
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] when the binary can't be started.
    pub fn sign_in_run(
        &self,
        method: SignInMethod,
        on_line: Option<LineSink>,
    ) -> Result<ChildRun, CliError> {
        self.sign_in_run_for(method, SignIn::timeout(), on_line)
    }

    /// [`Cli::sign_in_run`] waiting `limit` for the user instead of the
    /// usual 15 minutes, for a caller that sets its own.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] when the binary can't be started.
    pub fn sign_in_run_for(
        &self,
        method: SignInMethod,
        limit: std::time::Duration,
        on_line: Option<LineSink>,
    ) -> Result<ChildRun, CliError> {
        let mut command = self.sign_in_command(method);
        SignIn::start(&mut command, limit, on_line).map_err(|source| CliError::Run {
            program: self.program.clone(),
            source,
        })
    }

    /// `claude auth login` for `method`, not yet started.
    pub(crate) fn sign_in_command(&self, method: SignInMethod) -> Command {
        let mut command = self.command();
        command.args(["auth", "login", method.flag()]);
        command
    }

    /// Whether this `claude` can drive the user's browser (`--chrome`),
    /// from its `--help`. Browser control needs it (ADR 0022).
    ///
    /// The answer is kept for as long as the binary stays the same, so
    /// asking again doesn't start `claude` again. An update changes the
    /// binary the path leads to (its file, or the versioned file a symlink
    /// points at), which asks again.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run or takes too long.
    pub async fn supports_chrome(&self) -> Result<bool, CliError> {
        self.optional_flags().await.map(|flags| flags.chrome)
    }

    /// Which of the flags a session starts with when it can this `claude`
    /// has, from its `--help`, kept as [`Cli::supports_chrome`] keeps it.
    pub(crate) async fn optional_flags(&self) -> Result<OptionalFlags, CliError> {
        let identity = BinaryIdentity::of(&self.program).await;
        if let Some(known) = identity.as_ref().and_then(BinaryIdentity::known_flags) {
            return Ok(known);
        }
        let output = self.probe(&["--help"]).await?;
        let flags = OptionalFlags::from_help(&String::from_utf8_lossy(&output.stdout));
        if let Some(identity) = identity {
            identity.remember_flags(flags);
        }
        Ok(flags)
    }

    /// Which build of the binary this is now, or `None` when it can't be
    /// read. Two builds are equal when nothing about the file changed, so a
    /// process started from the first is out of date once this is no
    /// longer equal to what it was when the process started.
    pub async fn build(&self) -> Option<Build> {
        BinaryIdentity::of(&self.program).await.map(Build)
    }

    async fn probe(&self, arguments: &[&str]) -> Result<Output, CliError> {
        let mut command = self.command();
        command.args(arguments);
        probe(command, &self.program).await
    }

    fn unexpected(&self, output: &Output) -> CliError {
        CliError::unexpected(&self.program, output)
    }
}

/// Which build of the `claude` binary a [`Cli`] runs, as [`Cli::build`]
/// reads it: where it really is, and its size and modification time, which
/// an update changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Build(BinaryIdentity);

/// Which build of a `claude` binary this is: where it really is, and its
/// size and modification time, which an update changes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BinaryIdentity {
    path: PathBuf,
    modified: SystemTime,
    length: u64,
}

/// What `--help` said of each binary, by [`BinaryIdentity`].
static HELP_FLAGS: OnceLock<Mutex<HashMap<BinaryIdentity, OptionalFlags>>> = OnceLock::new();

/// Version probes shared by concurrent opens of the same binary.
static VERSIONS: OnceLock<Mutex<HashMap<BinaryIdentity, Arc<OnceCell<CliVersion>>>>> =
    OnceLock::new();

/// The flags a session starts with only when its `claude` has them, as its
/// `--help` lists them. A `claude` refuses to start with a flag it doesn't
/// know.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct OptionalFlags {
    /// `--chrome` and `--no-chrome`, for Browser control (ADR 0022).
    pub(crate) chrome: bool,
    /// `--forward-subagent-text`, which sends what a Subagent writes along
    /// with its tool calls.
    pub(crate) forward_subagent_text: bool,
}

impl OptionalFlags {
    /// The flags `help`, the output of `claude --help`, lists.
    fn from_help(help: &str) -> Self {
        Self {
            chrome: help_lists(help, "--chrome"),
            forward_subagent_text: help_lists(help, "--forward-subagent-text"),
        }
    }
}

impl BinaryIdentity {
    /// The identity of the binary at `program`, or `None` when it can't be
    /// read, in which case nothing about it is kept.
    async fn of(program: &Path) -> Option<Self> {
        let path = tokio::fs::canonicalize(program).await.ok()?;
        let metadata = tokio::fs::metadata(&path).await.ok()?;
        Some(Self {
            modified: metadata.modified().ok()?,
            length: metadata.len(),
            path,
        })
    }

    /// Returns this binary's shared version probe, evicting earlier builds of its path.
    fn version_cell(self) -> Arc<OnceCell<CliVersion>> {
        let mut versions = VERSIONS
            .get_or_init(Mutex::default)
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(version) = versions.get(&self) {
            return Arc::clone(version);
        }
        versions.retain(|identity, _| identity.path != self.path);
        let version = Arc::new(OnceCell::new());
        versions.insert(self, Arc::clone(&version));
        version
    }

    fn known_flags(&self) -> Option<OptionalFlags> {
        help_flags()
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(self)
            .copied()
    }

    fn remember_flags(self, flags: OptionalFlags) {
        let mut known = help_flags().lock().unwrap_or_else(PoisonError::into_inner);
        // An update leaves the old build's entry behind; one per path is
        // enough.
        known.retain(|identity, _| identity.path != self.path);
        known.insert(self, flags);
    }
}

fn help_flags() -> &'static Mutex<HashMap<BinaryIdentity, OptionalFlags>> {
    HELP_FLAGS.get_or_init(Mutex::default)
}

/// Whether `claude --help` lists `flag`, and not just a longer flag that
/// starts with it.
fn help_lists(help: &str, flag: &str) -> bool {
    help.lines().any(|line| {
        line.trim_start().strip_prefix(flag).is_some_and(|rest| {
            !rest.starts_with(|next: char| next == '-' || next.is_alphanumeric())
        })
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use ensemblr_harness::Wrapper;

    use super::{Cli, OptionalFlags};

    fn cli_with(variables: &[(&str, &str)]) -> Cli {
        let environment = variables
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect();
        Cli::with_environment(PathBuf::from("/usr/bin/claude"), environment)
    }

    #[test]
    fn the_help_text_says_whether_chrome_is_supported() {
        let with = "  --bare   Minimal mode\n  --chrome                 Enable Claude in Chrome\n";
        let without =
            "  --bare   Minimal mode\n  --no-chrome-ish   not it\n  --chrome-ish  nor this\n";

        assert!(OptionalFlags::from_help(with).chrome);
        assert!(!OptionalFlags::from_help(without).chrome);
    }

    #[test]
    fn the_help_text_says_whether_subagent_text_can_be_forwarded() {
        let with = "  --chrome   Enable Claude in Chrome\n  --forward-subagent-text               Forward subagent text\n";
        let without = "  --chrome   Enable Claude in Chrome\n  --fork-session   not it\n";

        assert_eq!(
            OptionalFlags::from_help(with),
            OptionalFlags {
                chrome: true,
                forward_subagent_text: true,
            }
        );
        assert!(!OptionalFlags::from_help(without).forward_subagent_text);
    }

    /// A `claude` that counts how often `--help` runs in `directory/helps`.
    fn counting_claude(directory: &std::path::Path, help: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;

        let program = directory.join("claude");
        let script = format!(
            "#!/bin/sh\necho x >> '{}'\nprintf '%s\\n' '{help}'\n",
            directory.join("helps").display()
        );
        std::fs::write(&program, script).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        program
    }

    fn helps(directory: &std::path::Path) -> usize {
        std::fs::read_to_string(directory.join("helps")).map_or(0, |helps| helps.lines().count())
    }

    #[tokio::test]
    async fn whether_chrome_is_supported_is_asked_once_until_the_binary_changes() {
        let directory = tempfile::tempdir().unwrap();
        let program = counting_claude(directory.path(), "  --chrome   Claude in Chrome");
        let cli = Cli::at(&program);

        let first = cli.supports_chrome().await.unwrap();
        let second = cli.supports_chrome().await.unwrap();
        let again = Cli::at(&program).supports_chrome().await.unwrap();

        assert!(first && second && again);
        assert_eq!(helps(directory.path()), 1);

        // An update replaces the binary: a different build, a new question.
        counting_claude(
            directory.path(),
            "  --bare   Minimal mode, no chrome flag here",
        );
        let updated = cli.supports_chrome().await.unwrap();

        assert!(!updated);
        assert_eq!(helps(directory.path()), 2);
    }

    /// Concurrent opens share one version probe, and replacing the binary invalidates it.
    #[tokio::test]
    async fn the_version_is_cached_until_the_binary_changes() {
        let directory = tempfile::tempdir().unwrap();
        let program = counting_claude(directory.path(), "2.1.332");
        let cli = Cli::at(&program);
        let (first, second) = tokio::join!(cli.version(), cli.version());
        assert_eq!(first.unwrap().patch, 332);
        assert_eq!(second.unwrap().patch, 332);
        assert_eq!(helps(directory.path()), 1);

        counting_claude(directory.path(), "2.1.333 (Claude Code)");
        assert_eq!(cli.version().await.unwrap().patch, 333);
        assert_eq!(helps(directory.path()), 2);
    }

    #[tokio::test]
    async fn the_build_changes_when_the_binary_is_replaced_and_is_unknown_when_missing() {
        let directory = tempfile::tempdir().unwrap();
        let program = counting_claude(directory.path(), "  --chrome   Claude in Chrome");
        let cli = Cli::at(&program);

        let before = cli.build().await;
        let unchanged = cli.build().await;
        counting_claude(
            directory.path(),
            "  --bare   a longer help text, a new build",
        );
        let after = cli.build().await;

        assert!(before.is_some());
        assert_eq!(before, unchanged);
        assert_ne!(before, after);
        assert_eq!(Cli::at(directory.path().join("nope")).build().await, None);
    }

    #[test]
    fn the_command_carries_the_environment_over_this_processs_own() {
        let cli = cli_with(&[("ANTHROPIC_API_KEY", "sk-secret"), ("PATH", "/a/bin")]);

        let command = cli.command();
        let envs: Vec<_> = command
            .as_std()
            .get_envs()
            .filter(|(_, value)| value.is_some())
            .collect();

        assert_eq!(envs.len(), 2);
        assert!(envs.contains(&("ANTHROPIC_API_KEY".as_ref(), Some("sk-secret".as_ref()))));
        assert!(envs.contains(&("PATH".as_ref(), Some("/a/bin".as_ref()))));
        assert_eq!(cli.path().map(OsString::as_os_str), Some("/a/bin".as_ref()));
    }

    #[test]
    fn a_wrapper_runs_first_and_its_variables_win() {
        let cli = cli_with(&[("PATH", "/a/bin"), ("HTTPS_PROXY", "http://corp:8080")]);
        let wrapper = Wrapper {
            program: PathBuf::from("/usr/bin/bwrap"),
            arguments: vec![OsString::from("--unshare-net"), OsString::from("--")],
            environment: vec![(
                OsString::from("HTTPS_PROXY"),
                OsString::from("http://127.0.0.1:3128"),
            )],
        };

        let command = cli.command_through(Some(&wrapper));
        let std = command.as_std();
        let arguments: Vec<_> = std.get_args().collect();
        let proxy = std
            .get_envs()
            .filter(|(name, _)| *name == "HTTPS_PROXY")
            .last()
            .and_then(|(_, value)| value);

        assert_eq!(std.get_program(), "/usr/bin/bwrap");
        assert_eq!(arguments, ["--unshare-net", "--", "/usr/bin/claude"]);
        assert_eq!(proxy, Some("http://127.0.0.1:3128".as_ref()));
    }

    #[test]
    fn without_a_wrapper_the_binary_runs_directly() {
        let cli = cli_with(&[]);

        assert_eq!(
            cli.command_through(None).as_std().get_program(),
            "/usr/bin/claude"
        );
    }

    #[test]
    fn a_cli_at_a_known_path_adds_nothing_to_the_environment() {
        let cli = Cli::at("/usr/bin/claude");

        let command = cli.command();
        assert!(
            command
                .as_std()
                .get_envs()
                .all(|(_, value)| value.is_none())
        );
        assert_eq!(cli.path(), None);
    }

    #[test]
    fn claude_never_gets_the_appimage_runtimes_variables_wrapped_or_not() {
        let cli = cli_with(&[("APPIMAGE", "/a/C.AppImage"), ("APPDIR", "/tmp/.mount_x")]);
        let wrapper = Wrapper {
            program: PathBuf::from("/usr/bin/bwrap"),
            arguments: Vec::new(),
            environment: Vec::new(),
        };

        for command in [cli.command(), cli.command_through(Some(&wrapper))] {
            let envs: Vec<_> = command.as_std().get_envs().collect();
            for name in ensemblr_base::appimage::LEAKED {
                assert!(envs.contains(&(name.as_ref(), None)), "{name}");
            }
        }
    }

    #[test]
    fn debug_output_names_the_variables_and_never_their_values() {
        let cli = cli_with(&[("ANTHROPIC_API_KEY", "sk-secret")]);

        let printed = format!("{cli:?}");

        assert!(printed.contains("ANTHROPIC_API_KEY"));
        assert!(!printed.contains("sk-secret"));
    }
}
