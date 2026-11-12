//! `concierge account` against an in-process daemon and a Sync server on
//! loopback whose recording mailer keeps the codes. Its stdin is never a
//! terminal here, so the code is read from it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::process::{Output, Stdio};
use std::sync::Arc;
use std::time::Duration;

use concierge_core::{EmailAddress, SignInCode};
use ensemblr_server::{Config, Mailer, RecordingMailer, RunningServer};
use support::{Harness, PATIENCE, text};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::{Instant, sleep, timeout};

const ADA: &str = "ada@example.com";

struct Server {
    running: RunningServer,
    mailer: Arc<RecordingMailer>,
    _directory: TempDir,
}

impl Server {
    async fn start() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: directory.path().join("server.db"),
            ..Config::default()
        };
        let mailer = Arc::new(RecordingMailer::new());
        let running = ensemblr_server::start(config, Arc::clone(&mailer) as Arc<dyn Mailer>)
            .await
            .unwrap();
        Self {
            running,
            mailer,
            _directory: directory,
        }
    }

    fn address(&self) -> String {
        format!("http://{}", self.running.local_addr())
    }

    /// The code mailed to `email` once one is, other than `before`.
    async fn next_code(&self, email: &str, before: Option<&SignInCode>) -> SignInCode {
        let email = EmailAddress::parse(email).unwrap();
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(code) = self.mailer.last_code(&email)
                && Some(&code) != before
            {
                return code;
            }
            assert!(Instant::now() < deadline, "no code was mailed");
            sleep(Duration::from_millis(20)).await;
        }
    }

    /// Runs `concierge account sign-in` for `email`, typing the code on
    /// stdin once the server mails it.
    async fn sign_in(&self, harness: &Harness, email: &str) -> Output {
        self.sign_in_with(harness, email, &["--print-key"]).await
    }

    /// [`Server::sign_in`], with `extra` after the email address.
    async fn sign_in_with(&self, harness: &Harness, email: &str, extra: &[&str]) -> Output {
        let before = self.mailer.last_code(&EmailAddress::parse(email).unwrap());
        let mut child = Command::new(env!("CARGO_BIN_EXE_concierge"))
            .arg("--socket")
            .arg(harness.socket())
            .args(["account", "sign-in", &self.address(), email])
            .args(extra)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let code = self.next_code(email, before.as_ref()).await;
        let mut stdin = child.stdin.take().unwrap();
        stdin
            .write_all(format!("{}\n", code.as_str()).as_bytes())
            .await
            .unwrap();
        drop(stdin);
        timeout(PATIENCE, child.wait_with_output())
            .await
            .unwrap()
            .unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn account_shows_a_machine_signed_out() {
    let harness = Harness::start("");

    let output = harness.concierge(&["account"]).await;

    assert!(output.status.success(), "{output:?}");
    assert!(text(&output.stdout).contains("isn't signed in to any Account"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_reads_the_code_from_stdin_and_lists_this_machine() {
    let server = Server::start().await;
    let harness = Harness::start("");

    let output = server.sign_in(&harness, ADA).await;

    assert!(output.status.success(), "{output:?}");
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("has mailed a code to ada@example.com"),
        "{stderr}"
    );
    assert!(stderr.contains("signing in makes one"), "{stderr}");
    let stdout = text(&output.stdout);
    assert!(stdout.contains(ADA), "{stdout}");
    assert!(stdout.contains("(this Machine)"), "{stdout}");

    let shown = text(&harness.concierge(&["account"]).await.stdout);
    assert!(shown.contains(&server.address()), "{shown}");

    let signed_out = harness
        .concierge(&["account", "sign-out", "--yes", ADA])
        .await;
    assert!(signed_out.status.success(), "{signed_out:?}");
    assert!(text(&signed_out.stdout).contains("isn't signed in to any Account"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_in_with_no_code_on_stdin_fails_and_says_so() {
    let server = Server::start().await;
    let harness = Harness::start("");

    let output = harness
        .concierge(&["account", "sign-in", &server.address(), ADA])
        .await;

    assert!(!output.status.success());
    assert!(text(&output.stderr).contains("no code given"), "{output:?}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_out_machine_takes_a_name_and_refuses_one_that_isnt_there() {
    let server = Server::start().await;
    let first = Harness::start("");
    let second = Harness::start("");
    assert!(server.sign_in(&first, ADA).await.status.success());
    assert!(server.sign_in(&second, ADA).await.status.success());

    let missing = first
        .concierge(&["account", "sign-out-machine", ADA, "no-such-machine"])
        .await;
    assert!(!missing.status.success());
    assert!(text(&missing.stderr).contains("no Machine"), "{missing:?}");

    // Both are named after this host, so the name is ambiguous; the start
    // of the other's id isn't.
    let listed = text(&second.concierge(&["account"]).await.stdout);
    let second_id = listed
        .lines()
        .find(|line| line.contains("(this Machine)"))
        .and_then(|line| line.split_whitespace().next())
        .unwrap()
        .to_owned();
    let output = first
        .concierge(&["account", "sign-out-machine", ADA, &second_id[..23]])
        .await;
    assert!(output.status.success(), "{output:?}");
    assert!(!text(&output.stdout).contains(&second_id));

    first.stop().await;
    second.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_http_server_off_this_computer_is_refused() {
    let harness = Harness::start("");

    let output = harness
        .concierge(&["account", "sign-in", "http://sync.example.com", ADA])
        .await;

    assert!(!output.status.success());
    assert!(
        text(&output.stderr).contains("only for a Sync server on this computer"),
        "{output:?}"
    );
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_out_force_forgets_an_account_whose_server_is_gone() {
    let server = Server::start().await;
    let harness = Harness::start("");
    assert!(server.sign_in(&harness, ADA).await.status.success());
    server.running.shutdown().await.unwrap();

    let refused = harness
        .concierge(&["account", "sign-out", "--yes", ADA])
        .await;
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("Couldn't reach"),
        "{refused:?}"
    );

    let forced = harness
        .concierge(&["account", "sign-out", "--yes", "--force", ADA])
        .await;
    assert!(forced.status.success(), "{forced:?}");
    let stdout = text(&forced.stdout);
    assert!(
        stdout.contains("isn't signed in to any Account"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Signed out on this Machine only."),
        "{stdout}"
    );
    harness.stop().await;
}

/// The Recovery key a sign-in that made the Account printed.
fn recovery_key_in(stdout: &str) -> String {
    stdout
        .lines()
        .skip_while(|line| !line.starts_with("Recovery key for"))
        .find(|line| line.starts_with("    "))
        .map_or_else(
            || panic!("no Recovery key in {stdout}"),
            |line| line.trim().to_owned(),
        )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_account_shows_its_recovery_key_once_and_another_machine_needs_it() {
    let server = Server::start().await;
    let first = Harness::start("");
    let second = Harness::start("");
    let third = Harness::start("");

    let made = server.sign_in(&first, ADA).await;
    assert!(made.status.success(), "{made:?}");
    let recovery_key = recovery_key_in(&text(&made.stdout));
    assert!(text(&made.stdout).contains("Write it down"));
    let again = text(&first.concierge(&["account"]).await.stdout);
    assert!(!again.contains(&recovery_key), "shown once: {again}");

    // With the key, a second Machine reads the Account at once.
    let with_key = server
        .sign_in_with(&second, ADA, &["--recovery-key", &recovery_key])
        .await;
    assert!(with_key.status.success(), "{with_key:?}");
    assert!(
        !text(&with_key.stdout).contains("Recovery key"),
        "{with_key:?}"
    );

    // Without it, a third is signed in but locked until it unlocks.
    let locked = server.sign_in(&third, ADA).await;
    assert!(locked.status.success(), "{locked:?}");
    assert!(text(&locked.stdout).contains("Recovery key"), "{locked:?}");
    let wrong = third
        .concierge(&[
            "account",
            "unlock",
            ADA,
            "--recovery-key",
            "0000-0000-0000-0000-0000-0000-0000-0000",
        ])
        .await;
    assert!(!wrong.status.success());
    assert!(text(&wrong.stderr).contains("didn't match"), "{wrong:?}");
    let unlocked = third
        .concierge(&["account", "unlock", ADA, "--recovery-key", &recovery_key])
        .await;
    assert!(unlocked.status.success(), "{unlocked:?}");
    let shown = text(&third.concierge(&["account"]).await.stdout);
    assert!(!shown.contains("Recovery key"), "{shown}");

    first.stop().await;
    second.stop().await;
    third.stop().await;
}

/// Runs `concierge account unlock ACCOUNT` against `harness` with `input`
/// on stdin.
async fn unlock_with_stdin(harness: &Harness, account: &str, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_concierge"))
        .arg("--socket")
        .arg(harness.socket())
        .args(["account", "unlock", account])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input.as_bytes()).await.unwrap();
    drop(stdin);
    timeout(PATIENCE, child.wait_with_output())
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn unlock_reads_the_recovery_key_piped_on_stdin() {
    let server = Server::start().await;
    let first = Harness::start("");
    let second = Harness::start("");
    let made = server.sign_in(&first, ADA).await;
    let recovery_key = recovery_key_in(&text(&made.stdout));
    let locked = server.sign_in(&second, ADA).await;
    assert!(locked.status.success(), "{locked:?}");

    let empty = unlock_with_stdin(&second, ADA, "").await;
    assert!(!empty.status.success(), "{empty:?}");
    assert!(
        text(&empty.stderr).contains("no Recovery key given"),
        "{empty:?}"
    );

    let unlocked = unlock_with_stdin(&second, ADA, &format!("{recovery_key}\n")).await;

    assert!(unlocked.status.success(), "{unlocked:?}");
    assert!(text(&unlocked.stdout).contains("Unlocked"), "{unlocked:?}");
    assert!(
        !text(&unlocked.stderr).contains(&recovery_key),
        "{unlocked:?}"
    );
    let shown = text(&second.concierge(&["account"]).await.stdout);
    assert!(!shown.contains("Recovery key"), "{shown}");
    first.stop().await;
    second.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_recovery_key_is_shown_once() {
    let server = Server::start().await;
    let harness = Harness::start("");
    let made = server.sign_in(&harness, ADA).await;
    let old = recovery_key_in(&text(&made.stdout));

    let output = harness
        .concierge(&["account", "recovery-key", "--print-key", ADA])
        .await;

    assert!(output.status.success(), "{output:?}");
    let new = recovery_key_in(&text(&output.stdout));
    assert_ne!(new, old);
    assert!(text(&output.stdout).contains("no longer works"));
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn sign_out_without_yes_on_no_terminal_is_refused_and_signs_nothing_out() {
    let server = Server::start().await;
    let harness = Harness::start("");
    let signed_in = server.sign_in(&harness, ADA).await;
    assert!(signed_in.status.success(), "{signed_in:?}");

    let refused = harness.concierge(&["account", "sign-out", ADA]).await;
    assert!(!refused.status.success(), "{refused:?}");
    assert!(text(&refused.stderr).contains("--yes"));
    // A start of the address is no Account to sign out of, even with --yes.
    let prefix = harness
        .concierge(&["account", "sign-out", "--yes", "ada"])
        .await;
    assert!(!prefix.status.success(), "{prefix:?}");
    let shown = text(&harness.concierge(&["account"]).await.stdout);
    assert!(shown.contains(ADA), "{shown}");
    harness.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recovery_key_is_not_printed_to_a_pipe_unless_asked() {
    let server = Server::start().await;
    let harness = Harness::start("");

    let made = server.sign_in_with(&harness, ADA, &[]).await;

    assert!(made.status.success(), "{made:?}");
    assert!(!text(&made.stdout).contains("Recovery key for"));
    assert!(text(&made.stderr).contains("waiting to be shown"));
    harness.stop().await;
}
