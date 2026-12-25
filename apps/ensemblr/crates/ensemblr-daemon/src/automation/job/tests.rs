//! An automation's job: its lane, its environment and token, its agent mark,
//! its log's redaction and its timeout (ADR 0250, 0251).

use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_core::automation::AutomationName;
use ensemblr_core::automation::declaration::command_fingerprint;
use ensemblr_core::automation::interval::Span;
use ensemblr_core::integrations::SecretScope;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{AutomationRunId, ProjectId};
use ensemblr_protocol::{IntegrationsRequest, JobState, JobView, SecretValue};
use ensemblr_secrets::Store;
use tokio::time::{sleep, timeout};

use super::AutomationSubmit;
use crate::compute_queue::{self, Finished, Progress, Submit, cancel, report};
use crate::control::ops::workspace::tests::fixture::Fixture;

const PATIENCE: Duration = Duration::from_secs(60);

/// How long a job that should end at once may take to.
const PROMPTLY: Duration = Duration::from_secs(10);

/// The Project `fixture`'s Workspace belongs to.
fn project_of(fixture: &Fixture) -> ProjectId {
    fixture
        .shared
        .state
        .records()
        .workspaces
        .get(&fixture.workspace)
        .unwrap()
        .workspace
        .project
}

/// A folder of `fixture` the commands write their evidence in.
fn evidence(fixture: &Fixture) -> PathBuf {
    let folder = fixture.temp.path().join("evidence");
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// [`approved`] with the control server listening, which a run needs to
/// start.
fn automation(fixture: &Fixture, name: &str, command: &str, seconds: u64) -> AutomationSubmit {
    listening(fixture);
    approved(fixture, name, command, seconds)
}

/// An automation named `name` running `command`, which the user turned on
/// with that command and which is cancelled after `seconds`, in the
/// Project's checkout with a log under `fixture`.
///
/// # Panics
///
/// When the approval can't be stored or the log folder can't be made.
fn approved(fixture: &Fixture, name: &str, command: &str, seconds: u64) -> AutomationSubmit {
    let submit = unapproved(fixture, name, command, seconds);
    crate::automation::store::enable(
        &mut fixture.shared.state.store(),
        submit.project,
        submit.automation,
        command_fingerprint(command),
        0,
    )
    .unwrap();
    submit
}

/// [`approved`] without the user's approval.
///
/// # Panics
///
/// When the Project is unknown, the automation's name is invalid, the span
/// is out of range or the log folder can't be made.
fn unapproved(fixture: &Fixture, name: &str, command: &str, seconds: u64) -> AutomationSubmit {
    let project = project_of(fixture);
    let checkout = fixture
        .shared
        .state
        .records()
        .projects
        .get(&project)
        .unwrap()
        .place
        .path
        .clone();
    let run = AutomationRunId::from_uuid(uuid::Uuid::now_v7());
    let logs = fixture.temp.path().join("automation-logs");
    std::fs::create_dir_all(&logs).unwrap();
    AutomationSubmit {
        project,
        automation: AutomationName::new(name).unwrap(),
        run,
        command: command.to_owned(),
        settings: std::sync::Arc::default(),
        checkout,
        timeout: Span::from_secs(seconds).unwrap(),
        log: logs.join(format!("{run}.log")),
    }
}

/// A command that writes `variables` and the token as the evidence, atomically,
/// then stays until it is stopped.
fn show_environment(evidence: &Path) -> String {
    let folder = evidence.display();
    format!(
        "printf '%s\\n' \"$ENSEMBLR_CONTROL_URL\" \"$ENSEMBLR_PROJECT_ID\" \"$ENSEMBLR_AUTOMATION\" \"$ENSEMBLR_AGENT\" > '{folder}/vars.tmp' \
         && printf %s \"$ENSEMBLR_CONTROL_TOKEN\" > '{folder}/token.tmp' \
         && mv '{folder}/token.tmp' '{folder}/token' && mv '{folder}/vars.tmp' '{folder}/vars' \
         && exec sleep 60"
    )
}

/// The text of `path` once the file exists and says something.
async fn text_of(path: &Path) -> String {
    timeout(PATIENCE, async {
        loop {
            if let Ok(text) = std::fs::read_to_string(path)
                && !text.is_empty()
            {
                return text;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("{} never appeared", path.display()))
}

/// Starts the control server of `fixture`'s daemon, which an automation's
/// token and URL need.
fn listening(fixture: &Fixture) {
    if crate::control::server::endpoint(&fixture.shared).is_none() {
        crate::control::server::started(&fixture.shared);
    }
}

/// Whether the control server still accepts `token`.
fn accepted(fixture: &Fixture, token: &str) -> bool {
    crate::control::server::registry(&fixture.shared)
        .resolve(token)
        .is_some()
}

/// Makes the Project's automation cache declare `name` with `command`, as a
/// fetch would, so a request about it finds it.
///
/// # Arguments
///
/// * `fixture` - the daemon.
/// * `project` - the Project.
/// * `name` - the automation.
/// * `command` - its command.
fn declare(fixture: &Fixture, project: ProjectId, name: &str, command: &str) {
    let text = format!(
        "[automations.{name}]\nevery = \"1m\"\ncommand = \"{command}\"\ntimeout = \"30s\"\n"
    );
    let parsed = ensemblr_core::settings::parse(&text);
    fixture.shared.automations.put_cached(
        project,
        crate::automation::Cached {
            declared: Some(std::sync::Arc::new(parsed.settings.automations.clone())),
            settings: Some(std::sync::Arc::new(parsed.settings)),
            fetch_error: None,
        },
    );
}

/// Queues `submitted` on `fixture`'s daemon and answers the job as it stands.
///
/// # Panics
///
/// When the queue refuses it.
fn queued(fixture: &Fixture, submitted: AutomationSubmit) -> JobView {
    super::submit(&fixture.shared, submitted).unwrap().0
}

/// Waits for `job`'s end.
async fn ended(fixture: &Fixture, job: JobId) -> Finished {
    timeout(PATIENCE, compute_queue::wait_finished(&fixture.shared, job))
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_job_waits_in_its_projects_lane_round_robin_with_workspaces() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    let evidence = evidence(&fixture);
    let order = evidence.display();
    let workspace_job = |label: &str, command: String| Submit {
        workspace: fixture.workspace,
        session: None,
        label: label.to_owned(),
        command,
        cwd: None,
        worktree: None,
        tree: None,
        mark: None,
    };
    let blocker = compute_queue::submit(
        shared,
        workspace_job(
            "W0",
            format!(
                "until [ -e '{order}/release' ]; do sleep 0.1; done; echo W0 >> '{order}/order'"
            ),
        ),
    )
    .await
    .unwrap();
    let mut waiting = Vec::new();
    for (label, automated) in [("A1", true), ("A2", true), ("W1", false), ("W2", false)] {
        let command = format!("echo {label} >> '{order}/order'");
        if automated {
            let submitted = automation(&fixture, &format!("nightly{label}"), &command, 60);
            waiting.push((true, queued(&fixture, submitted).id));
        } else {
            let job = compute_queue::submit(shared, workspace_job(label, command))
                .await
                .unwrap();
            waiting.push((false, job.id));
        }
    }
    std::fs::write(evidence.join("release"), "go").unwrap();

    timeout(PATIENCE, compute_queue::wait(shared, blocker.id))
        .await
        .unwrap()
        .unwrap();
    for (automated, job) in waiting {
        if automated {
            ended(&fixture, job).await;
        } else {
            timeout(PATIENCE, compute_queue::wait(shared, job))
                .await
                .unwrap()
                .unwrap();
        }
    }

    assert_eq!(
        std::fs::read_to_string(evidence.join("order")).unwrap(),
        "W0\nA1\nW1\nA2\nW2\n"
    );
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_gets_the_four_variables_and_the_agent_mark() {
    let fixture = Fixture::new().await;
    listening(&fixture);
    let evidence = evidence(&fixture);
    let submitted = automation(&fixture, "nightly", &show_environment(&evidence), 60);
    let (project, run, name, log) = (
        submitted.project,
        submitted.run,
        submitted.automation,
        submitted.log.clone(),
    );

    let job = queued(&fixture, submitted);
    let variables = text_of(&evidence.join("vars")).await;
    let token = text_of(&evidence.join("token")).await;

    let url = crate::control::server::endpoint(&fixture.shared)
        .unwrap()
        .url;
    let socket = fixture.shared.config.places.socket.display();
    assert_eq!(
        variables,
        format!("{url}\n{project}\nnightly\nautomation:{project}/{name}@{socket}\n")
    );
    assert_eq!(
        job.owner,
        JobOwner::Automation {
            project,
            automation: name
        }
    );
    assert_eq!(job.label, format!("automation {project}/{name}"));
    assert_eq!(job.session, None);
    assert_eq!(job.log, log.to_string_lossy());
    assert!(
        !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{token}"
    );
    let origin = crate::control::server::registry(&fixture.shared)
        .resolve(&token)
        .unwrap();
    assert_eq!(origin.automation(), Some(run));
    cancel(&fixture.shared, job.id).unwrap();
    ended(&fixture, job.id).await;
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_job_carries_the_agent_mark() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let folder = evidence.display();
    let command = format!(
        "sh -c \"echo \\$\\$ > '{folder}/pid.tmp' && mv '{folder}/pid.tmp' '{folder}/pid' && exec sleep 60\" & wait"
    );
    let submitted = automation(&fixture, "nightly", &command, 60);
    let (project, name) = (submitted.project, submitted.automation);

    let job = queued(&fixture, submitted);
    let pid: i32 = text_of(&evidence.join("pid")).await.trim().parse().unwrap();

    assert_eq!(
        crate::agent_mark::agent_of(&fixture.shared, Some(pid)).await,
        Some(format!("automation:{project}/{name}")),
        "a child of the run is turned away from the daemon's sockets"
    );
    cancel(&fixture.shared, job.id).unwrap();
    ended(&fixture, job.id).await;
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_is_revoked_when_the_run_ends() {
    let fixture = Fixture::new().await;
    listening(&fixture);
    let evidence = evidence(&fixture);
    let command = format!(
        "printf %s \"$ENSEMBLR_CONTROL_TOKEN\" > '{0}/token.tmp' && mv '{0}/token.tmp' '{0}/token'",
        evidence.display()
    );

    let job = queued(&fixture, automation(&fixture, "nightly", &command, 60));
    let end = ended(&fixture, job.id).await;

    let token = text_of(&evidence.join("token")).await;
    assert_eq!(end.state, JobState::Exited { code: Some(0) });
    assert!(!end.timed_out);
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_is_revoked_when_the_run_times_out() {
    let fixture = Fixture::new().await;
    listening(&fixture);
    let evidence = evidence(&fixture);
    let submitted = automation(&fixture, "nightly", &show_environment(&evidence), 2);

    let job = queued(&fixture, submitted);
    let token = text_of(&evidence.join("token")).await;
    assert!(accepted(&fixture, &token), "the token works while it runs");
    let end = ended(&fixture, job.id).await;

    assert!(end.timed_out);
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_is_revoked_when_the_run_is_cancelled() {
    let fixture = Fixture::new().await;
    listening(&fixture);
    let evidence = evidence(&fixture);
    let submitted = automation(&fixture, "nightly", &show_environment(&evidence), 60);

    let job = queued(&fixture, submitted);
    let token = text_of(&evidence.join("token")).await;
    assert!(accepted(&fixture, &token), "the token works while it runs");
    cancel(&fixture.shared, job.id).unwrap();
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_kills_the_run_and_marks_it_timed_out() {
    let fixture = Fixture::new().await;
    let submitted = automation(&fixture, "nightly", "exec sleep 60", 1);

    let job = queued(&fixture, submitted);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(end.timed_out);
    assert!(end.started_at.is_some() && end.ended_at.is_some());
    let known = report(&fixture.shared, job.id).unwrap();
    assert_eq!(known.view.state, JobState::Cancelled);
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_cancel_is_not_a_timeout() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{0}/started' && exec sleep 60", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);

    let job = queued(&fixture, submitted);
    wait_for_file(&evidence.join("started")).await;
    cancel(&fixture.shared, job.id).unwrap();
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(!end.timed_out);
    fixture.shared.close();
}

/// Waits until `path` exists.
async fn wait_for_file(path: &Path) {
    timeout(PATIENCE, async {
        while !path.exists() {
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_runs_log_has_secrets_redacted() {
    let fixture = Fixture::new().await;
    let shared = &fixture.shared;
    shared
        .integrations
        .keyring
        .replace_for_tests(Store::memory());
    crate::integrations::handle(
        shared,
        IntegrationsRequest::SetSecretRow {
            scope: SecretScope::Repository(project_of(&fixture)),
            name: "DEPLOY_KEY".to_owned(),
            value: SecretValue::new("sk-live-automation-9".to_owned()),
            only_here: None,
        },
    )
    .await
    .unwrap();
    let submitted = automation(
        &fixture,
        "nightly",
        "echo key=$DEPLOY_KEY; echo again sk-live-automation-9 >&2",
        60,
    );
    let log = submitted.log.clone();

    let job = queued(&fixture, submitted);
    let end = ended(&fixture, job.id).await;

    let text = std::fs::read_to_string(log).unwrap();
    assert_eq!(end.state, JobState::Exited { code: Some(0) });
    assert!(!text.contains("sk-live-automation-9"), "{text}");
    assert!(text.contains("key=[redacted:DEPLOY_KEY]\n"), "{text}");
    assert!(text.contains("again [redacted:DEPLOY_KEY]\n"), "{text}");
    shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_token_is_revoked_when_the_leader_exits_not_when_the_log_drains() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let folder = evidence.display();
    let command = format!(
        "printf %s \"$ENSEMBLR_CONTROL_TOKEN\" > '{folder}/token.tmp' && mv '{folder}/token.tmp' '{folder}/token'; (sleep 20 &) ; exit 0"
    );
    let submitted = automation(&fixture, "nightly", &command, 60);

    let job = queued(&fixture, submitted);
    let token = text_of(&evidence.join("token")).await;
    timeout(PATIENCE, async {
        while accepted(&fixture, &token) {
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the token outlived its leader while a child held the log open");

    assert!(
        matches!(
            report(&fixture.shared, job.id).unwrap().view.state,
            JobState::Running { .. }
        ),
        "the run was still draining its log"
    );
    ended(&fixture, job.id).await;
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_turned_off_while_it_waited_never_starts() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    listening(&fixture);
    let submitted = unapproved(&fixture, "nightly", &command, 60);

    let job = queued(&fixture, submitted);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(
        end.failure
            .is_some_and(|reason| reason.contains("turned off"))
    );
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_command_changed_after_it_was_approved_never_starts() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    listening(&fixture);
    let mut submitted = approved(&fixture, "nightly", "echo approved", 60);
    submitted.command = format!("touch '{}/started'", evidence.display());

    let job = queued(&fixture, submitted);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_without_a_control_server_fails_with_the_reason_before_it_starts() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    crate::control::server::stopping(&fixture.shared);
    let submitted = approved(&fixture, "nightly", &command, 60);

    let job = queued(&fixture, submitted);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Exited { code: None });
    assert!(end.failure.is_some_and(|reason| reason.contains("control")));
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_survives_the_queue_forgetting_the_job() {
    let fixture = Fixture::new().await;
    let first = automation(&fixture, "nightly", "exit 0", 60);
    let (job, mut progress) = super::submit(&fixture.shared, first).unwrap();
    ended(&fixture, job.id).await;

    for number in 0..60 {
        let quick = automation(&fixture, &format!("quick{number}"), "exit 0", 60);
        let quick = queued(&fixture, quick);
        ended(&fixture, quick.id).await;
    }

    assert!(
        report(&fixture.shared, job.id).is_none(),
        "the queue kept it"
    );
    let kept = timeout(PROMPTLY, progress.wait_for(Progress::is_finished))
        .await
        .unwrap()
        .unwrap()
        .clone();
    assert!(
        matches!(kept, Progress::Finished(end) if end.state == JobState::Exited { code: Some(0) })
    );
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disable_landing_while_a_job_prepares_starts_nothing() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);
    let (project, name) = (submitted.project, submitted.automation);
    declare(&fixture, project, "nightly", &command);
    let release = fixture.shared.automations.hold_preparation();

    let job = queued(&fixture, submitted);
    sleep(Duration::from_millis(300)).await;
    assert!(matches!(
        report(&fixture.shared, job.id).unwrap().view.state,
        JobState::Running { .. }
    ));
    crate::automation::handle(
        &fixture.shared,
        ensemblr_protocol::AutomationRequest::Disable {
            project,
            automation: name,
        },
    )
    .await
    .unwrap();
    release.notify_one();
    let end = timeout(
        PROMPTLY,
        compute_queue::wait_finished(&fixture.shared, job.id),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(end.state, JobState::Cancelled);
    assert!(
        end.failure
            .is_some_and(|reason| reason.contains("turned off"))
    );
    sleep(Duration::from_millis(300)).await;
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_during_a_blocked_preparation_ends_the_job_unstarted() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);
    let _held = fixture.shared.automations.hold_preparation();

    let job = queued(&fixture, submitted);
    sleep(Duration::from_millis(300)).await;
    cancel(&fixture.shared, job.id).unwrap();
    let end = timeout(
        PROMPTLY,
        compute_queue::wait_finished(&fixture.shared, job.id),
    )
    .await
    .expect("the cancel waited for the blocked preparation")
    .unwrap();

    assert_eq!(end.state, JobState::Cancelled);
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_while_a_job_waits_for_the_projects_gate_ends_it_unstarted() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);
    let gate = fixture.shared.automations.gate(submitted.project);
    let held = gate.lock_owned().await;

    let job = queued(&fixture, submitted);
    sleep(Duration::from_millis(500)).await;
    cancel(&fixture.shared, job.id).unwrap();
    let end = timeout(
        PROMPTLY,
        compute_queue::wait_finished(&fixture.shared, job.id),
    )
    .await
    .expect("the cancel waited for the gate")
    .unwrap();
    drop(held);

    assert_eq!(end.state, JobState::Cancelled);
    assert!(!evidence.join("started").exists());
    fixture.shared.close();
}

/// Queues `submitted` while the test holds the Project's gate and waits until
/// its preparation has a token, so the run waits for the gate with one.
///
/// # Arguments
///
/// * `fixture` - the daemon.
/// * `submitted` - the run.
///
/// # Returns
///
/// The job and its token.
///
/// # Panics
///
/// When no token is minted in time.
async fn minted(fixture: &Fixture, submitted: AutomationSubmit) -> (JobView, String) {
    let mint = fixture.shared.automations.watch_mint();
    let job = queued(fixture, submitted);
    let token = timeout(PATIENCE, mint).await.unwrap().unwrap();
    (job, token)
}

#[tokio::test(flavor = "multi_thread")]
async fn approval_lost_at_the_gate_never_spawns() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);
    let (project, name) = (submitted.project, submitted.automation);
    let held = fixture.shared.automations.gate(project).lock_owned().await;
    let (job, token) = minted(&fixture, submitted).await;

    crate::automation::store::disable(&mut fixture.shared.state.store(), project, name).unwrap();
    drop(held);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(
        end.failure
            .is_some_and(|reason| reason.contains("turned off"))
    );
    assert!(!evidence.join("started").exists());
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn install_during_preparation_prevents_spawn() {
    let fixture = Fixture::new().await;
    let evidence = evidence(&fixture);
    let command = format!("touch '{}/started'", evidence.display());
    let submitted = automation(&fixture, "nightly", &command, 60);
    let held = fixture
        .shared
        .automations
        .gate(submitted.project)
        .lock_owned()
        .await;
    let (job, token) = minted(&fixture, submitted).await;

    fixture.shared.updates.set_installing_for_test(true);
    drop(held);
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Cancelled);
    assert!(end.failure.is_some_and(|reason| reason.contains("update")));
    assert!(!evidence.join("started").exists());
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_log_cannot_be_made_fails_and_loses_its_token() {
    let fixture = Fixture::new().await;
    let mut submitted = automation(&fixture, "nightly", "true", 60);
    submitted.log = fixture.temp.path().join("missing").join("run.log");

    let (job, token) = minted(&fixture, submitted).await;
    let end = ended(&fixture, job.id).await;

    assert_eq!(end.state, JobState::Exited { code: None });
    assert!(
        end.failure
            .is_some_and(|reason| reason.contains("couldn't start"))
    );
    assert!(!accepted(&fixture, &token), "the token outlived its run");
    fixture.shared.close();
}
