//! The user's `codex` binary and what it says about itself.

use std::ffi::OsString;
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use ensemblr_harness::{
    ChildRun, CliError, CliVersion, LineSink, LocateError, Located, LoginStatus, RunOptions,
    Wrapper, apply_environment, ask, wrapped_command,
};
use tokio::process::Command;

/// How long a sign-in waits for the user to finish in the browser, as
/// Claude Code's does.
pub const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(15);

/// The binary's name.
const PROGRAM: &str = "codex";

/// The shell Codex runs hooks with when the account's is none it knows.
const FALLBACK_SHELL: &str = if cfg!(target_os = "macos") {
    "/bin/zsh"
} else {
    "bash"
};

/// Of the `account`'s shell, the one Codex runs hooks with.
fn shell_for(account: Option<PathBuf>) -> PathBuf {
    account
        .filter(|shell| {
            let name = shell.file_stem().and_then(std::ffi::OsStr::to_str);
            matches!(name, Some("zsh" | "bash" | "sh")) && shell.is_file()
        })
        .unwrap_or_else(|| PathBuf::from(FALLBACK_SHELL))
}

/// The oldest Codex release both apps support: the first whose `hooks/list`
/// reports a thread's own hooks, which Ensemblr's gate needs (ADR 0224).
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(0, 166, 0);

/// The releases app-server was checked against: codex-cli 0.166 through
/// 0.180. Move it when the fixtures and the live smoke test move to a newer Codex.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(0, 180, u32::MAX);

/// The user's own `codex` CLI and the environment its processes run with:
/// the login shell's, as for `claude` (see `ensemblr-claude`'s `Cli`).
///
/// The variables can be secrets, so `Debug` prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Codex {
    program: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Codex {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Codex")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

impl Codex {
    /// Finds `codex` the way the user's login shell would, as
    /// `ensemblr-claude`'s `Cli::locate` finds `claude`.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when no directory searched has an
    /// executable `codex`.
    pub async fn locate() -> Result<Self, LocateError> {
        let Located {
            program,
            environment,
        } = ensemblr_harness::locate_program(PROGRAM).await?;
        Ok(Self {
            program,
            environment,
        })
    }

    /// A `codex` at a known path, run with this process's own environment.
    #[must_use]
    pub fn at(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            environment: Vec::new(),
        }
    }

    /// The binary.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The `CODEX_HOME` the login shell gives its processes, where Codex
    /// keeps its settings, sign-in and threads, or `None` when the shell
    /// sets none and Codex uses `~/.codex`.
    #[must_use]
    pub fn home_directory(&self) -> Option<&OsString> {
        self.environment
            .iter()
            .find_map(|(name, value)| (name == "CODEX_HOME").then_some(value))
    }

    /// A command that runs the binary through `wrapper`, when there is one,
    /// with the right environment, without the AppImage runtime's
    /// variables, and the wrapper's variables on top. Arguments added to it
    /// go to `codex`.
    pub(crate) fn command_through(&self, wrapper: Option<&Wrapper>) -> Command {
        wrapped_command(&self.program, &self.environment, wrapper, &[])
    }

    /// The shell Codex runs a hook with, as a command through `wrapper` with
    /// the environment Codex's own process gets, `overrides` included. Codex
    /// takes the account's shell when it is zsh, bash or sh, and else the
    /// platform's, whatever `SHELL` says (`codex-rs/shell-command`'s
    /// `default_user_shell`).
    pub(crate) fn hook_shell(
        &self,
        wrapper: Option<&Wrapper>,
        overrides: &[(OsString, Option<OsString>)],
    ) -> Command {
        let account = nix::unistd::User::from_uid(nix::unistd::Uid::current())
            .ok()
            .flatten()
            .map(|user| user.shell);
        let shell = shell_for(account);
        let mut command = wrapped_command(&shell, &self.environment, wrapper, &[]);
        apply_environment(&mut command, overrides);
        command
    }

    /// The version `codex --version` reports, such as `codex-cli 0.163.0`.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// prints something that isn't a version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let output = ask(&self.program, &self.environment, &["--version"]).await?;
        parse_version(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| self.unexpected(&output))
    }

    /// Returns supported native-memory feature names for this binary and
    /// version. Only a listing that worked is kept, so a failed one is asked
    /// again.
    ///
    /// # Errors
    ///
    /// A reason when the version or feature listing cannot be read.
    pub(crate) async fn memory_features(&self) -> Result<Vec<String>, String> {
        type Cache = std::collections::HashMap<(PathBuf, String), Vec<String>>;
        static CACHE: std::sync::OnceLock<tokio::sync::Mutex<Cache>> = std::sync::OnceLock::new();
        let version = self.version().await.map_err(|error| error.to_string())?;
        let key = (self.program.clone(), version.to_string());
        let mut cache = CACHE.get_or_init(Default::default).lock().await;
        if let Some(names) = cache.get(&key) {
            return Ok(names.clone());
        }
        let output = ask(&self.program, &self.environment, &["features", "list"])
            .await
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(self.unexpected(&output).to_string());
        }
        let text = std::str::from_utf8(&output.stdout).map_err(|error| error.to_string())?;
        let names = memory_feature_names(text)?;
        cache.insert(key, names.clone());
        Ok(names)
    }

    /// The version, with a warning in the log when it's outside
    /// [`TESTED_VERSIONS`].
    ///
    /// # Errors
    ///
    /// The same as [`Codex::version`].
    pub async fn check_version(&self) -> Result<CliVersion, CliError> {
        ensemblr_harness::check_version(self.version(), &TESTED_VERSIONS, "Codex").await
    }

    /// Whether the user is signed in to Codex, from `codex login status`,
    /// which exits 0 when they are and 1 when they aren't. Codex checks
    /// its own credentials; Concierge never reads them (ADR 0001).
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or
    /// exits any other way.
    pub async fn login_status(&self) -> Result<LoginStatus, CliError> {
        let output = ask(&self.program, &self.environment, &["login", "status"]).await?;
        match output.status.code() {
            Some(0) => Ok(LoginStatus::LoggedIn),
            Some(1) => Ok(LoginStatus::LoggedOut),
            _ => Err(self.unexpected(&output)),
        }
    }

    /// Starts `codex login`, the browser flow: Codex opens the browser on
    /// the vendor's sign-in page, which calls it back on `localhost:1455`, and
    /// keeps the credentials itself (ADR 0087). It prints the address too,
    /// in case the browser didn't open; `on_line` hears each line. The run
    /// waits [`SIGN_IN_TIMEOUT`] for the user to finish. Call it inside the
    /// runtime.
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] when the binary can't be started.
    pub fn sign_in(&self, on_line: Option<LineSink>) -> Result<ChildRun, CliError> {
        self.sign_in_for(SIGN_IN_TIMEOUT, on_line)
    }

    /// [`Codex::sign_in`] waiting `limit` instead of [`SIGN_IN_TIMEOUT`].
    ///
    /// # Errors
    ///
    /// [`CliError::Run`] when the binary can't be started.
    pub fn sign_in_for(
        &self,
        limit: Duration,
        on_line: Option<LineSink>,
    ) -> Result<ChildRun, CliError> {
        let mut command = self.command_through(None);
        command.arg("login");
        let mut options = RunOptions::new(limit);
        if let Some(sink) = on_line {
            options = options.on_line(sink);
        }
        ChildRun::start(&mut command, options).map_err(|source| CliError::Run {
            program: self.program.clone(),
            source,
        })
    }

    fn unexpected(&self, output: &Output) -> CliError {
        CliError::unexpected(&self.program, output)
    }
}

/// Reads feature-list rows from `text`, returning only supported memory names.
///
/// # Errors
///
/// A reason when `text` is empty or contains malformed rows.
fn memory_feature_names(text: &str) -> Result<Vec<String>, String> {
    let mut names = Vec::new();
    let mut rows = 0;
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() < 3 || !matches!(fields.last(), Some(&"true" | &"false")) {
            return Err("Codex returned an unreadable feature list".to_owned());
        }
        rows += 1;
        if matches!(
            fields[0],
            "memories" | "external_agent_memory_import" | "chronicle"
        ) {
            names.push(fields[0].to_owned());
        }
    }
    if rows == 0 {
        return Err("Codex returned an empty feature list".to_owned());
    }
    Ok(names)
}

/// The version in `codex --version`'s output: its last word, as in
/// `codex-cli 0.163.0`.
fn parse_version(text: &str) -> Option<CliVersion> {
    text.split_whitespace().last()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use ensemblr_harness::{CliVersion, LoginStatus};

    use super::{Codex, FALLBACK_SHELL, TESTED_VERSIONS, parse_version, shell_for};

    #[test]
    fn codex_never_gets_the_appimage_runtimes_variables() {
        let codex = Codex {
            program: "/usr/bin/codex".into(),
            environment: vec![("APPIMAGE".into(), "/a/C.AppImage".into())],
        };

        let command = codex.command_through(None);

        let envs: Vec<_> = command.as_std().get_envs().collect();
        for name in ensemblr_base::appimage::LEAKED {
            assert!(envs.contains(&(name.as_ref(), None)), "{name}");
        }
    }

    /// Checks Codex's version output and both edges of the tested releases.
    #[test]
    fn the_version_is_the_last_word_codex_prints() {
        assert_eq!(
            parse_version("codex-cli 0.163.0\n"),
            Some(CliVersion::new(0, 163, 0))
        );
        assert_eq!(parse_version("codex-cli\n"), None);
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(0, 165, u32::MAX)));
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(0, 166, 0)));
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(0, 180, u32::MAX)));
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(0, 181, 0)));
    }

    /// A fake `codex` that answers `login status` with `code`.
    fn fake_codex(directory: &std::path::Path, code: i32) -> Codex {
        let path = directory.join("codex");
        fs::write(
            &path,
            format!("#!/bin/sh\necho 'codex-cli 0.163.0'\nexit {code}\n"),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Codex::at(path)
    }

    #[tokio::test]
    async fn the_sign_in_comes_from_the_exit_code_of_login_status() {
        let directory = tempfile::tempdir().unwrap();

        let signed_in = fake_codex(directory.path(), 0);
        assert_eq!(
            signed_in.login_status().await.unwrap(),
            LoginStatus::LoggedIn
        );
        assert_eq!(
            signed_in.version().await.unwrap(),
            CliVersion::new(0, 163, 0)
        );

        let other = tempfile::tempdir().unwrap();
        let signed_out = fake_codex(other.path(), 1);
        assert_eq!(
            signed_out.login_status().await.unwrap(),
            LoginStatus::LoggedOut
        );

        let broken = tempfile::tempdir().unwrap();
        assert!(fake_codex(broken.path(), 2).login_status().await.is_err());
    }

    /// A fake `codex` that runs `script` whatever it is asked.
    fn scripted_codex(directory: &std::path::Path, script: &str) -> Codex {
        let path = directory.join("codex");
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Codex::at(path)
    }

    /// Checks filtering, invalid output, a cached listing shared by cloned
    /// handles, and a failed listing asked again.
    #[tokio::test]
    async fn native_memory_features_are_validated_and_cached_by_version() {
        assert_eq!(
            super::memory_feature_names(
                "memories experimental true\nother stable false\nchronicle under development false"
            )
            .unwrap(),
            vec!["memories", "chronicle"]
        );
        assert!(super::memory_feature_names("").is_err());
        assert!(super::memory_feature_names("memories unknown").is_err());
        let directory = tempfile::tempdir().unwrap();
        let codex = scripted_codex(
            directory.path(),
            "if [ \"$1\" = --version ]; then echo 'codex-cli 0.180.0'; else echo 'memories experimental true'; fi",
        );
        assert_eq!(codex.memory_features().await.unwrap(), vec!["memories"]);
        let codex = scripted_codex(
            directory.path(),
            "if [ \"$1\" = --version ]; then echo 'codex-cli 0.180.0'; else exit 1; fi",
        );
        assert_eq!(
            codex.clone().memory_features().await.unwrap(),
            vec!["memories"]
        );
        let codex = scripted_codex(
            directory.path(),
            "if [ \"$1\" = --version ]; then echo 'codex-cli 0.181.0'; else exit 1; fi",
        );
        assert!(codex.memory_features().await.is_err());
        let codex = scripted_codex(
            directory.path(),
            "if [ \"$1\" = --version ]; then echo 'codex-cli 0.181.0'; else echo 'chronicle stable true'; fi",
        );
        assert_eq!(codex.memory_features().await.unwrap(), vec!["chronicle"]);
    }

    #[tokio::test]
    async fn codex_login_signs_in_and_its_lines_are_heard() {
        let directory = tempfile::tempdir().unwrap();
        let codex = scripted_codex(
            directory.path(),
            r#"echo "args: $@" >&2; echo 'Successfully logged in'"#,
        );
        let heard = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let sink = {
            let heard = std::sync::Arc::clone(&heard);
            std::sync::Arc::new(move |line: &str| heard.lock().unwrap().push(line.to_owned()))
        };

        let ended = codex.sign_in(Some(sink)).unwrap().end().await;

        assert!(ended.succeeded(), "{ended:?}");
        assert_eq!(heard.lock().unwrap().len(), 2);
        assert!(ended.lines.contains(&"args: login".to_owned()));
    }

    #[tokio::test]
    async fn a_failed_sign_in_keeps_the_last_lines() {
        let directory = tempfile::tempdir().unwrap();
        let codex = scripted_codex(
            directory.path(),
            "echo 'Error logging in: port 1455 is in use' >&2; exit 1",
        );

        let ended = codex.sign_in(None).unwrap().end().await;

        assert!(!ended.succeeded());
        assert_eq!(ended.lines, ["Error logging in: port 1455 is in use"]);
    }

    #[tokio::test]
    async fn a_sign_in_nobody_finishes_stops_waiting_and_stop_kills_it() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("finished");
        let codex = scripted_codex(
            directory.path(),
            &format!("sleep 1; touch '{}'", marker.display()),
        );

        let ended = codex
            .sign_in_for(std::time::Duration::from_millis(200), None)
            .unwrap()
            .end()
            .await;
        assert!(matches!(ended.kind, ensemblr_harness::EndKind::TimedOut(_)));

        codex.sign_in(None).unwrap().stop().await;
        tokio::time::sleep(std::time::Duration::from_millis(1400)).await;
        assert!(!marker.exists());
    }

    #[test]
    fn a_sign_in_waits_fifteen_minutes() {
        assert_eq!(super::SIGN_IN_TIMEOUT, std::time::Duration::from_mins(15));
    }

    #[test]
    fn a_hook_runs_in_the_accounts_shell_only_when_codex_knows_it() {
        assert_eq!(shell_for(Some("/bin/sh".into())), PathBuf::from("/bin/sh"));
        let accounts = [
            Some("/usr/bin/fish".into()),
            Some("/nonexistent/zsh".into()),
            None,
        ];
        for account in accounts {
            assert_eq!(shell_for(account), PathBuf::from(FALLBACK_SHELL));
        }
    }
}
