//! The user's `muse` CLI: where it is, its version and its sign-in.
//!
//! The sign-in is asked over MSP from a short-lived `muse serve` with a
//! throwaway data folder: the login is in the user's config folder and, on
//! macOS, their Keychain, which Muse reads itself. Nothing here reads it.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use ensemblr_harness::rpc::{self, Incoming, METHOD_NOT_FOUND};
use ensemblr_harness::{
    CliError, CliVersion, HarnessProcess, Lines, LocateError, Located, Wrapper, ask,
    wrapped_command,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::process::{ChildStdout, Command};
use tokio::time;

use crate::wire;

/// The program's name, as searched for on the `PATH`.
const PROGRAM: &str = "muse";

/// The oldest release both hooks were proven on; older ones are refused.
pub const OLDEST_SUPPORTED: CliVersion = CliVersion::new(1, 5, 5);

/// The releases the driver was checked against.
pub const TESTED_VERSIONS: RangeInclusive<CliVersion> =
    OLDEST_SUPPORTED..=CliVersion::new(1, 5, u32::MAX);

/// How long `account/read` may take, the process's start included.
const ACCOUNT_TIMEOUT: Duration = Duration::from_secs(30);

/// The device code a sign-in shows and the page it is entered on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInCode {
    /// The code to type.
    pub code: String,
    /// The page that takes it.
    pub url: String,
}

/// The user's own `muse` CLI and the environment its processes run with: the
/// login shell's when located.
///
/// The variables can be secrets, so `Debug` prints only their names.
#[derive(Clone, PartialEq, Eq)]
pub struct Muse {
    program: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl fmt::Debug for Muse {
    /// Writes the program and the variables' names to `formatter`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.environment.iter().map(|(name, _)| name).collect();
        formatter
            .debug_struct("Muse")
            .field("program", &self.program)
            .field("environment", &names)
            .finish()
    }
}

impl Muse {
    /// A `muse` at a known path, run with this process's own environment.
    ///
    /// Takes the program's path and returns the handle on it.
    #[must_use]
    pub const fn new(program: PathBuf) -> Self {
        Self {
            program,
            environment: Vec::new(),
        }
    }

    /// Finds `muse` the way the user's login shell would.
    ///
    /// # Errors
    ///
    /// [`LocateError::NotFound`] when no directory searched has an
    /// executable `muse`.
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

    /// The program's path.
    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The value of the variable `name` its processes start with: the login
    /// shell's, or this process's own when the login shell has none. Whoever
    /// needs to know where the user's Muse keeps something, a sandbox say, asks
    /// here, so that it and the process agree.
    #[must_use]
    pub fn variable(&self, name: &str) -> Option<OsString> {
        self.environment
            .iter()
            .find(|(known, _)| known == OsStr::new(name))
            .map(|(_, value)| value.clone())
            .or_else(|| std::env::var_os(name))
    }

    /// A located `muse`, for tests: `program` with the login shell's `environment`.
    #[cfg(test)]
    pub(crate) fn located(program: PathBuf, environment: &[(&str, &str)]) -> Self {
        Self {
            program,
            environment: environment
                .iter()
                .map(|(name, value)| (name.into(), value.into()))
                .collect(),
        }
    }

    /// A command that runs the binary through `wrapper`, when there is one,
    /// with its environment. Arguments added to it go to `muse`.
    pub(crate) fn command_through(&self, wrapper: Option<&Wrapper>) -> Command {
        wrapped_command(&self.program, &self.environment, wrapper, &[])
    }

    /// The version the CLI reports, such as
    /// `Muse Code 1.5.5 (1.5.5-R11585.1)`.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when the binary can't be run, takes too long, or prints
    /// no version.
    pub async fn version(&self) -> Result<CliVersion, CliError> {
        let output = ask(&self.program, &self.environment, &["--version"]).await?;
        parse_version(&String::from_utf8_lossy(&output.stdout))
            .ok_or_else(|| CliError::unexpected(&self.program, &output))
    }

    /// Whether `account/read` says the user is signed in. Spends no prompt.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when `muse serve` can't be run, takes too long, or
    /// doesn't answer as MSP does.
    pub async fn signed_in(&self) -> Result<bool, CliError> {
        self.within(ACCOUNT_TIMEOUT, async {
            let mut probe = Probe::open(self).await?;
            let account = probe.call("account/read", json!({})).await?;
            let state = account.get("state").and_then(Value::as_str);
            match state {
                Some(state) => Ok(state != "loggedOut"),
                None => Err(self.unexpected("account/read named no state")),
            }
        })
        .await
    }

    /// Signs in by device code over MSP, giving up after `limit`. `on_code`
    /// gets the code and the page. Muse keeps the login itself. Dropping the
    /// future ends the flow with its process.
    ///
    /// # Errors
    ///
    /// A [`CliError`]: [`CliError::Timeout`] after `limit`, and
    /// [`CliError::Unexpected`] with Muse's message when the sign-in is
    /// denied, expires or fails.
    pub async fn sign_in(
        &self,
        limit: Duration,
        on_code: impl Fn(SignInCode) + Send,
    ) -> Result<(), CliError> {
        self.within(limit, async {
            let mut probe = Probe::open(self).await?;
            let started = probe
                .call("account/loginStart", json!({"type": "deviceCode"}))
                .await?;
            let text = |name: &str| started.get(name).and_then(Value::as_str);
            let (Some(code), Some(url)) = (text("userCode"), text("verificationUrl")) else {
                return Err(self.unexpected("account/loginStart gave no code"));
            };
            on_code(SignInCode {
                code: code.to_owned(),
                url: url.to_owned(),
            });
            let ended = probe.notified("account/loginCompleted").await?;
            let outcome = ended.get("outcome").and_then(Value::as_str);
            if outcome == Some("granted") {
                return Ok(());
            }
            let message = ended.get("message").and_then(Value::as_str);
            Err(self.unexpected(
                message
                    .or(outcome)
                    .unwrap_or("the sign-in ended without an outcome"),
            ))
        })
        .await
    }

    /// The outcome of `work`, or [`CliError::Timeout`] once `limit` passed.
    ///
    /// # Errors
    ///
    /// The timeout's, or `work`'s own.
    async fn within<T>(
        &self,
        limit: Duration,
        work: impl Future<Output = Result<T, CliError>>,
    ) -> Result<T, CliError> {
        time::timeout(limit, work).await.unwrap_or_else(|_| {
            Err(CliError::Timeout {
                program: self.program.clone(),
                after: limit,
            })
        })
    }

    /// The error of a `muse` that answered with `output`.
    fn unexpected(&self, output: &str) -> CliError {
        CliError::Unexpected {
            program: self.program.clone(),
            output: output.to_owned(),
        }
    }
}

/// The version in `text`: its first word that is one.
pub(crate) fn parse_version(text: &str) -> Option<CliVersion> {
    text.split_whitespace().find_map(|word| word.parse().ok())
}

/// A `muse serve` that has said `initialize`, for asking about the account.
struct Probe<'a> {
    muse: &'a Muse,
    process: HarnessProcess,
    stdout: Lines<ChildStdout>,
    next_id: u64,
    /// Notifications read while waiting for an answer.
    unread: Vec<(String, Value)>,
    /// The data folder, removed with the probe.
    _data: TempDir,
}

impl<'a> Probe<'a> {
    /// Starts `muse serve` without a session log and does the handshake.
    ///
    /// # Errors
    ///
    /// A [`CliError`] when it can't be started or doesn't answer.
    async fn open(muse: &'a Muse) -> Result<Self, CliError> {
        let run = |source: io::Error| CliError::Run {
            program: muse.program.clone(),
            source,
        };
        let data = tempfile::tempdir().map_err(run)?;
        let mut command = muse.command_through(None);
        command
            .args(["serve", "--no-session-log"])
            .env("XDG_DATA_HOME", data.path())
            .env("MUSE_NO_AUTO_UPDATE", "1")
            .current_dir(data.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .kill_on_drop(true);
        let child = command.spawn().map_err(run)?;
        let (process, stdout, _) = HarnessProcess::attach(child, PROGRAM, None)
            .await
            .ok_or_else(|| run(io::Error::other("muse's pipes weren't set up")))?;
        let mut probe = Self {
            muse,
            process,
            stdout: Lines::new(stdout),
            next_id: 1,
            unread: Vec::new(),
            _data: data,
        };
        probe
            .call("initialize", wire::initialize_params(&[]))
            .await?;
        probe.send(wire::notification("initialized"))?;
        Ok(probe)
    }

    /// Writes `line` to the process.
    ///
    /// # Errors
    ///
    /// [`CliError::Unexpected`] when it has ended.
    fn send(&self, line: String) -> Result<(), CliError> {
        self.process
            .send(line)
            .map_err(|error| self.muse.unexpected(&error.to_string()))
    }

    /// The next message, after refusing any request the server makes.
    ///
    /// # Errors
    ///
    /// [`CliError::Unexpected`] when the process ends.
    async fn read(&mut self) -> Result<Incoming, CliError> {
        loop {
            let Some(line) = self.stdout.next_line().await else {
                return Err(self.muse.unexpected("muse serve ended without answering"));
            };
            match rpc::parse(&line) {
                Some(Incoming::Request { id, .. }) => {
                    self.send(wire::error_reply(&id, METHOD_NOT_FOUND, "not supported"))?;
                }
                Some(message) => return Ok(message),
                None => {}
            }
        }
    }

    /// Sends the request `method` with `params` and returns its result.
    ///
    /// # Errors
    ///
    /// [`CliError::Unexpected`] with Muse's message when it refuses, or when
    /// the process ends.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, CliError> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(wire::request(id, method, params))?;
        loop {
            match self.read().await? {
                Incoming::Response {
                    id: answered,
                    outcome,
                } if answered == id => {
                    return outcome.map_err(|error| self.muse.unexpected(&error.message));
                }
                Incoming::Notification { method, params } => self.unread.push((method, params)),
                Incoming::Response { .. } | Incoming::Request { .. } => {}
            }
        }
    }

    /// The params of the notification `method`, waiting for it.
    ///
    /// # Errors
    ///
    /// [`CliError::Unexpected`] when the process ends first.
    async fn notified(&mut self, method: &str) -> Result<Value, CliError> {
        if let Some(index) = self.unread.iter().position(|(known, _)| known == method) {
            return Ok(self.unread.remove(index).1);
        }
        loop {
            if let Incoming::Notification {
                method: known,
                params,
            } = self.read().await?
                && known == method
            {
                return Ok(params);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use ensemblr_harness::{CliError, CliVersion};

    use super::{Muse, SignInCode, TESTED_VERSIONS, parse_version};

    /// A `muse` that answers `initialize`, then `account/*` with `account`
    /// and, after `account/loginStart`, `completed`.
    fn fake(directory: &Path, account: &str, completed: &str) -> Muse {
        let path = directory.join("muse");
        let script = format!(
            r#"#!/bin/sh
if [ "$1" = --version ]; then echo 'Muse Code 1.5.5 (1.5.5-R11585.1)'; exit 0; fi
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*) echo '{{"id":1,"result":{{}}}}' ;;
    *'"method":"account/read"'*) echo '{{"id":2,"result":{account}}}' ;;
    *'"method":"account/loginStart"'*)
      echo '{{"id":2,"result":{{"userCode":"ABCD-EFGH","verificationUrl":"https://example.com/device"}}}}'
      echo '{{"method":"account/loginCompleted","params":{completed}}}' ;;
  esac
done
"#
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Muse::new(path)
    }

    #[test]
    fn the_version_is_the_first_word_that_is_one() {
        assert_eq!(
            parse_version("Muse Code 1.5.5 (1.5.5-R11585.1)\n"),
            Some(CliVersion::new(1, 5, 5))
        );
        assert_eq!(parse_version("Muse Code\n"), None);
        assert!(TESTED_VERSIONS.contains(&CliVersion::new(1, 5, 9)));
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(1, 5, 4)));
        assert!(!TESTED_VERSIONS.contains(&CliVersion::new(1, 6, 0)));
    }

    #[test]
    fn a_variable_is_the_login_shells_or_else_this_processes_own() {
        let muse = Muse::new("/bin/muse".into());
        assert_eq!(muse.variable("PATH"), std::env::var_os("PATH"));

        let muse = Muse::located("/bin/muse".into(), &[("HOME", "/login")]);
        assert_eq!(muse.variable("HOME"), Some("/login".into()));
        assert_eq!(muse.variable("PATH"), std::env::var_os("PATH"));
        assert_eq!(muse.variable("ENSEMBLR_TEST_UNSET"), None);
    }

    #[tokio::test]
    async fn the_cli_says_its_version_and_whether_it_is_signed_in() {
        let directory = tempfile::tempdir().unwrap();
        let muse = fake(directory.path(), r#"{"state":"accountLogin"}"#, "{}");

        assert_eq!(muse.version().await.unwrap(), CliVersion::new(1, 5, 5));
        assert!(muse.signed_in().await.unwrap());

        let out = fake(directory.path(), r#"{"state":"loggedOut"}"#, "{}");
        assert!(!out.signed_in().await.unwrap());
    }

    #[tokio::test]
    async fn a_sign_in_shows_the_code_and_ends_as_muse_says() {
        let directory = tempfile::tempdir().unwrap();
        let shown = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&shown);
        let muse = fake(directory.path(), "{}", r#"{"outcome":"granted"}"#);

        muse.sign_in(Duration::from_secs(30), move |code| {
            sink.lock().unwrap().push(code);
        })
        .await
        .unwrap();

        assert_eq!(
            *shown.lock().unwrap(),
            [SignInCode {
                code: "ABCD-EFGH".to_owned(),
                url: "https://example.com/device".to_owned(),
            }]
        );

        let denied = fake(
            directory.path(),
            "{}",
            r#"{"outcome":"denied","message":"Sign-in was declined."}"#,
        );
        assert!(matches!(
            denied.sign_in(Duration::from_secs(30), |_| {}).await,
            Err(CliError::Unexpected { output, .. }) if output == "Sign-in was declined."
        ));
    }

    #[tokio::test]
    /// Checks that an executable ending without an MSP answer produces a CLI error.
    async fn a_muse_that_ends_without_answering_is_an_error() {
        let muse = Muse::new("echo".into());

        assert!(matches!(
            muse.signed_in().await,
            Err(CliError::Unexpected { .. })
        ));
    }
}
