//! Signing in to Claude Code: `claude auth login`, started for the user.
//!
//! Claude Code opens the browser on Anthropic's sign-in page, which calls it
//! back on localhost, and it keeps what it gets itself. Concierge only starts
//! it and waits for it to end, so nothing here sees a code or a token (ADR
//! 0001, ADR 0050). When the browser can't open, Claude Code prints a link to
//! a page that shows a code and asks for that code on its standard input.
//! That way is for the user's own terminal: here the standard input stays
//! open and empty, so the prompt waits for the browser like everything else.

use std::process::ExitStatus;
use std::time::Duration;

use ensemblr_harness::{ChildEnd, ChildRun, EndKind, LineSink, RunOptions};
use tokio::process::Command;

/// How long a sign-in waits for the user to finish in the browser.
const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(15);

/// How many of the lines it printed last a failure keeps.
const KEPT_LINES: usize = 20;

/// How many of those a failure tells the user.
const TOLD_LINES: usize = 3;

/// Which kind of account `claude auth login` signs in to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignInMethod {
    /// A Claude subscription, through claude.ai: its default.
    Subscription,
    /// The Anthropic Console, billed for API use.
    Console,
}

impl SignInMethod {
    /// The flag that picks it.
    pub(crate) const fn flag(self) -> &'static str {
        match self {
            Self::Subscription => "--claudeai",
            Self::Console => "--console",
        }
    }
}

/// How a sign-in ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInEnd {
    /// `claude auth login` succeeded.
    SignedIn,
    /// It failed or took too long. Why, in words a person can act on.
    Failed(String),
}

/// `claude auth login`, running. Dropping it stops it.
#[derive(Debug)]
pub struct SignIn {
    run: ChildRun,
}

impl SignIn {
    /// Starts `command`, a `claude auth login`, and waits up to `limit`.
    /// Its standard input stays open and empty (see the module's note).
    pub(crate) fn start(
        command: &mut Command,
        limit: Duration,
        on_line: Option<LineSink>,
    ) -> std::io::Result<ChildRun> {
        let mut options = RunOptions::new(limit)
            .keeping(KEPT_LINES)
            .holding_input_open();
        if let Some(sink) = on_line {
            options = options.on_line(sink);
        }
        ChildRun::start(command, options)
    }

    /// The limit a sign-in waits for the browser.
    pub(crate) const fn timeout() -> Duration {
        SIGN_IN_TIMEOUT
    }

    /// Wraps a run [`SignIn::start`] made.
    pub(crate) const fn new(run: ChildRun) -> Self {
        Self { run }
    }

    /// Whether it has ended, so [`SignIn::end`] answers at once.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.run.is_finished()
    }

    /// The last lines it printed so far, oldest first.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        self.run.lines()
    }

    /// Stops it, and returns once `claude auth login` has been killed.
    pub async fn stop(self) {
        self.run.stop().await;
    }

    /// How it ended, once it has.
    pub async fn end(self) -> SignInEnd {
        sign_in_end(&self.run.end().await)
    }
}

/// What a finished `claude auth login` run says, in words a person can act
/// on: for a caller that holds the [`ChildRun`] itself, as Ensemblr's daemon
/// does to hear its lines.
#[must_use]
pub fn sign_in_end(end: &ChildEnd) -> SignInEnd {
    match &end.kind {
        EndKind::Exited(status) if status.success() => SignInEnd::SignedIn,
        EndKind::Exited(status) => SignInEnd::Failed(failure(*status, &end.lines)),
        EndKind::WaitFailed(error) => SignInEnd::Failed(format!(
            "Concierge couldn't wait for claude auth login: {error}"
        )),
        EndKind::TimedOut(limit) => SignInEnd::Failed(format!(
            "Nobody finished signing in within {} minutes, so Concierge stopped waiting.",
            limit.as_secs() / 60
        )),
        EndKind::Lost(error) => {
            SignInEnd::Failed(format!("Concierge lost track of the sign-in: {error}"))
        }
        EndKind::Stopped => SignInEnd::Failed("The sign-in was stopped.".to_owned()),
    }
}

/// What a sign-in that ended with `status` says, from the last of what it
/// `printed`. The link and the prompt for a code are left out: neither
/// helps once it has ended.
fn failure(status: ExitStatus, printed: &[String]) -> String {
    let ended = status.code().map_or_else(
        || "claude auth login was stopped".to_owned(),
        |code| format!("claude auth login, exit code {code}"),
    );
    let told: Vec<&str> = printed
        .iter()
        .map(|line| line.trim())
        .filter(|line| {
            !line.is_empty()
                && !line.contains("https://")
                && !line.starts_with("Paste code here")
                && !line.starts_with("Opening browser")
        })
        .collect();
    let start = told.len().saturating_sub(TOLD_LINES);
    match told.get(start..) {
        Some(lines) if !lines.is_empty() => format!(
            "Sign-in didn't finish. Try again. ({ended}: {})",
            lines.join(" ")
        ),
        _ => format!("Sign-in didn't finish. Try again. ({ended})"),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::ExitStatus;
    use std::time::Duration;

    use super::{SignInEnd, failure};
    use crate::cli::Cli;
    use crate::sign_in::{SignIn, SignInMethod};

    /// A `claude` that runs `script` whatever it is asked.
    fn fake_claude(directory: &std::path::Path, script: &str) -> Cli {
        let path = directory.join("claude");
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        Cli::at(path)
    }

    fn sign_in(cli: &Cli, limit: Duration) -> SignIn {
        let mut command = cli.sign_in_command(SignInMethod::Subscription);
        SignIn::new(SignIn::start(&mut command, limit, None).unwrap())
    }

    const LONG: Duration = Duration::from_secs(30);

    #[tokio::test]
    async fn a_sign_in_that_exits_cleanly_signed_in() {
        let directory = tempfile::tempdir().unwrap();
        let cli = fake_claude(
            directory.path(),
            "echo 'Opening browser to sign in…'; echo 'Login successful.'",
        );

        assert_eq!(sign_in(&cli, LONG).end().await, SignInEnd::SignedIn);
    }

    #[tokio::test]
    async fn it_runs_claude_auth_login_with_the_methods_flag() {
        let directory = tempfile::tempdir().unwrap();
        let cli = fake_claude(directory.path(), r#"echo "$@" >&2; exit 1"#);

        let SignInEnd::Failed(message) = sign_in(&cli, LONG).end().await else {
            panic!("signed in");
        };

        assert!(
            message.ends_with("exit code 1: auth login --claudeai)"),
            "{message}"
        );
    }

    #[tokio::test]
    async fn a_failed_sign_in_says_what_it_printed_last_without_the_link() {
        let directory = tempfile::tempdir().unwrap();
        let cli = fake_claude(
            directory.path(),
            "echo 'If the browser didn'\\''t open, visit: https://claude.com/x?state=s'; \
             printf 'Paste code here if prompted > '; echo 'OAuth error: invalid_grant' >&2; exit 1",
        );

        assert_eq!(
            sign_in(&cli, LONG).end().await,
            SignInEnd::Failed(
                "Sign-in didn't finish. Try again. (claude auth login, exit code 1: OAuth error: \
                 invalid_grant)"
                    .to_owned()
            )
        );
    }

    #[tokio::test]
    async fn its_input_stays_open_while_it_waits() {
        // `cat` would end at once, signed in, on a closed input.
        let directory = tempfile::tempdir().unwrap();
        let cli = fake_claude(directory.path(), "cat > /dev/null");

        let ended = sign_in(&cli, Duration::from_millis(300)).end().await;

        assert!(matches!(ended, SignInEnd::Failed(message) if message.contains("stopped waiting")));
    }

    #[tokio::test]
    async fn a_sign_in_nobody_finishes_stops_waiting() {
        let directory = tempfile::tempdir().unwrap();
        let cli = fake_claude(directory.path(), "sleep 30");

        let ended = sign_in(&cli, Duration::from_millis(200)).end().await;

        assert!(matches!(ended, SignInEnd::Failed(message) if message.contains("stopped waiting")));
    }

    #[tokio::test]
    async fn a_sign_in_dropped_before_it_ends_is_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("finished");
        let cli = fake_claude(
            directory.path(),
            &format!("sleep 1; touch '{}'", marker.display()),
        );
        let sign_in = sign_in(&cli, LONG);
        assert!(!sign_in.is_finished());

        drop(sign_in);
        tokio::time::sleep(Duration::from_millis(1500)).await;

        assert!(!marker.exists());
    }

    #[tokio::test]
    async fn stopping_a_sign_in_kills_it_before_it_returns() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("finished");
        let cli = fake_claude(
            directory.path(),
            &format!("sleep 0.5; touch '{}'", marker.display()),
        );

        sign_in(&cli, LONG).stop().await;
        tokio::time::sleep(Duration::from_millis(900)).await;

        assert!(!marker.exists());
    }

    #[test]
    fn a_failure_without_output_names_only_how_it_ended() {
        assert_eq!(
            failure(ExitStatus::from_raw(2 << 8), &[]),
            "Sign-in didn't finish. Try again. (claude auth login, exit code 2)"
        );
        assert_eq!(
            failure(
                ExitStatus::from_raw(9),
                &["Paste code here if prompted >".to_owned()]
            ),
            "Sign-in didn't finish. Try again. (claude auth login was stopped)"
        );
    }
}
