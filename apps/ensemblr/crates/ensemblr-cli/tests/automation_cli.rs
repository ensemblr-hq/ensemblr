//! `ensemblr automation …` and `ensemblr workspace create --linear`, against
//! a scripted daemon that answers each request from a function and records
//! what the CLI sent.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use std::time::Duration;

use ensemblr_core::automation::interval::{Cause, Span};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::LinearIssueId;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectName};
use ensemblr_protocol::frame::{read_message, write_message};
use ensemblr_protocol::handshake::{Hello, HelloReply};
use ensemblr_protocol::{
    AutomationFailure, AutomationList, AutomationRequest, AutomationResponse, AutomationRunView,
    AutomationView, ClientFrame, Failure, IntegrationsFailure, IntegrationsResponse, Outcome,
    PROTOCOL_VERSION, ProjectInfo, Request, Response, RunOutcome, ServerFrame, SourceRequest,
};
use tokio::net::UnixListener;
use tokio::process::Command;
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(20);

/// The Project every test names.
const PROJECT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";

/// A Linear account.
const ACCOUNT: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000b1";

/// A Linear issue.
const ISSUE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

/// An automation's run.
const RUN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";

/// The scripted daemon's answer to `request`.
type Answer = Box<dyn Fn(&Request) -> Outcome + Send>;

/// Starts a daemon on `socket` that answers one connection with `answer`
/// and returns every request it saw once the CLI disconnects.
fn scripted(socket: &Path, answer: Answer) -> JoinHandle<Vec<Request>> {
    let listener = UnixListener::bind(socket).unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let _: Hello = read_message(&mut stream).await.unwrap().unwrap();
        write_message(
            &mut stream,
            &HelloReply::Welcome {
                protocol: PROTOCOL_VERSION,
                daemon: "test".to_owned(),
                cutover_review_pending: false,
            },
        )
        .await
        .unwrap();
        let mut seen = Vec::new();
        while let Ok(Some(frame)) = read_message::<ClientFrame, _>(&mut stream).await {
            let outcome = answer(&frame.request);
            seen.push(frame.request);
            write_message(
                &mut stream,
                &ServerFrame::Response {
                    id: frame.id,
                    outcome,
                },
            )
            .await
            .unwrap();
        }
        seen
    })
}

/// Runs `ensemblr --socket <socket> <arguments>`.
async fn ensemblr(socket: &Path, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr"));
    for (name, _) in std::env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"ENSEMBLR_") {
            command.env_remove(name);
        }
    }
    command
        .arg("--socket")
        .arg(socket)
        .args(arguments)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    timeout(PATIENCE, command.output()).await.unwrap().unwrap()
}

/// What the CLI printed on standard output.
///
/// # Arguments
///
/// * `output` - The finished CLI process.
///
/// # Returns
///
/// The text, lossily decoded.
fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// What the CLI printed on standard error.
///
/// # Arguments
///
/// * `output` - The finished CLI process.
///
/// # Returns
///
/// The text, lossily decoded.
fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The Project the CLI resolves `--project demo` to.
fn project() -> ProjectInfo {
    ProjectInfo {
        id: PROJECT.parse().unwrap(),
        name: ProjectName::new("demo").unwrap(),
        remote: None,
        path: PathBuf::from("/tmp/root/repos/demo"),
        cloned: false,
        origin: None,
        origin_url: None,
        forge: None,
    }
}

/// A run of `nightly` that ended as `outcome`.
fn run(outcome: RunOutcome, exit_code: Option<i32>) -> AutomationRunView {
    AutomationRunView {
        id: RUN.parse::<AutomationRunId>().unwrap(),
        automation: "nightly".parse().unwrap(),
        cause: Cause::Interval,
        outcome,
        queued_at: 1_766_239_500_000,
        started_at: Some(1_766_239_500_000),
        ended_at: Some(1_766_239_560_000),
        exit_code,
        reason: None,
    }
}

/// The declared automation `nightly` in `state`.
fn view(state: AutomationState, latest: Option<AutomationRunView>) -> AutomationView {
    AutomationView {
        name: "nightly".parse::<AutomationName>().unwrap(),
        command: "cargo xtask nightly --all".to_owned(),
        every: Span::parse("6h").unwrap(),
        timeout: Span::parse("20m").unwrap(),
        state,
        enabled_at: None,
        last_fired_at: None,
        next_due_at: Some(1_766_261_100_000),
        latest,
    }
}

/// The Project's list holding `automation`.
fn list(automation: AutomationView) -> AutomationList {
    AutomationList {
        project: PROJECT.parse().unwrap(),
        automations: vec![automation],
        busy: false,
        fetch_error: None,
    }
}

/// The scripted answer to the Project lookup, or `other` for anything else.
fn answer_with(other: impl Fn(&Request) -> Outcome + Send + 'static) -> Answer {
    Box::new(move |request| match request {
        Request::ListProjects => Outcome::Ok(Response::Projects {
            projects: vec![project()],
        }),
        request => other(request),
    })
}

/// A successful automation answer.
fn ok(response: AutomationResponse) -> Outcome {
    Outcome::Ok(Response::Automation(response))
}

/// A refused automation request.
fn refused(failure: AutomationFailure) -> Outcome {
    Outcome::Err(Failure::Automation(failure))
}

#[tokio::test]
async fn automation_list_prints_state_next_due_and_latest_run() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let failing = view(
        AutomationState::Failing,
        Some(run(RunOutcome::Failed, Some(2))),
    );
    let daemon = scripted(
        &socket,
        answer_with(move |_| ok(AutomationResponse::Listed(list(failing.clone())))),
    );

    let output = ensemblr(&socket, &["automation", "list", "--project", "demo"]).await;

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    for expected in ["nightly", "failing", "6h", "2025-12-20", "failed", "exit 2"] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
    drop(daemon);
}

#[tokio::test]
async fn automation_list_json_prints_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let failing = view(AutomationState::Failing, None);
    let _daemon = scripted(
        &socket,
        answer_with(move |_| ok(AutomationResponse::Listed(list(failing.clone())))),
    );

    let output = ensemblr(
        &socket,
        &["automation", "list", "--project", "demo", "--json"],
    )
    .await;

    assert!(
        stdout(&output).contains("\"state\": \"failing\""),
        "{}",
        stdout(&output)
    );
}

#[tokio::test]
async fn automation_enable_shows_the_command_and_enables() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let daemon = scripted(
        &socket,
        answer_with(|request| match request {
            Request::Automation(AutomationRequest::Refresh { .. }) => ok(
                AutomationResponse::Listed(list(view(AutomationState::Off, None))),
            ),
            _ => ok(AutomationResponse::Enabled {
                automation: Box::new(view(AutomationState::On, None)),
            }),
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "enable", "nightly", "--project", "demo"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("cargo xtask nightly --all"), "{text}");
    assert!(text.contains("nightly is on"), "{text}");
    let seen = daemon.await.unwrap();
    assert!(
        seen.iter().any(|request| matches!(
            request,
            Request::Automation(AutomationRequest::Enable { command, .. })
                if command == "cargo xtask nightly --all"
        )),
        "{seen:?}"
    );
}

#[tokio::test]
async fn automation_enable_refuses_a_command_that_changed() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|request| match request {
            Request::Automation(AutomationRequest::Refresh { .. }) => ok(
                AutomationResponse::Listed(list(view(AutomationState::Off, None))),
            ),
            _ => refused(AutomationFailure::CommandChanged {
                automation: "nightly".parse().unwrap(),
            }),
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "enable", "nightly", "--project", "demo"],
    )
    .await;

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("command changed"),
        "{}",
        stderr(&output)
    );
    assert!(!stdout(&output).contains("is on"), "{}", stdout(&output));
}

#[tokio::test]
async fn automation_disable_turns_it_off() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            ok(AutomationResponse::Disabled {
                automation: Box::new(view(AutomationState::Off, None)),
            })
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "disable", "nightly", "--project", "demo"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("nightly is off"),
        "{}",
        stdout(&output)
    );
}

#[tokio::test]
async fn automation_disable_of_an_undeclared_automation_says_it_is_off() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            refused(AutomationFailure::Unknown {
                automation: "nightly".parse().unwrap(),
            })
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "disable", "nightly", "--project", "demo"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("nightly is off: the Project's settings don't declare it."),
        "{}",
        stdout(&output)
    );
}

#[tokio::test]
async fn automation_run_now_is_refused_while_off_and_says_how_to_enable() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            refused(AutomationFailure::Off {
                automation: "nightly".parse().unwrap(),
            })
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "run-now", "nightly", "--project", "demo"],
    )
    .await;

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let text = stderr(&output);
    assert!(text.contains("nightly is off"), "{text}");
    assert!(
        text.contains("ensemblr automation enable --project") && text.contains(" -- nightly"),
        "{text}"
    );
}

#[tokio::test]
async fn automation_enable_on_a_project_that_never_fetched_discovers_through_refresh() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let daemon = scripted(
        &socket,
        answer_with(|request| match request {
            Request::Automation(AutomationRequest::List { .. }) => {
                ok(AutomationResponse::Listed(AutomationList {
                    automations: Vec::new(),
                    ..list(view(AutomationState::Off, None))
                }))
            }
            Request::Automation(AutomationRequest::Refresh { .. }) => ok(
                AutomationResponse::Listed(list(view(AutomationState::Off, None))),
            ),
            _ => ok(AutomationResponse::Enabled {
                automation: Box::new(view(AutomationState::On, None)),
            }),
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "enable", "--project", "demo", "--", "nightly"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("nightly is on"),
        "{}",
        stdout(&output)
    );
    let seen = daemon.await.unwrap();
    assert!(
        seen.iter().any(|request| matches!(
            request,
            Request::Automation(AutomationRequest::Refresh { .. })
        )),
        "{seen:?}"
    );
}

#[tokio::test]
async fn automation_enable_reports_the_initial_fetch_failure() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            ok(AutomationResponse::Listed(AutomationList {
                automations: Vec::new(),
                fetch_error: Some("could not reach origin".to_owned()),
                ..list(view(AutomationState::Off, None))
            }))
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "enable", "--project", "demo", "--", "nightly"],
    )
    .await;

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("could not reach origin"),
        "{}",
        stderr(&output)
    );
}

#[tokio::test]
async fn automation_enable_reports_a_failed_refresh_when_the_name_is_not_in_a_partial_list() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            ok(AutomationResponse::Listed(AutomationList {
                fetch_error: Some("couldn't fetch the branch main".to_owned()),
                ..list(view(AutomationState::On, None))
            }))
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "enable", "--project", "demo", "--", "weekly"],
    )
    .await;

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(
        stderr(&output).contains("couldn't fetch the branch main"),
        "{}",
        stderr(&output)
    );
    assert!(
        !stderr(&output).contains("is declared"),
        "{}",
        stderr(&output)
    );
}

#[tokio::test]
async fn automation_log_prints_the_latest_runs_log() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let _daemon = scripted(
        &socket,
        answer_with(|_| {
            ok(AutomationResponse::Log {
                run: run(RunOutcome::Failed, Some(2)),
                text: "building\nerror: boom\n".to_owned(),
                truncated: true,
            })
        }),
    );

    let output = ensemblr(
        &socket,
        &["automation", "log", "nightly", "--project", "demo"],
    )
    .await;

    assert!(output.status.success(), "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.starts_with("failed "), "{text}");
    assert!(text.contains("exit 2"), "{text}");
    assert!(text.contains("the log is cut"), "{text}");
    assert!(text.contains("error: boom"), "{text}");
}

#[tokio::test]
async fn workspace_create_linear_with_zero_one_and_two_matching_accounts() {
    let account = ACCOUNT.parse().unwrap();
    let cases: [(&str, Outcome); 3] = [
        (
            "zero",
            Outcome::Err(Failure::Integrations(IntegrationsFailure::LinearNotFound {
                issue: "TSC-419".to_owned(),
            })),
        ),
        (
            "one",
            Outcome::Ok(Response::Integrations(
                IntegrationsResponse::LinearIssueResolved {
                    account,
                    issue: LinearIssueId::new(ISSUE),
                },
            )),
        ),
        (
            "two",
            Outcome::Err(Failure::Integrations(
                IntegrationsFailure::LinearAmbiguousAccount {
                    accounts: vec![account, ACCOUNT.replace("b1", "b2").parse().unwrap()],
                },
            )),
        ),
    ];
    for (case, resolved) in cases {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("d.sock");
        let daemon = scripted(
            &socket,
            answer_with(move |request| match request {
                Request::Integrations(_) => resolved.clone(),
                _ => Outcome::Err(Failure::Integrations(
                    IntegrationsFailure::LinearNotConnected,
                )),
            }),
        );

        let output = ensemblr(
            &socket,
            &["workspace", "create", "demo", "--linear", "TSC-419"],
        )
        .await;

        assert_eq!(output.status.code(), Some(1), "{case}: {}", stderr(&output));
        let seen = daemon.await.unwrap();
        let created = seen.iter().find_map(|request| match request {
            Request::CreateWorkspace(new) => Some(new.source.clone()),
            _ => None,
        });
        match case {
            "one" => assert_eq!(
                created,
                Some(SourceRequest::LinearIssue {
                    account,
                    issue: LinearIssueId::new(ISSUE)
                })
            ),
            "zero" => {
                assert!(created.is_none(), "{seen:?}");
                assert!(
                    stderr(&output).contains("no connected Linear account has"),
                    "{}",
                    stderr(&output)
                );
            }
            _ => {
                assert!(created.is_none(), "{seen:?}");
                assert!(
                    stderr(&output).contains("more than one Linear account"),
                    "{}",
                    stderr(&output)
                );
            }
        }
    }
}

#[tokio::test]
async fn workspace_create_linear_conflicts_with_branch_pr_and_issue_flags() {
    let directory = tempfile::tempdir().unwrap();
    let socket = directory.path().join("d.sock");
    let listener = UnixListener::bind(&socket).unwrap();

    for other in [["--branch", "main"], ["--pr", "7"], ["--issue", "7"]] {
        let mut arguments = vec!["workspace", "create", "demo", "--linear", "TSC-419"];
        arguments.extend(other);

        let output = ensemblr(&socket, &arguments).await;

        assert_eq!(
            output.status.code(),
            Some(2),
            "{other:?}: {}",
            stderr(&output)
        );
    }
    let connected = timeout(Duration::from_millis(200), listener.accept()).await;
    assert!(connected.is_err(), "the CLI connected");
}
