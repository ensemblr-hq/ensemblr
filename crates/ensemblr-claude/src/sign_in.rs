//! Signing in to Claude Code: `claude auth login`, started for the user.
//!
//! Claude Code opens the browser on Anthropic's sign-in page, which calls it
//! back on localhost, and it keeps what it gets itself. Concierge only starts
//! it and waits for it to end, so nothing here sees a code or a token (ADR
//! 0001, ADR 0050). When the browser can't open, Claude Code prints a link to
//! a page that shows a code and asks for that code on its standard input.
//! That way is for the user's own terminal: here the standard input stays
//! open and empty, so the prompt waits for the browser like everything else.

use std::collections::VecDeque;
use std::process::ExitStatus;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt as _, AsyncRead, BufReader};
use tokio::process::Child;
use tokio::task::JoinHandle;
use tokio::time;

/// How long a sign-in waits for the user to finish in the browser.
const SIGN_IN_TIMEOUT: Duration = Duration::from_mins(15);

/// How long what it printed last gets to arrive once it has exited. A
/// browser it started can hold the pipes open for much longer.
const OUTPUT_GRACE: Duration = Duration::from_millis(200);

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
    waiting: Option<JoinHandle<SignInEnd>>,
}

impl SignIn {
    /// Waits on `child`, a `claude auth login` started with every pipe.
    pub(crate) fn watch(child: Child) -> Self {
        Self {
            waiting: Some(tokio::spawn(wait(child, SIGN_IN_TIMEOUT))),
        }
    }

    /// Whether it has ended, so [`SignIn::end`] answers at once.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.waiting.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Stops it, and returns once `claude auth login` has been killed.
    pub async fn stop(mut self) {
        if let Some(waiting) = self.waiting.take() {
            waiting.abort();
            // Cancelled is the expected way for it to end.
            let _stopped = waiting.await;
        }
    }

    /// How it ended, once it has.
    pub async fn end(mut self) -> SignInEnd {
        let Some(waiting) = self.waiting.take() else {
            return SignInEnd::Failed("The sign-in was stopped.".to_owned());
        };
        waiting.await.unwrap_or_else(|error| {
            SignInEnd::Failed(format!("Concierge lost track of the sign-in: {error}"))
        })
    }
}

impl Drop for SignIn {
    fn drop(&mut self) {
        if let Some(waiting) = self.waiting.take() {
            // The child is killed on drop, with the task that holds it.
            waiting.abort();
        }
    }
}

/// Waits up to `limit` for `child` to exit, keeping the last lines it
/// printed for a failure to say.
async fn wait(mut child: Child, limit: Duration) -> SignInEnd {
    // Held open and never written: closing it could end the prompt for a
    // code, and with it the sign-in.
    let _input = child.stdin.take();
    let printed = Arc::new(Mutex::new(VecDeque::new()));
    let readers = [
        child
            .stdout
            .take()
            .map(|out| Reader(tokio::spawn(read_lines(out, Arc::clone(&printed))))),
        child
            .stderr
            .take()
            .map(|err| Reader(tokio::spawn(read_lines(err, Arc::clone(&printed))))),
    ];
    let status = time::timeout(limit, child.wait()).await;
    for mut reader in readers.into_iter().flatten() {
        if time::timeout(OUTPUT_GRACE, &mut reader.0).await.is_err() {
            tracing::debug!("claude auth login's output stayed open after it exited");
        }
    }
    let printed: Vec<String> = printed
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .drain(..)
        .collect();
    match status {
        Ok(Ok(status)) if status.success() => SignInEnd::SignedIn,
        Ok(Ok(status)) => SignInEnd::Failed(failure(status, &printed)),
        Ok(Err(error)) => SignInEnd::Failed(format!(
            "Concierge couldn't wait for claude auth login: {error}"
        )),
        Err(_) => SignInEnd::Failed(format!(
            "Nobody finished signing in within {} minutes, so Concierge stopped waiting.",
            limit.as_secs() / 60
        )),
    }
}

/// A task reading one of the pipes, stopped when it is dropped: a browser
/// the sign-in started can hold the pipe open long after the sign-in is
/// over, or stopped.
struct Reader(JoinHandle<()>);

impl Drop for Reader {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Reads `pipe` line by line into the shared tail of what was printed.
async fn read_lines(pipe: impl AsyncRead + Unpin, printed: Arc<Mutex<VecDeque<String>>>) {
    let mut lines = BufReader::new(pipe).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let mut printed = printed.lock().unwrap_or_else(PoisonError::into_inner);
        if printed.len() == KEPT_LINES {
            printed.pop_front();
        }
        printed.push_back(line);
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
    use std::os::unix::process::ExitStatusExt as _;
    use std::process::{ExitStatus, Stdio};
    use std::time::Duration;

    use tokio::process::Command;

    use super::{SignIn, SignInEnd, failure, wait};

    fn shell(script: &str) -> tokio::process::Child {
        Command::new("/bin/sh")
            .args(["-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap()
    }

    #[tokio::test]
    async fn a_sign_in_that_exits_cleanly_signed_in() {
        let child = shell("echo 'Opening browser to sign in…'; echo 'Login successful.'");

        assert_eq!(SignIn::watch(child).end().await, SignInEnd::SignedIn);
    }

    #[tokio::test]
    async fn a_failed_sign_in_says_what_it_printed_last_without_the_link() {
        let child = shell(
            "echo 'If the browser didn'\\''t open, visit: https://claude.com/x?state=s'; \
             printf 'Paste code here if prompted > '; echo 'OAuth error: invalid_grant' >&2; exit 1",
        );

        assert_eq!(
            SignIn::watch(child).end().await,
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
        let child = shell("cat > /dev/null");

        let ended = wait(child, Duration::from_millis(300)).await;

        assert!(matches!(ended, SignInEnd::Failed(message) if message.contains("stopped waiting")));
    }

    #[tokio::test]
    async fn a_sign_in_nobody_finishes_stops_waiting() {
        let child = shell("sleep 30");

        let ended = wait(child, Duration::from_millis(200)).await;

        assert!(matches!(ended, SignInEnd::Failed(message) if message.contains("stopped waiting")));
    }

    #[tokio::test]
    async fn a_sign_in_dropped_before_it_ends_is_stopped() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("finished");
        let child = shell(&format!("sleep 1; touch '{}'", marker.display()));
        let sign_in = SignIn::watch(child);
        assert!(!sign_in.is_finished());

        drop(sign_in);
        tokio::time::sleep(Duration::from_millis(1500)).await;

        assert!(!marker.exists());
    }

    #[tokio::test]
    async fn stopping_a_sign_in_kills_it_before_it_returns() {
        let directory = tempfile::tempdir().unwrap();
        let marker = directory.path().join("finished");
        let child = shell(&format!("sleep 0.5; touch '{}'", marker.display()));

        SignIn::watch(child).stop().await;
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
