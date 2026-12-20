//! `ensemblr setup`, `ensemblr diagnostics` and `ensemblr open-in`
//! (phase 15, Builder B). Checks and problems print as their codes, the
//! one English every code has (ADR 0115).

use std::fmt::Write as _;
use std::time::Duration;

use ensemblr_client::settings::{AppFacts, Followed, LaunchEnv};
use ensemblr_client::{Client, ClientError};
use ensemblr_core::setup::{Check, CheckId, CheckState, Fix, SetupReport};
use serde_json::Value;

use crate::refs::WorkspaceRef;
use crate::{CliError, json, out};

/// How long `setup` waits for running checks to finish.
const PATIENCE: Duration = Duration::from_secs(30);

/// What a launched program takes from this terminal's session.
const DISPLAY_VARIABLES: [&str; 4] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
];

/// Prints `client`'s Setup checks, refreshing them with `recheck`, as JSON when
/// `json` is true. Rechecks await fresh timestamps for retained passing forge checks.
/// Plain reads print the latest report on timeout; rechecks return a timeout error.
/// Returns connection, serialization, output or recheck timeout errors on failure.
pub(crate) async fn setup(client: &Client, recheck: bool, json: bool) -> Result<(), CliError> {
    setup_before(
        client,
        recheck,
        json,
        tokio::time::Instant::now() + PATIENCE,
        out,
    )
    .await
}

/// Writes `client`'s checks through `write` as JSON when `json`, refreshing them when `recheck`.
/// Plain reads print the latest report at `deadline`; incomplete rechecks return a timeout.
/// Returns connection, serialization or output errors when those operations fail.
async fn setup_before(
    client: &Client,
    recheck: bool,
    json: bool,
    deadline: tokio::time::Instant,
    write: impl FnOnce(&str) -> Result<(), CliError>,
) -> Result<(), CliError> {
    let mut subscription = client.subscribe_setup().await?;
    let mut report = subscription.current().clone();
    let retained = report
        .checks
        .iter()
        .filter(|check| recheck && check.id.forge().is_some() && check.state.passes())
        .map(|check| (check.id, check.checked_at_ms))
        .collect::<Vec<_>>();
    if recheck {
        client.recheck_setup(None).await?;
    }
    let mut waiting = recheck || running(&report);
    while waiting {
        match tokio::time::timeout_at(deadline, subscription.next()).await {
            Ok(Ok(Followed::Changed(now) | Followed::Resubscribed(now))) => {
                waiting = running(&now)
                    || now
                        .checks
                        .iter()
                        .any(|check| retained.contains(&(check.id, check.checked_at_ms)));
                report = now;
            }
            Ok(Ok(Followed::Disconnected)) => return Err(ClientError::Disconnected.into()),
            Ok(Err(error)) => return Err(error.into()),
            Err(_) if recheck => return Err(CliError::SetupTimedOut),
            Err(_) => waiting = false,
        }
    }
    if json {
        write(&json::pretty(&report)?)
    } else {
        write(&render(&report))
    }
}

fn running(report: &SetupReport) -> bool {
    report
        .checks
        .iter()
        .any(|check| check.state == CheckState::Running)
}

/// Returns `report` as lines: whether Ensemblr is ready, then each check with
/// its problem, facts and fixes. Unused forges show neutral rows without recovery.
fn render(report: &SetupReport) -> String {
    let mut text = String::new();
    let ready = if report.ready {
        "ready: a Harness is ready"
    } else {
        "not ready: no Harness is ready"
    };
    let _ = writeln!(text, "{ready}");
    for check in report
        .checks
        .iter()
        .filter(|check| check.relevant || check.id.forge().is_some())
    {
        let unused = !check.relevant;
        let _ = writeln!(
            text,
            "{:<8} {}{}",
            if unused {
                "not used"
            } else {
                state(&check.state)
            },
            name(check.id),
            if unused {
                String::new()
            } else {
                problem(check)
            }
        );
        if unused {
            continue;
        }
        for fact in &check.facts {
            if let Some(detail) = fact_line(fact) {
                let _ = writeln!(text, "         {detail}");
            }
        }
        for fix in &check.fixes {
            let _ = writeln!(text, "         {}", fix_line(fix));
        }
    }
    text.trim_end().to_owned()
}

/// Returns a readable detail for `fact`, omitting facts without a CLI presentation.
fn fact_line(fact: &ensemblr_core::setup::Fact) -> Option<String> {
    use ensemblr_core::setup::{Fact, TokenSource};
    match fact {
        Fact::Version(version) => Some(format!("version: {version}")),
        Fact::Program(program) => Some(format!("program: {}", program.display())),
        Fact::GitProtocol(protocol) => Some(format!("git protocol: {protocol}")),
        Fact::Account(account) => Some(format!("account: {account}")),
        Fact::Accounts(accounts) => Some(
            accounts
                .iter()
                .map(|account| {
                    let source = match &account.source {
                        TokenSource::Stored => "stored".to_owned(),
                        TokenSource::Environment { variable } => format!("environment: {variable}"),
                    };
                    format!(
                        "{}: {} ({source})",
                        account.host,
                        account.user.as_deref().unwrap_or("unknown")
                    )
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        _ => None,
    }
}

const fn state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Pending => "pending",
        CheckState::Running => "running",
        CheckState::Passed => "passed",
        CheckState::Warning(_) => "warning",
        CheckState::Failed(_) => "failed",
    }
}

fn name(id: CheckId) -> String {
    match id {
        CheckId::Config => "config.json".to_owned(),
        CheckId::Store => "store".to_owned(),
        CheckId::Root => "root".to_owned(),
        CheckId::Shell => "login shell".to_owned(),
        CheckId::Keyring => "keyring".to_owned(),
        CheckId::Git => "git".to_owned(),
        CheckId::GhInstalled => "gh installed".to_owned(),
        CheckId::GhSignedIn => "gh signed in".to_owned(),
        CheckId::GlabInstalled => "glab installed".to_owned(),
        CheckId::GlabSignedIn => "glab signed in".to_owned(),
        CheckId::Harness(harness) => harness.word().to_owned(),
        CheckId::Kaneo => "kaneo".to_owned(),
        CheckId::Linear => "linear".to_owned(),
    }
}

/// `: <code>` for a check that warns or fails, with the Harness's own.
fn problem(check: &Check) -> String {
    let state = serde_json::to_value(&check.state).unwrap_or(Value::Null);
    let code = |path: &str| state.pointer(path).and_then(Value::as_str);
    match (code("/problem/code"), code("/problem/problem/problem")) {
        (Some(_), Some(inner)) => format!(": {inner}"),
        (Some(code), None) => format!(": {code}"),
        _ => String::new(),
    }
}

fn fix_line(fix: &Fix) -> String {
    match fix {
        Fix::Copy { command } => format!("run: {command}"),
        Fix::OpenUrl { url } => format!("see: {url}"),
        Fix::OpenPane { pane } => format!("open Settings: {pane:?}"),
        Fix::OpenFile { path } => format!("open: {}", path.display()),
        Fix::ChooseExecutable { harness } => {
            format!(
                "or set its program: ensemblr config set repositoryDefaults.{}ExecutablePath …",
                program_key(*harness)
            )
        }
        Fix::ChooseRoot => "choose another root in Settings, General".to_owned(),
        // The CLI runs neither: it prints the command to take (ADR 0199).
        Fix::Install { copy, .. } | Fix::SignIn { copy, .. } => format!("run: {copy}"),
    }
}

const fn program_key(harness: ensemblr_core::HarnessId) -> &'static str {
    match harness {
        ensemblr_core::HarnessId::Codex => "codex",
        ensemblr_core::HarnessId::Pi => "pi",
        ensemblr_core::HarnessId::ClaudeCode | ensemblr_core::HarnessId::Fake => "claude",
    }
}

/// Prints the diagnostics bundle, or with `save` where it was saved.
pub(crate) async fn diagnostics(client: &Client, save: bool) -> Result<(), CliError> {
    let display = if cfg!(target_os = "macos") {
        Some("macos")
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Some("wayland")
    } else if std::env::var_os("DISPLAY").is_some() {
        Some("x11")
    } else {
        None
    };
    let app = AppFacts {
        version: concat!("ensemblr-cli ", env!("CARGO_PKG_VERSION")).to_owned(),
        display: display.map(str::to_owned),
        chrome: "cli".to_owned(),
        scale_percent: 100,
        window_width: 0,
        window_height: 0,
        reduce_motion: false,
        increase_contrast: false,
        palette: "default".to_owned(),
    };
    let bundle = client.diagnostics_bundle(app).await?;
    if save {
        out(&bundle.saved.display().to_string())
    } else {
        out(bundle.text.trim_end())
    }
}

/// Opens `workspace` in `target`, or lists the targets.
pub(crate) async fn open_in(
    client: &Client,
    workspace: &WorkspaceRef,
    target: Option<String>,
) -> Result<(), CliError> {
    let workspace = workspace.resolve(client).await?;
    let Some(target) = target else {
        let targets = client.list_open_targets(false).await?;
        let mut text = String::new();
        for found in &targets.targets {
            let primary = if targets.primary.as_deref() == Some(found.id.as_str()) {
                "*"
            } else {
                " "
            };
            let _ = writeln!(
                text,
                "{primary} {:<36} {:<12} {}",
                found.id,
                format!("{:?}", found.kind).to_lowercase(),
                found.name
            );
        }
        if targets.targets.is_empty() {
            eprintln!("No editor, terminal or file manager was found.");
            return Ok(());
        }
        return out(text.trim_end());
    };
    let launch = LaunchEnv {
        activation_token: std::env::var("XDG_ACTIVATION_TOKEN").ok(),
        display: DISPLAY_VARIABLES
            .iter()
            .filter_map(|name| Some(((*name).to_owned(), std::env::var(name).ok()?)))
            .collect(),
    };
    client.open_in(workspace, None, target, launch).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::setup::{
        Check, CheckId, CheckProblem, CheckState, Fix, HarnessProblem, Program, Role, SetupReport,
        Step, Way,
    };

    use super::render;

    /// Checks an unfinished recheck reports a timeout instead of returning retained passing evidence.
    #[tokio::test]
    async fn a_recheck_deadline_returns_a_timeout_error() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt as _;
        use std::time::Duration;

        use ensemblr_client::{Client, settings::Followed};
        use ensemblr_core::paths::Places;
        use ensemblr_daemon::{Config, Daemon};

        let directory = tempfile::tempdir().unwrap();
        let gh = directory.path().join("gh");
        fs::write(
            &gh,
            r#"#!/bin/sh
here="$(dirname "$0")"
case "$1" in
--version) echo 'gh version 2.62.0' ;;
config) echo https ;;
auth)
    if [ -f "$here/recheck" ]; then
        while [ ! -f "$here/release" ]; do sleep 0.01; done
        exit 1
    fi
    echo 'Logged in to github.com account octocat' ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let daemon = Daemon::start(Config {
            gh,
            glab: directory.path().join("missing-glab"),
            harnesses: false,
            ..Config::new(Places::under(&directory.path().join("places")))
        })
        .await
        .unwrap();
        let client = Client::connect(daemon.socket(), "setup timeout test")
            .await
            .unwrap();
        let mut subscription = client.subscribe_setup().await.unwrap();
        tokio::time::timeout(Duration::from_secs(20), async {
            let mut report = subscription.current().clone();
            while !report
                .checks
                .iter()
                .any(|check| check.id == CheckId::GhSignedIn && check.state == CheckState::Passed)
            {
                match subscription.next().await.unwrap() {
                    Followed::Changed(now) | Followed::Resubscribed(now) => report = now,
                    Followed::Disconnected => panic!("timeout test disconnected"),
                }
            }
        })
        .await
        .unwrap();
        fs::write(directory.path().join("recheck"), "").unwrap();
        let deadline = tokio::time::Instant::now() + Duration::from_millis(100);
        let error = super::setup_before(&client, true, true, deadline, crate::out)
            .await
            .unwrap_err();
        fs::write(directory.path().join("release"), "").unwrap();
        assert!(matches!(error, crate::CliError::SetupTimedOut));
        assert!(
            error
                .to_string()
                .contains("timed out waiting for setup checks")
        );
        daemon.shutdown().await;
    }

    /// Checks plain text and JSON reads succeed at the deadline while a startup probe is running.
    #[tokio::test]
    async fn a_plain_read_deadline_prints_the_latest_running_report() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt as _;
        use std::time::Duration;

        use ensemblr_client::Client;
        use ensemblr_core::paths::Places;
        use ensemblr_daemon::{Config, Daemon};

        let directory = tempfile::tempdir().unwrap();
        let gh = directory.path().join("gh");
        fs::write(
            &gh,
            r#"#!/bin/sh
here="$(dirname "$0")"
case "$1" in
--version) echo 'gh version 2.62.0' ;;
config) echo https ;;
auth)
    touch "$here/probing"
    while [ ! -f "$here/release" ]; do sleep 0.01; done
    echo 'Logged in to github.com account octocat' ;;
esac
"#,
        )
        .unwrap();
        fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
        let daemon = Daemon::start(Config {
            gh,
            glab: directory.path().join("missing-glab"),
            harnesses: false,
            ..Config::new(Places::under(&directory.path().join("places")))
        })
        .await
        .unwrap();
        tokio::time::timeout(Duration::from_secs(20), async {
            while !directory.path().join("probing").exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let client = Client::connect(daemon.socket(), "plain setup timeout test")
            .await
            .unwrap();
        for json in [false, true] {
            let deadline = tokio::time::Instant::now() + Duration::from_millis(100);
            let mut output = String::new();
            let result = super::setup_before(&client, false, json, deadline, |text| {
                output.push_str(text);
                Ok(())
            })
            .await;
            assert!(result.is_ok(), "{result:?}");
            if json {
                let report: SetupReport = serde_json::from_str(&output).unwrap();
                assert!(
                    report
                        .checks
                        .iter()
                        .any(|check| check.id == CheckId::GhSignedIn
                            && check.state == CheckState::Running),
                    "{output}"
                );
            } else {
                assert!(output.contains("running  gh signed in"), "{output}");
            }
        }
        fs::write(directory.path().join("release"), "").unwrap();
        daemon.shutdown().await;
    }

    #[test]
    fn a_report_reads_as_its_codes_and_fixes() {
        let check = |id, state, fixes| Check {
            id,
            state,
            role: Role::Optional,
            fixes,
            facts: Vec::new(),
            checked_at_ms: None,
            relevant: true,
        };
        let report = SetupReport {
            ready: true,
            forge_ready: false,
            runs: Vec::new(),
            checks: vec![
                check(CheckId::Git, CheckState::Passed, Vec::new()),
                check(
                    CheckId::GhSignedIn,
                    CheckState::Failed(CheckProblem::GhSignedOut),
                    vec![Fix::Copy {
                        command: "gh auth login --hostname github.com".to_owned(),
                    }],
                ),
                check(
                    CheckId::Harness(HarnessId::Pi),
                    CheckState::Failed(CheckProblem::Harness {
                        problem: HarnessProblem::NotInstalled,
                    }),
                    Vec::new(),
                ),
            ],
        };

        assert_eq!(
            render(&report),
            "ready: a Harness is ready\n\
             passed   git\n\
             failed   gh signed in: gh_signed_out\n         \
             run: gh auth login --hostname github.com\n\
             failed   pi: not_installed"
        );
    }

    #[test]
    fn an_install_and_a_sign_in_print_as_the_command_to_run_and_run_nothing() {
        let step = |way, runs: &str| Step {
            way,
            runs: runs.to_owned(),
            from: "somewhere".to_owned(),
        };
        let report = SetupReport {
            ready: false,
            forge_ready: false,
            runs: Vec::new(),
            checks: vec![
                Check {
                    id: CheckId::GhInstalled,
                    state: CheckState::Failed(CheckProblem::GhMissing),
                    role: Role::Needed,
                    fixes: vec![Fix::Install {
                        program: Program::Gh,
                        ways: vec![step(Way::Homebrew, "brew install gh")],
                        copy: "brew install gh".to_owned(),
                    }],
                    facts: Vec::new(),
                    checked_at_ms: None,
                    relevant: true,
                },
                Check {
                    id: CheckId::Harness(HarnessId::ClaudeCode),
                    state: CheckState::Failed(CheckProblem::Harness {
                        problem: HarnessProblem::NotSignedIn,
                    }),
                    role: Role::Needed,
                    fixes: vec![Fix::SignIn {
                        program: Program::Harness(HarnessId::ClaudeCode),
                        ways: vec![step(Way::Vendor, "claude auth login --claudeai")],
                        copy: "claude auth login".to_owned(),
                    }],
                    facts: Vec::new(),
                    checked_at_ms: None,
                    relevant: true,
                },
            ],
        };

        let text = render(&report);

        assert!(text.contains("run: brew install gh"), "{text}");
        assert!(text.contains("run: claude auth login"), "{text}");
    }

    /// Checks unused forge rows stay visible without failure codes or recovery commands.
    #[test]
    fn unused_forges_print_neutral_rows_without_recovery() {
        let check = |id, relevant| Check {
            id,
            state: CheckState::Passed,
            role: Role::Optional,
            fixes: Vec::new(),
            facts: Vec::new(),
            checked_at_ms: None,
            relevant,
        };
        let report = SetupReport {
            ready: true,
            forge_ready: true,
            runs: Vec::new(),
            checks: vec![
                check(CheckId::GhInstalled, true),
                Check {
                    state: CheckState::Failed(CheckProblem::GlabMissing),
                    fixes: vec![Fix::Copy {
                        command: "install glab".into(),
                    }],
                    ..check(CheckId::GlabInstalled, false)
                },
                check(CheckId::GlabSignedIn, false),
            ],
        };

        let text = render(&report);

        assert!(text.contains("gh"), "{text}");
        assert!(text.contains("not used glab installed"), "{text}");
        assert!(text.contains("not used glab signed in"), "{text}");
        assert!(!text.contains("install glab"), "{text}");
        assert!(!text.contains("glab_missing"), "{text}");
    }
}
