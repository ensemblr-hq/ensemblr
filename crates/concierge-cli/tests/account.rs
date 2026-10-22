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
use concierge_server::{Config, Mailer, RecordingMailer, RunningServer};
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
        let running = concierge_server::start(config, Arc::clone(&mailer) as Arc<dyn Mailer>)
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
        let before = self.mailer.last_code(&EmailAddress::parse(email).unwrap());
        let mut child = Command::new(env!("CARGO_BIN_EXE_concierge"))
            .arg("--socket")
            .arg(harness.socket())
            .args(["account", "sign-in", &self.address(), email])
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

    let signed_out = harness.concierge(&["account", "sign-out", ADA]).await;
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

    let refused = harness.concierge(&["account", "sign-out", ADA]).await;
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("Couldn't reach"),
        "{refused:?}"
    );

    let forced = harness
        .concierge(&["account", "sign-out", "--force", ADA])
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
