//! Checking the user's `claude` and signing in to it (ADR 0050), against a
//! daemon running a small stand-in for `claude` that a test writes: what it
//! says its version is, whether it is signed in, and what `claude auth
//! login` does.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use crate::support::until;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use concierge_client::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Client, ClientError, FixAction,
    HarnessFix, HarnessStatus, SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use concierge_daemon::{ClaudeSearch, Config, Daemon};
use ensemblr_base::ClaudeSignInFailure;
use ensemblr_claude::Cli;
use tempfile::TempDir;
use tokio::time::{sleep, timeout};

/// What `claude auth status --json` prints once signed in.
const SIGNED_IN: &str = r#"{"loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "email": "ada@example.com", "orgName": "Analytical Engines", "subscriptionType": "max"}"#;

/// What it prints while signed out.
const SIGNED_OUT: &str =
    r#"{"loggedIn": false, "authMethod": "none", "apiProvider": "firstParty"}"#;

/// A `claude` at `program` that says it is `version`, is signed in while a
/// file `signed-in` is beside it, can't say while a file `unsure` is, is signed in
/// right after it said otherwise when a file `late` is, writes the arguments of `auth login` to
/// `login-arguments` there and then runs `login`.
fn write_claude(program: &Path, version: &str, login: &str) {
    let script = format!(
        "#!/bin/sh\n\
         dir=$(dirname \"$0\")\n\
         case \"$1 $2\" in\n\
         '--version '*) echo '{version} (Claude Code)' ;;\n\
         'auth status')\n\
           [ -f \"$dir/unsure\" ] && exit 2\n\
           if [ -f \"$dir/late\" ]; then\n\
             rm \"$dir/late\"; echo '{SIGNED_OUT}'; touch \"$dir/signed-in\"\n\
             while kill -0 \"$(cat \"$dir/pid\")\" 2>/dev/null; do sleep 0.02; done; exit 1\n\
           fi\n\
           if [ -f \"$dir/signed-in\" ]; then echo '{SIGNED_IN}'; else echo '{SIGNED_OUT}'; exit 1; fi ;;\n\
         'auth login')\n\
           echo \"$@\" > \"$dir/login-arguments\"\n\
           {login}\n ;;\n\
         esac\n"
    );
    fs::write(program, script).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An `auth login` that records its process id in `pid` and ends once `claude` is
/// signed in.
const UNTIL_SIGNED_IN: &str = r#"echo $$ > "$dir/pid.tmp"; mv "$dir/pid.tmp" "$dir/pid"
while [ ! -f "$dir/signed-in" ]; do sleep 0.02; done"#;

/// An `auth login` that records its process id in `pid` and then waits far
/// longer than [`PATIENCE`], so only being stopped can end it in time.
const WAITS: &str = r#"echo $$ > "$dir/pid.tmp"; mv "$dir/pid.tmp" "$dir/pid"; exec sleep 60"#;

/// A daemon with its own directory, and the client that talks to it.
struct Setup {
    directory: TempDir,
    daemon: Daemon,
    client: Client,
}

impl Setup {
    /// A daemon that runs a `claude` written by [`write_claude`].
    async fn with_claude(version: &str, login: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("claude");
        write_claude(&program, version, login);
        Self::start(directory, Some(Cli::at(program)), ClaudeSearch::Off).await
    }

    async fn start(directory: TempDir, cli: Option<Cli>, search: ClaudeSearch) -> Self {
        fs::create_dir(directory.path().join("home")).unwrap();
        let socket = directory.path().join("concierge").join("daemon.sock");
        let config = Config::new(
            &socket,
            directory.path(),
            directory.path().join("home"),
            cli,
        )
        .with_claude_search(search);
        let daemon = Daemon::start(config).unwrap();
        let client = Client::connect(&socket, "tests").await.unwrap();
        Self {
            directory,
            daemon,
            client,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// The process id of the [`WAITS`] login, once it has started.
    async fn login_pid(&self) -> String {
        timeout(PATIENCE, async {
            loop {
                if let Ok(pid) = fs::read_to_string(self.path("pid")) {
                    return pid.trim().to_owned();
                }
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap()
    }

    /// Has the daemon start `claude auth login` for `method`, returning the
    /// client's answer.
    async fn sign_in(&self, method: SignInMethod) -> Result<(), ClientError> {
        self.fix_claude(FixAction::SignIn { method }).await
    }

    /// Stops the sign-in the daemon started for Claude Code, returning the
    /// client's answer.
    async fn cancel_sign_in(&self) -> Result<(), ClientError> {
        self.fix_claude(FixAction::StopSignIn).await
    }

    /// Asks the daemon to carry out `action` for Claude Code, returning the
    /// client's answer.
    async fn fix_claude(&self, action: FixAction) -> Result<(), ClientError> {
        self.client
            .fix_harness(HarnessFix {
                harness: Harness::ClaudeCode,
                action,
            })
            .await
    }

    async fn check(&self) -> ClaudeCheck {
        self.client.check_setup().await.unwrap().claude
    }

    /// Checks until `done` holds of the check.
    async fn check_until(&self, done: impl Fn(&ClaudeCheck) -> bool) -> ClaudeCheck {
        until("Claude Code's setup check", || async {
            Some(self.check().await).filter(&done)
        })
        .await
    }
}

/// Waits until the process `pid` is gone.
pub(crate) async fn gone(pid: &str) {
    timeout(PATIENCE, async {
        while Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success()
        {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_check_names_the_version_and_the_account_signed_in() {
    let setup = Setup::with_claude("2.1.296", "exit 0").await;
    fs::write(setup.path("signed-in"), "").unwrap();

    let check = setup.check().await;

    assert_eq!(check.status, ClaudeStatus::Ready);
    assert_eq!(check.program, Some(setup.path("claude")));
    assert_eq!(check.version.as_deref(), Some("2.1.296"));
    assert_eq!(check.oldest_supported, "2.1.290");
    assert!(!check.outdated);
    assert_eq!(
        check.account,
        Some(ClaudeAccount {
            method: AuthMethod::ClaudeAi,
            email: Some("ada@example.com".to_owned()),
            organization: Some("Analytical Engines".to_owned()),
            subscription: Some("max".to_owned()),
        })
    );
    assert_eq!(check.sign_in, None);
    assert!(!check.restarting);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_setup_check_carries_codex_and_pi_beside_claude_code() {
    let setup = Setup::with_claude("2.1.296", "exit 0").await;

    let check = setup.client.check_setup().await.unwrap();

    let found: Vec<_> = check
        .harnesses
        .iter()
        .map(|harness| (harness.harness, harness.status.clone(), harness.restarting))
        .collect();
    assert_eq!(
        found,
        [
            (Harness::Codex, HarnessStatus::Missing, false),
            (Harness::Pi, HarnessStatus::Missing, false),
            (Harness::Muse, HarnessStatus::Missing, false),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_older_than_the_oldest_supported_is_outdated_and_still_runs_tasks() {
    let setup = Setup::with_claude("2.1.100", "exit 0").await;
    fs::write(setup.path("signed-in"), "").unwrap();

    let check = setup.check().await;

    assert!(check.outdated);
    assert_eq!(check.status, ClaudeStatus::Ready);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_diagnostics_leave_out_who_the_account_is() {
    let setup = Setup::with_claude("2.1.296", "exit 0").await;
    fs::write(setup.path("signed-in"), "").unwrap();

    let account = setup.client.diagnostics().await.unwrap().claude.account;

    assert_eq!(
        account,
        Some(ClaudeAccount {
            method: AuthMethod::ClaudeAi,
            email: None,
            organization: None,
            subscription: Some("max".to_owned()),
        })
    );
}

/// The fake `claude` signs in a moment after it starts, as Claude Code does
/// once the user is done in the browser.
#[tokio::test(flavor = "multi_thread")]
async fn signing_in_runs_claude_auth_login_until_claude_code_is_signed_in() {
    let setup = Setup::with_claude("2.1.296", "sleep 0.3; touch \"$dir/signed-in\"").await;
    assert_eq!(setup.check().await.status, ClaudeStatus::LoggedOut);

    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    let waiting = setup.check().await;
    let signed_in = setup
        .check_until(|check| check.status == ClaudeStatus::Ready && check.sign_in.is_none())
        .await;

    assert_eq!(
        waiting.sign_in,
        Some(SignInProgress::Waiting {
            method: SignInMethod::Subscription,
            lines: Vec::new(),
            code: None,
        })
    );
    assert!(signed_in.account.is_some());
    assert_eq!(
        fs::read_to_string(setup.path("login-arguments"))
            .unwrap()
            .trim(),
        "auth login --claudeai"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_sign_in_says_why_until_it_is_cancelled() {
    let setup =
        Setup::with_claude("2.1.296", "echo 'OAuth error: access denied' >&2; exit 1").await;

    setup.sign_in(SignInMethod::Console).await.unwrap();
    let failed = setup
        .check_until(|check| matches!(check.sign_in, Some(SignInProgress::Failed { .. })))
        .await;
    setup.cancel_sign_in().await.unwrap();

    assert_eq!(
        failed.sign_in,
        Some(SignInProgress::Failed {
            method: SignInMethod::Console,
            message: "Sign-in didn't finish. Try again. (claude auth login, exit code 1: OAuth \
                      error: access denied)"
                .to_owned(),
            why: Some(ClaudeSignInFailure::Ended {
                code: Some(1),
                said: "OAuth error: access denied".to_owned(),
            }),
            lines: vec!["OAuth error: access denied".to_owned()],
        })
    );
    assert_eq!(failed.status, ClaudeStatus::LoggedOut);
    assert_eq!(setup.check().await.sign_in, None);
    assert_eq!(
        fs::read_to_string(setup.path("login-arguments"))
            .unwrap()
            .trim(),
        "auth login --console"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn cancelling_a_sign_in_stops_claude_auth_login() {
    let setup = Setup::with_claude("2.1.296", WAITS).await;

    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    let pid = setup.login_pid().await;
    setup.cancel_sign_in().await.unwrap();
    gone(&pid).await;

    let check = setup.check().await;
    assert_eq!(check.sign_in, None);
    assert_eq!(check.status, ClaudeStatus::LoggedOut);
}

/// `claude` can go between the daemon's start and the sign-in, as an uninstall
/// takes it.
#[tokio::test(flavor = "multi_thread")]
async fn a_claude_gone_since_the_daemon_started_says_why_the_sign_in_did_not_start() {
    let setup = Setup::with_claude("2.1.296", "exit 0").await;
    let program = setup.path("claude");
    fs::remove_file(&program).unwrap();

    let refused = setup.sign_in(SignInMethod::Subscription).await;

    let Err(ClientError::Daemon(failure)) = refused else {
        panic!("a sign-in that can't start is refused: {refused:?}");
    };
    let program = program.display().to_string();
    let detail = std::io::Error::from_raw_os_error(2).to_string();
    assert_eq!(failure.message, format!("Couldn't run {program}: {detail}"));
    assert_eq!(
        failure.sign_in,
        Some(ClaudeSignInFailure::NotLaunched { program, detail })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_in_without_a_claude_is_refused() {
    let setup = Setup::start(tempfile::tempdir().unwrap(), None, ClaudeSearch::Off).await;

    let refused = setup.sign_in(SignInMethod::Subscription).await;

    assert!(refused.is_err());
    assert_eq!(setup.check().await.status, ClaudeStatus::Missing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_without_claude_finds_one_installed_later_and_restarts_to_use_it() {
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("bin").join("claude");
    let setup = Setup::start(directory, None, ClaudeSearch::At(program.clone())).await;

    let before = setup.check().await;
    fs::create_dir(setup.path("bin")).unwrap();
    write_claude(&program, "2.1.296", "exit 0");
    let after = setup.check().await;

    assert_eq!(before.status, ClaudeStatus::Missing);
    assert!(!before.restarting);
    assert_eq!(after.status, ClaudeStatus::LoggedOut);
    assert_eq!(after.program, Some(program));
    assert_eq!(after.version.as_deref(), Some("2.1.296"));
    assert!(after.restarting);
    timeout(PATIENCE, setup.daemon.restart_due())
        .await
        .expect("the daemon restarts once it found claude");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_still_waiting_stops_once_claude_code_is_signed_in_another_way() {
    let setup = Setup::with_claude("2.1.296", WAITS).await;
    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    let pid = setup.login_pid().await;

    fs::write(setup.path("signed-in"), "").unwrap();
    let check = setup.check().await;
    gone(&pid).await;

    assert_eq!(check.status, ClaudeStatus::Ready);
    assert_eq!(check.sign_in, None);
}

/// Claude Code goes on saying it is signed in once its login ran out.
#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_that_renews_a_login_outlives_the_old_ones_word() {
    let setup = Setup::with_claude("2.1.296", WAITS).await;
    fs::write(setup.path("signed-in"), "").unwrap();
    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    let pid = setup.login_pid().await;

    let check = setup.check().await;
    setup.cancel_sign_in().await.unwrap();
    gone(&pid).await;

    assert_eq!(check.status, ClaudeStatus::Ready);
    assert!(
        matches!(check.sign_in, Some(SignInProgress::Waiting { .. })),
        "{check:?}"
    );
    assert_eq!(setup.check().await.sign_in, None);
}

/// The sign-in ends after Claude Code said that it is signed out, and before the
/// check asks how the sign-in goes: the fake holds its answer until the sign-in's
/// process is gone.
#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_that_ends_while_claude_code_is_asked_shows_signed_in() {
    let setup = Setup::with_claude("2.1.296", UNTIL_SIGNED_IN).await;
    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    setup.login_pid().await;
    fs::write(setup.path("late"), "").unwrap();

    let check = setup.check().await;

    assert_eq!(check.status, ClaudeStatus::Ready);
    assert_eq!(check.sign_in, None);
}

/// A Claude Code that couldn't be asked may claim its old login a moment later.
#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_started_while_claude_code_cannot_say_outlives_its_word() {
    let setup = Setup::with_claude("2.1.296", WAITS).await;
    fs::write(setup.path("signed-in"), "").unwrap();
    fs::write(setup.path("unsure"), "").unwrap();
    setup.sign_in(SignInMethod::Subscription).await.unwrap();
    let pid = setup.login_pid().await;

    fs::remove_file(setup.path("unsure")).unwrap();
    let check = setup.check().await;
    setup.cancel_sign_in().await.unwrap();
    gone(&pid).await;

    assert_eq!(check.status, ClaudeStatus::Ready);
    assert!(
        matches!(check.sign_in, Some(SignInProgress::Waiting { .. })),
        "{check:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_sign_in_replaces_the_one_waiting() {
    let setup = Setup::with_claude("2.1.296", "sleep 1; touch \"$dir/finished$3\"").await;

    for method in [SignInMethod::Subscription, SignInMethod::Console] {
        setup.sign_in(method).await.unwrap();
    }
    let check = setup.check().await;
    sleep(Duration::from_millis(1500)).await;

    assert_eq!(
        check.sign_in,
        Some(SignInProgress::Waiting {
            method: SignInMethod::Console,
            lines: Vec::new(),
            code: None,
        })
    );
    assert!(!setup.path("finished--claudeai").exists());
    assert!(setup.path("finished--console").exists());
}
