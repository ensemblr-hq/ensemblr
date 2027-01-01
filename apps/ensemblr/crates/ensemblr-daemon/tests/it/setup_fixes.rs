//! The Installs and Sign-ins the daemon runs (phase 20, ADR 0199), through
//! the socket, with fakes only: a `gh`, `claude` and `codex` that print what
//! the real ones print, a `curl`, `brew`, `xcode-select` and `unzip` that
//! make the program appear. No test runs a real installer or signs in to a
//! real account, and `GIT_CONFIG_GLOBAL` points at a temp file, so the
//! user's `~/.gitconfig` and `~/.local/bin` are never touched.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support::PATIENCE;
use crate::support::facts;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_base::ClaudeSignInFailure;
use ensemblr_client::Client;
use ensemblr_client::settings::{Followed, SetupSubscription};
use ensemblr_core::HarnessId;
use ensemblr_core::paths::Places;
use ensemblr_core::setup::{
    CheckId, CheckState, FixKind, FixRun, Program, RunState, SetupReport, Way,
};
use ensemblr_daemon::{Config, Daemon};

use crate::support::setup::{CODEX_APP_SERVER, name_harness_programs, program, scripted_muse};
use ensemblr_protocol::settings::AppFacts;

/// A `gh` that logs its calls beside itself. `auth login` prints what the
/// real one prints without a terminal, waits for `release`, then fails when
/// `fail` is there and else signs in (`signed-in`).
fn fake_gh(bin: &Path) -> PathBuf {
    program(
        bin,
        "gh",
        r#"here="$(dirname "$0")"
printf '%s\n' "$*" >> "$here/log"
case "$1 $2" in
  "--version "*) echo 'gh version 2.62.0 (2024-11-06)' ;;
  "config get") echo https ;;
  "auth status")
    if [ -f "$here/signed-in" ]; then echo '✓ Logged in to github.com account octocat (keyring)'; exit 0; fi
    echo 'You are not logged into any GitHub hosts.' >&2; exit 1 ;;
  "auth login")
    echo $$ > "$here/pid"
    printf '\n' >&2
    printf '! First copy your one-time code: ABCD-1234\n' >&2
    printf 'Open this URL to continue in your web browser: https://github.com/login/device\n' >&2
    while [ ! -f "$here/release" ]; do sleep 0.05; done
    if [ -f "$here/fail" ]; then echo 'failed to authenticate via web browser: expired' >&2; exit 1; fi
    touch "$here/signed-in"
    printf '✓ Authentication complete.\n' >&2
    printf '✓ Logged in as octocat\n' >&2 ;;
  "auth setup-git")
    if [ -f "$here/fail-setup-git" ]; then echo 'could not write the git config' >&2; exit 1; fi
    git config --global credential.https://github.com.helper '!gh auth git-credential' ;;
  "api user") printf '{"login":"octocat","id":4242,"name":"The Octocat"}' ;;
  *) exit 2 ;;
esac"#,
    )
}

struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn bin(&self) -> PathBuf {
        self.dir.path().join("bin")
    }

    fn gitconfig(&self) -> PathBuf {
        self.dir.path().join("gitconfig")
    }

    fn git(&self, args: &[&str]) -> String {
        let out = std::process::Command::new("git")
            .env("GIT_CONFIG_GLOBAL", self.gitconfig())
            .args(["config", "--global"])
            .args(args)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    /// Starts a daemon whose config.json names these Harness `programs`, and
    /// returns it. `harnesses` is its `Config::harnesses` switch: whether it
    /// may start those programs. `tune` edits the configuration before the
    /// daemon starts with it, and before the test's `sudo` goes first on its
    /// `PATH`.
    ///
    /// A `sudo` first on `PATH` records any call (ADR 0199: no path calls it);
    /// `no_sudo` asserts the record stays empty.
    async fn daemon(
        &self,
        programs: [&Path; 3],
        harnesses: bool,
        tune: impl FnOnce(&mut Config),
    ) -> Daemon {
        let places = Places::under(&self.dir.path().join("dirs"));
        name_harness_programs(&places, programs);
        let mut config = Config {
            harnesses,
            git_env: vec![("GIT_CONFIG_GLOBAL".into(), self.gitconfig().into())],
            ..Config::new(places).without_file_watching()
        };
        config.harness_homes.home = self.dir.path().join("home");
        fs::create_dir_all(&config.harness_homes.home).unwrap();
        tune(&mut config);
        let sudo_dir = self.dir.path().join("sudo-bin");
        program(
            &sudo_dir,
            "sudo",
            &format!("echo \"$*\" >> \"{}\"", self.sudo_log().display()),
        );
        let mut path = vec![sudo_dir];
        path.extend(std::env::split_paths(&config.path));
        config.path = std::env::join_paths(path).unwrap();
        Daemon::start(config).await.unwrap()
    }

    fn sudo_log(&self) -> PathBuf {
        self.dir.path().join("sudo.log")
    }

    /// No Install or Sign-in of this test called `sudo`.
    fn no_sudo(&self) {
        let calls = fs::read_to_string(self.sudo_log()).unwrap_or_default();
        assert_eq!(calls, "", "something called sudo");
    }
}

/// A setup subscription and the last report it saw, so that each wait goes on
/// from where the one before ended.
struct Reports {
    subscription: SetupSubscription,
    latest: SetupReport,
}

/// Connects a client to `daemon` and subscribes it to the setup report.
async fn follow(daemon: &Daemon) -> (Client, Reports) {
    let client = Client::connect(daemon.socket(), "setup fixes test")
        .await
        .unwrap();
    let subscription = client.subscribe_setup().await.unwrap();
    let latest = subscription.start().clone();
    let reports = Reports {
        subscription,
        latest,
    };
    (client, reports)
}

/// The first report, the latest one of `reports` included, that `done` holds
/// of; panics when none does in time.
async fn until(reports: &mut Reports, done: impl Fn(&SetupReport) -> bool) -> SetupReport {
    tokio::time::timeout(PATIENCE, async {
        while !done(&reports.latest) {
            match reports.subscription.next().await.unwrap() {
                Followed::Changed(now) | Followed::Resubscribed(now) => reports.latest = now,
                Followed::Disconnected => {}
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the report never got there: {:#?}", reports.latest));
    reports.latest.clone()
}

fn run_of(report: &SetupReport, program: Program) -> Option<&FixRun> {
    report.runs.iter().find(|run| run.program == program)
}

fn passes(report: &SetupReport, id: CheckId) -> bool {
    report
        .checks
        .iter()
        .find(|check| check.id == id)
        .is_some_and(|check| check.state.passes())
}

fn settled(report: &SetupReport, id: CheckId) -> bool {
    report.checks.iter().any(|check| {
        check.id == id && !matches!(check.state, CheckState::Pending | CheckState::Running)
    })
}

const NO_HARNESSES: bool = false;

fn nothing(world: &World) -> PathBuf {
    world.bin().join("nothing")
}

/// A daemon of `world` running the `gh` at `gh` and no Harness, a client of it
/// and its setup reports, once GitHub's sign-in check has an answer.
async fn gh_checked(world: &World, gh: &Path) -> (Daemon, Client, Reports) {
    let none = nothing(world);
    let daemon = world
        .daemon([&none, &none, &none], NO_HARNESSES, |config| {
            gh.clone_into(&mut config.gh);
        })
        .await;
    let (client, mut reports) = follow(&daemon).await;
    until(&mut reports, |report| settled(report, CheckId::GhSignedIn)).await;
    (daemon, client, reports)
}

/// Waits until no process has the id in `pid`; panics, naming `what` it was,
/// when one still does.
async fn until_gone(pid: &str, what: &str) {
    tokio::time::timeout(PATIENCE, async {
        while std::process::Command::new("kill")
            .args(["-0", pid.trim()])
            .output()
            .unwrap()
            .status
            .success()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("the stopped {what} is still running"));
}

/// Checks GitHub sign-in progress, resulting account facts and CLI configuration.
#[tokio::test(flavor = "multi_thread")]
async fn gh_sign_in_shows_its_code_while_it_waits_and_drops_it_once_signed_in() {
    use ensemblr_core::setup::{Fact, TokenSource};
    let world = World::new();
    let gh = fake_gh(&world.bin());
    let (_daemon, client, mut subscription) = gh_checked(&world, &gh).await;

    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    let waiting = until(&mut subscription, |report| {
        run_of(report, Program::Gh).is_some_and(|run| matches!(run.state, RunState::Code { .. }))
    })
    .await;

    let run = run_of(&waiting, Program::Gh).unwrap();
    assert_eq!(
        run.state,
        RunState::Code {
            code: "ABCD-1234".to_owned(),
            url: "https://github.com/login/device".to_owned()
        }
    );
    assert!(run.details.iter().any(|line| line.contains("ABCD-1234")));
    fs::write(world.bin().join("release"), "").unwrap();
    let report = until(&mut subscription, |report| {
        report.runs.is_empty() && passes(report, CheckId::GhSignedIn)
    })
    .await;
    let installed = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GhInstalled)
        .unwrap();
    assert!(installed.facts.contains(&Fact::Program(gh)));
    assert!(installed.facts.contains(&Fact::GitProtocol("https".into())));
    let signed = report
        .checks
        .iter()
        .find(|check| check.id == CheckId::GhSignedIn)
        .unwrap();
    assert!(signed.facts.iter().any(|fact| matches!(fact, Fact::Accounts(accounts)
        if accounts.iter().any(|account| account.host == "github.com" && account.user.as_deref() == Some("octocat") && account.source == TokenSource::Stored))));
    let log = fs::read_to_string(world.bin().join("log")).unwrap();
    assert!(
        log.contains("auth login --hostname github.com --git-protocol https --web"),
        "{log}"
    );
    assert!(log.contains("auth setup-git"), "{log}");
    assert_eq!(world.git(&["--get", "user.name"]), "The Octocat");
    assert_eq!(
        world.git(&["--get", "user.email"]),
        "4242+octocat@users.noreply.github.com"
    );
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_muse_sign_in_shows_its_code_and_passes_the_next_check() {
    let world = World::new();
    let state = world.dir.path().join("muse-state");
    scripted_muse(&world.bin(), &state);
    fs::write(state.join("logged-out"), "").unwrap();
    let none = nothing(&world);
    let daemon = world.daemon([&none, &none, &none], true, |_| {}).await;
    let (client, mut reports) = follow(&daemon).await;
    until(&mut reports, |report| {
        settled(report, CheckId::Harness(HarnessId::Muse))
            && !passes(report, CheckId::Harness(HarnessId::Muse))
    })
    .await;

    client
        .start_fix(
            Program::Harness(HarnessId::Muse),
            FixKind::SignIn,
            Way::Vendor,
        )
        .await
        .unwrap();
    let waiting = until(&mut reports, |report| {
        run_of(report, Program::Harness(HarnessId::Muse))
            .is_some_and(|run| matches!(run.state, RunState::Code { .. }))
    })
    .await;
    assert_eq!(
        run_of(&waiting, Program::Harness(HarnessId::Muse))
            .unwrap()
            .state,
        RunState::Code {
            code: "ABCD-1234".to_owned(),
            url: "https://example.test/device".to_owned()
        }
    );
    fs::write(state.join("finished"), "").unwrap();
    until(&mut reports, |report| {
        report.runs.is_empty() && passes(report, CheckId::Harness(HarnessId::Muse))
    })
    .await;
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_name_already_set_is_never_overwritten_by_the_sign_in() {
    let world = World::new();
    world.git(&["user.name", "Ada"]);
    let gh = fake_gh(&world.bin());
    fs::write(world.bin().join("release"), "").unwrap();
    let (_daemon, client, mut subscription) = gh_checked(&world, &gh).await;

    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    until(&mut subscription, |report| {
        report.runs.is_empty() && passes(report, CheckId::GhSignedIn)
    })
    .await;

    assert_eq!(world.git(&["--get", "user.name"]), "Ada");
    assert_eq!(world.git(&["--get", "user.email"]), "");
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_gh_sign_in_keeps_its_last_lines_until_the_user_clears_it() {
    let world = World::new();
    let gh = fake_gh(&world.bin());
    fs::write(world.bin().join("release"), "").unwrap();
    fs::write(world.bin().join("fail"), "").unwrap();
    let (_daemon, client, mut subscription) = gh_checked(&world, &gh).await;

    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    let failed = until(&mut subscription, |report| {
        run_of(report, Program::Gh).is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
    })
    .await;

    let RunState::Failed { lines, .. } = &run_of(&failed, Program::Gh).unwrap().state else {
        unreachable!()
    };
    assert!(
        lines
            .iter()
            .any(|line| line.contains("failed to authenticate")),
        "{lines:?}"
    );
    assert!(!passes(&failed, CheckId::GhSignedIn));
    client.stop_fix(Program::Gh).await.unwrap();
    until(&mut subscription, |report| report.runs.is_empty()).await;
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_setup_git_after_the_sign_in_stays_on_the_row() {
    let world = World::new();
    let gh = fake_gh(&world.bin());
    fs::write(world.bin().join("release"), "").unwrap();
    fs::write(world.bin().join("fail-setup-git"), "").unwrap();
    let (_daemon, client, mut subscription) = gh_checked(&world, &gh).await;

    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    let report = until(&mut subscription, |report| {
        run_of(report, Program::Gh).is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
    })
    .await;

    let RunState::Failed { message, .. } = &run_of(&report, Program::Gh).unwrap().state else {
        unreachable!()
    };
    assert!(
        message.contains("git isn't set up to use it"),
        "{message:?}"
    );
    client.stop_fix(Program::Gh).await.unwrap();
    until(&mut subscription, |report| report.runs.is_empty()).await;
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_kills_the_sign_in_and_a_second_start_is_refused_meanwhile() {
    let world = World::new();
    let gh = fake_gh(&world.bin());
    let (_daemon, client, mut subscription) = gh_checked(&world, &gh).await;
    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    until(&mut subscription, |report| {
        run_of(report, Program::Gh).is_some_and(|run| matches!(run.state, RunState::Code { .. }))
    })
    .await;

    let second = client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await;
    client.stop_fix(Program::Gh).await.unwrap();

    assert!(second.is_err(), "a second run for gh was accepted");
    until(&mut subscription, |report| report.runs.is_empty()).await;
    let pid = fs::read_to_string(world.bin().join("pid")).unwrap();
    until_gone(&pid, "gh").await;
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_that_outlasts_its_limit_ends_as_a_failure() {
    let world = World::new();
    let gh = fake_gh(&world.bin());
    let none = nothing(&world);
    let daemon = world
        .daemon([&none, &none, &none], NO_HARNESSES, |config| {
            config.gh = gh.clone();
            config.installs.sign_in_limit = Duration::from_millis(400);
        })
        .await;
    let (client, mut subscription) = follow(&daemon).await;
    until(&mut subscription, |report| {
        settled(report, CheckId::GhSignedIn)
    })
    .await;

    client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    let report = until(&mut subscription, |report| {
        run_of(report, Program::Gh).is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
    })
    .await;

    let RunState::Failed { message, .. } = &run_of(&report, Program::Gh).unwrap().state else {
        unreachable!()
    };
    assert_ne!(message, "");
    world.no_sudo();
}

/// The stream-json requests Setup sends to obtain the Claude Code catalogue.
const CLAUDE_CATALOGUE_CASE: &str = r#"  *)
    while IFS= read -r line; do
      id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
      [ -n "$id" ] || continue
      printf '{"type":"control_response","response":{"subtype":"success","request_id":"%s","response":{"models":[{"value":"opus","displayName":"Opus"}]}}}\n' "$id"
    done ;;
"#;

/// A `claude` that is signed in once `signed-in` is beside it; its
/// `auth login` signs it in, and `--console` is logged.
fn fake_claude(bin: &Path) -> PathBuf {
    program(
        bin,
        "claude",
        &[
            r#"here="$(dirname "$0")"
case "$1" in
  --version) echo '2.1.296 (Claude Code)' ;;
  auth)
    if [ "$2" = "login" ]; then printf '%s\n' "$*" >> "$here/log"; touch "$here/signed-in"; exit 0; fi
    if [ -f "$here/signed-in" ]; then echo '{"loggedIn": true, "authMethod": "claude.ai", "email": "ada@example.com"}'; exit 0; fi
    echo '{"loggedIn": false}'; exit 1 ;;
"#,
            CLAUDE_CATALOGUE_CASE,
            "esac",
        ].concat(),
    )
}

/// A `codex` at `bin` that signs in and then lists a model for Setup.
fn fake_codex(bin: &Path) -> PathBuf {
    program(
        bin,
        "codex",
        &[
            r#"here="$(dirname "$0")"
case "$1" in
  --version) echo 'codex-cli 0.166.0' ;;
  login)
    if [ "$2" = "status" ]; then [ -f "$here/signed-in" ]; exit $?; fi
    touch "$here/signed-in" ;;
"#,
            CODEX_APP_SERVER,
            "esac",
        ]
        .concat(),
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_and_codex_sign_in_by_the_fixes_alone_and_the_bundle_keeps_the_email_out() {
    let world = World::new();
    let claude = fake_claude(&world.bin().join("claude-dir"));
    let codex = fake_codex(&world.bin().join("codex-dir"));
    let none = nothing(&world);
    let claude_id = CheckId::Harness(HarnessId::ClaudeCode);
    let codex_id = CheckId::Harness(HarnessId::Codex);
    let daemon = world.daemon([&claude, &codex, &none], true, |_| {}).await;
    let (client, mut subscription) = follow(&daemon).await;
    until(&mut subscription, |report| {
        settled(report, claude_id) && settled(report, codex_id)
    })
    .await;
    assert!(!passes(&subscription.latest, claude_id));

    client
        .start_fix(
            Program::Harness(HarnessId::ClaudeCode),
            FixKind::SignIn,
            Way::Console,
        )
        .await
        .unwrap();
    client
        .start_fix(
            Program::Harness(HarnessId::Codex),
            FixKind::SignIn,
            Way::Vendor,
        )
        .await
        .unwrap();
    let report = until(&mut subscription, |report| {
        report.runs.is_empty() && passes(report, claude_id) && passes(report, codex_id)
    })
    .await;

    let log = fs::read_to_string(world.bin().join("claude-dir/log")).unwrap();
    assert!(log.contains("auth login --console"), "{log}");
    let claude_check = report
        .checks
        .iter()
        .find(|check| check.id == claude_id)
        .unwrap();
    assert!(
        claude_check
            .facts
            .iter()
            .any(|fact| matches!(fact, ensemblr_core::setup::Fact::Account(email) if email == "ada@example.com")),
        "{claude_check:?}"
    );
    let bundle = client
        .diagnostics_bundle(AppFacts {
            display: None,
            ..facts()
        })
        .await
        .unwrap();
    assert!(!bundle.text.contains("ada@example.com"), "{}", bundle.text);
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_that_cannot_be_run_says_which_program_and_the_systems_reason() {
    let world = World::new();
    let gone = nothing(&world);
    let daemon = world
        .daemon([&gone, &gone, &gone], NO_HARNESSES, |config| {
            config.installs.harness_programs = vec![(HarnessId::ClaudeCode, gone.clone())];
        })
        .await;
    let (client, mut subscription) = follow(&daemon).await;
    let claude = Program::Harness(HarnessId::ClaudeCode);

    client
        .start_fix(claude, FixKind::SignIn, Way::Vendor)
        .await
        .unwrap();
    let report = until(&mut subscription, |report| {
        run_of(report, claude).is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
    })
    .await;

    let RunState::Failed { why, .. } = &run_of(&report, claude).unwrap().state else {
        unreachable!("waited for the failure");
    };
    assert_eq!(
        *why,
        Some(ClaudeSignInFailure::NotLaunched {
            program: gone.display().to_string(),
            detail: std::io::Error::from_raw_os_error(2).to_string(),
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_and_codex_sign_ins_end_as_failures_at_the_daemons_limit() {
    let world = World::new();
    let claude = program(
        &world.bin().join("claude-dir"),
        "claude",
        r#"case "$1" in
  --version) echo '2.1.296 (Claude Code)' ;;
  auth) if [ "$2" = "login" ]; then exec sleep 30; fi; echo '{"loggedIn": false}'; exit 1 ;;
esac"#,
    );
    let codex = program(
        &world.bin().join("codex-dir"),
        "codex",
        r#"case "$1" in
  --version) echo 'codex-cli 0.166.0' ;;
  login) if [ "$2" = "status" ]; then exit 1; fi; exec sleep 30 ;;
esac"#,
    );
    let none = nothing(&world);
    let claude_id = CheckId::Harness(HarnessId::ClaudeCode);
    let codex_id = CheckId::Harness(HarnessId::Codex);
    let daemon = world
        .daemon([&claude, &codex, &none], true, |config| {
            config.installs.sign_in_limit = Duration::from_millis(400);
        })
        .await;
    let (client, mut subscription) = follow(&daemon).await;
    until(&mut subscription, |report| {
        settled(report, claude_id) && settled(report, codex_id)
    })
    .await;

    for harness in [HarnessId::ClaudeCode, HarnessId::Codex] {
        client
            .start_fix(Program::Harness(harness), FixKind::SignIn, Way::Vendor)
            .await
            .unwrap();
    }
    let report = until(&mut subscription, |report| {
        [HarnessId::ClaudeCode, HarnessId::Codex].iter().all(|id| {
            run_of(report, Program::Harness(*id))
                .is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
        })
    })
    .await;

    for harness in [HarnessId::ClaudeCode, HarnessId::Codex] {
        let run = run_of(&report, Program::Harness(harness)).unwrap();
        let RunState::Failed { message, why, .. } = &run.state else {
            unreachable!()
        };
        assert_ne!(message, "", "{harness:?}");
        let claudes = matches!(why, Some(ClaudeSignInFailure::TimedOut { .. }));
        assert_eq!(claudes, harness == HarnessId::ClaudeCode, "{why:?}");
    }
    world.no_sudo();
}

#[tokio::test(flavor = "multi_thread")]
async fn pi_and_a_way_a_program_hasnt_are_refused() {
    let world = World::new();
    let none = nothing(&world);
    let daemon = world
        .daemon([&none, &none, &none], NO_HARNESSES, |_| {})
        .await;
    let (client, _subscription) = follow(&daemon).await;

    let pi = client
        .start_fix(
            Program::Harness(HarnessId::Pi),
            FixKind::SignIn,
            Way::Vendor,
        )
        .await;
    let console_for_gh = client
        .start_fix(Program::Gh, FixKind::SignIn, Way::Console)
        .await;

    assert!(pi.is_err());
    assert!(console_for_gh.is_err());
}

// The Installs run only on macOS: Linux keeps its links (ADR 0199).
#[cfg(target_os = "macos")]
mod installs {
    use ensemblr_daemon::Installs;

    use super::*;

    /// A `curl` whose output, piped to a shell, writes `program` into place.
    fn fake_curl(bin: &Path, writes: &Path, body: &str) -> PathBuf {
        program(
            bin,
            "curl",
            &format!(
                "echo \"$*\" >> \"{log}\"\ncat <<'SCRIPT'\nmkdir -p \"{dir}\"\ncat > \"{path}\" <<'FAKE'\n#!/bin/sh\n{body}\nFAKE\nchmod 755 \"{path}\"\nSCRIPT",
                log = bin.join("curl.log").display(),
                dir = writes.parent().unwrap().display(),
                path = writes.display(),
            ),
        )
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_harness_install_runs_the_vendors_script_and_its_check_then_passes() {
        let world = World::new();
        let claude = world.bin().join("installed/claude");
        let codex = world.bin().join("installed/codex");
        let none = nothing(&world);
        let curl = fake_curl(
            &world.bin(),
            &claude,
            &[
                "case \"$1\" in --version) echo '2.1.296 (Claude Code)' ;; auth) echo '{\"loggedIn\": true}' ;;\n",
                CLAUDE_CATALOGUE_CASE,
                "esac",
            ].concat(),
        );
        let claude_id = CheckId::Harness(HarnessId::ClaudeCode);
        let daemon = world
            .daemon([&claude, &codex, &none], true, |config| {
                config.installs.curl = curl.clone();
            })
            .await;
        let (client, mut subscription) = follow(&daemon).await;
        until(&mut subscription, |report| settled(report, claude_id)).await;
        assert!(!passes(&subscription.latest, claude_id));

        client
            .start_fix(
                Program::Harness(HarnessId::ClaudeCode),
                FixKind::Install,
                Way::Vendor,
            )
            .await
            .unwrap();
        until(&mut subscription, |report| {
            report.runs.is_empty() && passes(report, claude_id)
        })
        .await;

        let log = fs::read_to_string(world.bin().join("curl.log")).unwrap();
        assert!(log.contains("https://claude.ai/install.sh"), "{log}");
        world.no_sudo();
    }

    /// A world whose only `git` is a stand-in for Apple's `/usr/bin/git`:
    /// it logs each run in `stub.ran`, and with the Command Line Tools
    /// missing (`xcode-select -p` failing) prints the stub's line and exits 1.
    async fn stub_world(world: &World, tools_installed: bool) -> Daemon {
        let none = nothing(world);
        let dir = world.bin().join("usr-bin");
        let stub = program(
            &dir,
            "git",
            &format!(
                "echo run >> \"{}\"\nif [ {tools_installed} = true ]; then echo 'git version 2.47.1'; exit 0; fi\necho 'xcode-select: note: No developer tools were found, requesting install.' >&2\nexit 1",
                world.bin().join("stub.ran").display()
            ),
        );
        let xcode = program(
            &world.bin(),
            "xcode-select",
            &format!(
                "if [ \"$1\" = \"-p\" ]; then if [ {tools_installed} = true ]; then echo /Library/Developer/CommandLineTools; exit 0; fi; echo 'xcode-select: error: unable to get active developer directory' >&2; exit 2; fi"
            ),
        );
        world
            .daemon([&none, &none, &none], NO_HARNESSES, move |config| {
                config.path = dir.into_os_string();
                config.git = PathBuf::from("git");
                config.installs.git_stub = stub;
                config.installs.xcode_select = xcode;
            })
            .await
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn apples_git_stub_without_the_command_line_tools_offers_the_install_and_is_never_run() {
        let world = World::new();
        let daemon = stub_world(&world, false).await;
        let (_client, mut subscription) = follow(&daemon).await;

        let report = until(&mut subscription, |report| settled(report, CheckId::Git)).await;

        let check = report
            .checks
            .iter()
            .find(|check| check.id == CheckId::Git)
            .unwrap();
        assert_eq!(
            check.state,
            CheckState::Failed(ensemblr_core::setup::CheckProblem::GitMissing)
        );
        assert!(
            check.fixes.iter().any(|fix| matches!(
                fix,
                ensemblr_core::setup::Fix::Install {
                    program: Program::Git,
                    ..
                }
            )),
            "{:?}",
            check.fixes
        );
        assert!(
            !world.bin().join("stub.ran").exists(),
            "the stub ran, which can raise Apple's dialog"
        );
        world.no_sudo();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_same_git_runs_once_the_command_line_tools_are_there() {
        let world = World::new();
        let daemon = stub_world(&world, true).await;
        let (_client, mut subscription) = follow(&daemon).await;

        let report = until(&mut subscription, |report| settled(report, CheckId::Git)).await;

        assert!(passes(&report, CheckId::Git));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_failing_install_shows_its_last_lines() {
        let world = World::new();
        let none = nothing(&world);
        let curl = program(
            &world.bin(),
            "curl",
            "echo 'curl: (22) The requested URL returned error: 404' >&2; exit 22",
        );
        let claude_id = CheckId::Harness(HarnessId::ClaudeCode);
        let daemon = world
            .daemon([&none, &none, &none], true, |config| {
                config.installs.curl = curl.clone();
            })
            .await;
        let (client, mut subscription) = follow(&daemon).await;
        until(&mut subscription, |report| settled(report, claude_id)).await;

        client
            .start_fix(
                Program::Harness(HarnessId::ClaudeCode),
                FixKind::Install,
                Way::Vendor,
            )
            .await
            .unwrap();
        let report = until(&mut subscription, |report| {
            run_of(report, Program::Harness(HarnessId::ClaudeCode))
                .is_some_and(|run| matches!(run.state, RunState::Failed { .. }))
        })
        .await;

        let run = run_of(&report, Program::Harness(HarnessId::ClaudeCode)).unwrap();
        let RunState::Failed { lines, .. } = &run.state else {
            unreachable!()
        };
        assert!(lines.iter().any(|line| line.contains("404")), "{lines:?}");
        world.no_sudo();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn stop_kills_an_install_and_its_children() {
        let world = World::new();
        let none = nothing(&world);
        let curl = program(
            &world.bin(),
            "curl",
            &format!(
                "echo $$ > \"{}\"; sleep 60",
                world.bin().join("curl.pid").display()
            ),
        );
        let claude_id = CheckId::Harness(HarnessId::ClaudeCode);
        let daemon = world
            .daemon([&none, &none, &none], true, |config| {
                config.installs.curl = curl.clone();
            })
            .await;
        let (client, mut subscription) = follow(&daemon).await;
        until(&mut subscription, |report| settled(report, claude_id)).await;
        client
            .start_fix(
                Program::Harness(HarnessId::ClaudeCode),
                FixKind::Install,
                Way::Vendor,
            )
            .await
            .unwrap();
        tokio::time::timeout(PATIENCE, async {
            while !world.bin().join("curl.pid").exists() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .unwrap();

        until(&mut subscription, |report| {
            run_of(report, Program::Harness(HarnessId::ClaudeCode)).is_some()
        })
        .await;

        client
            .stop_fix(Program::Harness(HarnessId::ClaudeCode))
            .await
            .unwrap();

        until(&mut subscription, |report| report.runs.is_empty()).await;
        let pid = fs::read_to_string(world.bin().join("curl.pid")).unwrap();
        until_gone(&pid, "installer").await;
        world.no_sudo();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn gh_installs_through_homebrew_when_it_is_found_and_git_by_xcode_select() {
        let world = World::new();
        let none = nothing(&world);
        let gh = world.bin().join("installed/gh");
        let git = world.bin().join("installed/git");
        let brewdir = world.bin().join("brew");
        program(
            &brewdir,
            "brew",
            &format!(
                "echo \"$*\" >> \"{log}\"\nmkdir -p \"{dir}\"\ncat > \"{gh}\" <<'FAKE'\n#!/bin/sh\ncase \"$1\" in --version) echo 'gh version 2.62.0 (2024-11-06)' ;; auth) exit 1 ;; esac\nFAKE\nchmod 755 \"{gh}\"",
                log = world.bin().join("brew.log").display(),
                dir = gh.parent().unwrap().display(),
                gh = gh.display(),
            ),
        );
        let xcode = program(
            &world.bin(),
            "xcode-select",
            &format!(
                "echo \"$*\" >> \"{log}\"\nsleep 0.3\nmkdir -p \"{dir}\"\ncat > \"{git}\" <<'FAKE'\n#!/bin/sh\necho 'git version 2.47.1'\nFAKE\nchmod 755 \"{git}\"",
                log = world.bin().join("xcode.log").display(),
                dir = git.parent().unwrap().display(),
                git = git.display(),
            ),
        );
        let daemon = world
            .daemon([&none, &none, &none], NO_HARNESSES, |config| {
                config.gh = gh.clone();
                config.git = git.clone();
                config.installs = Installs {
                    brew_directories: vec![brewdir.clone()],
                    xcode_select: xcode.clone(),
                    poll: Duration::from_millis(100),
                    ..Installs::default()
                };
            })
            .await;
        let (client, mut subscription) = follow(&daemon).await;
        until(&mut subscription, |report| {
            settled(report, CheckId::Git) && settled(report, CheckId::GhInstalled)
        })
        .await;
        assert!(!passes(&subscription.latest, CheckId::Git));
        assert!(!passes(&subscription.latest, CheckId::GhInstalled));

        client
            .start_fix(Program::Git, FixKind::Install, Way::Vendor)
            .await
            .unwrap();
        client
            .start_fix(Program::Gh, FixKind::Install, Way::Homebrew)
            .await
            .unwrap();
        until(&mut subscription, |report| {
            report.runs.is_empty()
                && passes(report, CheckId::Git)
                && passes(report, CheckId::GhInstalled)
        })
        .await;

        assert_eq!(
            fs::read_to_string(world.bin().join("brew.log"))
                .unwrap()
                .trim(),
            "install gh"
        );
        assert_eq!(
            fs::read_to_string(world.bin().join("xcode.log"))
                .unwrap()
                .trim(),
            "--install"
        );
        world.no_sudo();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_second_stop_during_the_wait_keeps_the_slot_so_no_second_download_starts() {
        let world = World::new();
        let none = nothing(&world);
        // GitHub that never answers: the download thread stays blocked, so the
        // job waits out its stop window with the slot still there.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let held = std::thread::spawn(move || listener.accept().map(|(socket, _)| socket));
        let daemon = world
            .daemon([&none, &none, &none], NO_HARNESSES, |config| {
                config.installs.gh_release = url.clone();
            })
            .await;
        let (client, mut subscription) = follow(&daemon).await;
        client
            .start_fix(Program::Gh, FixKind::Install, Way::Vendor)
            .await
            .unwrap();
        until(&mut subscription, |report| {
            run_of(report, Program::Gh).is_some()
        })
        .await;

        client.stop_fix(Program::Gh).await.unwrap();
        client.stop_fix(Program::Gh).await.unwrap();
        let again = client
            .start_fix(Program::Gh, FixKind::Install, Way::Vendor)
            .await;

        assert!(again.is_err(), "a second download started beside the first");
        drop(held);
        world.no_sudo();
    }
}
