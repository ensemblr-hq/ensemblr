//! An automation's run as a job of the compute queue (ADR 0250, 0251): it
//! waits in its Project's lane beside the Workspaces' and holds a slot like
//! any heavy command, but its environment is built as it starts: the
//! Project's Secrets, the control URL and a token that reaches only the
//! Project, the Project's and the automation's ids and the agent mark. Its
//! log is a file outside every worktree, written through the Project-level
//! redactor. Its token goes the moment it ends, times out, is cancelled or
//! fails to start.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::automation::AutomationName;
use ensemblr_core::automation::interval::Span;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::{AutomationRunId, ProjectId};
use ensemblr_protocol::{Failure, JobState, JobView, PastOutcome};
use tokio::sync::watch;

use super::settlement::{finish_running, watch_exit};
use super::{Job, enqueue, runner};
use crate::control::{launch, server};
use crate::shared::Shared;
use crate::state::lock;
use crate::terminals::{self, ProjectEnvironment};
use crate::{agent_mark, integrations};

/// The variable naming the Project an automation run belongs to.
const PROJECT_ID: &str = "ENSEMBLR_PROJECT_ID";

/// The variable naming the automation a run is of.
const AUTOMATION: &str = "ENSEMBLR_AUTOMATION";

/// An automation's run to queue.
#[derive(Debug, Clone)]
pub(crate) struct AutomationSubmit {
    /// The Project that declares the automation.
    pub(crate) project: ProjectId,
    /// The automation's name.
    pub(crate) automation: AutomationName,
    /// The run, whose token is minted as the job starts.
    pub(crate) run: AutomationRunId,
    /// The command line.
    pub(crate) command: String,
    /// The job's working directory: the automation checkout.
    pub(crate) checkout: PathBuf,
    /// How long the job may run before it is cancelled as timed out.
    pub(crate) timeout: Span,
    /// The absolute path of the run's log, outside any worktree. Its folder
    /// exists; the queue makes or truncates the file.
    pub(crate) log: PathBuf,
}

/// What a queued automation job needs when it starts.
#[derive(Debug, Clone)]
pub(super) struct AutomationRun {
    pub(super) project: ProjectId,
    pub(super) automation: AutomationName,
    pub(super) run: AutomationRunId,
    pub(super) command: String,
    pub(super) checkout: PathBuf,
    pub(super) log: PathBuf,
    pub(super) timeout: Duration,
}

/// How an automation's job ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AutomationEnd {
    /// Its final state: exited, or cancelled for a user's cancel and a timeout alike.
    pub(crate) state: JobState,
    /// Its timeout ended it, not a user's cancel.
    pub(crate) timed_out: bool,
    /// When it started, in milliseconds since the Unix epoch; `None` if it never did.
    pub(crate) started_at: Option<i64>,
    /// When it ended, in milliseconds since the Unix epoch.
    pub(crate) ended_at: Option<i64>,
}

/// Queues `submit` in `shared` and returns the job as it stands, started at
/// once if a slot is free. It is `automation <project id>/<name>`, owned by
/// the automation, with no Session and no delegation tree: the Origin's
/// guardrails are not the run's.
///
/// # Errors
///
/// `unknown_project` when the Project is gone, `update_in_progress` while an
/// update installs.
pub(crate) async fn submit_automation(
    shared: &Arc<Shared>,
    submit: AutomationSubmit,
) -> Result<JobView, Failure> {
    let project = submit.project;
    if !shared.state.records().projects.contains_key(&project) {
        return Err(Failure::UnknownProject { project });
    }
    let view = JobView {
        id: JobId::from_uuid(uuid::Uuid::now_v7()),
        owner: JobOwner::Automation {
            project,
            automation: submit.automation,
        },
        session: None,
        label: format!("automation {project}/{}", submit.automation),
        command: submit.command.clone(),
        state: JobState::Queued { position: 0 },
        queued_at: chrono::Utc::now().timestamp_millis(),
        log: submit.log.to_string_lossy().into_owned(),
    };
    let run = AutomationRun {
        project,
        automation: submit.automation,
        run: submit.run,
        command: submit.command,
        checkout: submit.checkout.clone(),
        log: submit.log,
        timeout: Duration::from_secs(submit.timeout.as_secs()),
    };
    let job = Job {
        view,
        cwd: submit.checkout.clone(),
        worktree: submit.checkout,
        child: None,
        folder: PathBuf::new(),
        group: None,
        history_row: None,
        env: Vec::new(),
        redactor: Redactor::none(),
        cancelling: watch::channel(false).0,
        ended: watch::channel(None).0,
        tree: None,
        started_at: None,
        ended_at: None,
        automation: Some(run),
        timed_out: false,
    };
    enqueue(shared, job)
}

/// Waits until `job` ends → how, or `None` when the queue never knew it or
/// forgot it.
pub(crate) async fn wait_automation(shared: &Shared, job: JobId) -> Option<AutomationEnd> {
    let state = super::wait(shared, job).await.ok()?;
    let inner = lock(&shared.agent.queue.inner);
    let known = inner.jobs.iter().find(|known| known.view.id == job)?;
    Some(AutomationEnd {
        state,
        timed_out: known.timed_out,
        started_at: known.started_at,
        ended_at: known.ended_at,
    })
}

/// Takes `run`'s token away; whether it had one.
pub(super) fn release_token(shared: &Shared, run: AutomationRunId) -> bool {
    server::registry(shared).release_automation(run)
}

/// Takes the token of `job` away when it is an automation's, if `shared`
/// still lives: a cancelled or timed out run starts losing it before its
/// process gets a signal.
pub(super) fn revoke(shared: &Weak<Shared>, job: JobId) {
    let Some(shared) = shared.upgrade() else {
        return;
    };
    let run = lock(&shared.agent.queue.inner)
        .jobs
        .iter()
        .find(|known| known.view.id == job)
        .and_then(|known| known.automation.as_ref().map(|run| run.run));
    if let Some(run) = run {
        release_token(&shared, run);
    }
}

/// Starts the process of the automation `run`, the queued job `job` of
/// `shared`, off the queue's lock: its environment resolves the Project's
/// secrets, which waits. The job is `Running` and holds its slot meanwhile;
/// a cancel in that time ends it unstarted.
pub(super) fn start(
    shared: &Arc<Shared>,
    job: JobId,
    run: AutomationRun,
    niceness: u8,
    cancelling: watch::Receiver<bool>,
) {
    let shared = Arc::clone(shared);
    tokio::spawn(async move {
        let outcome = launch_process(&shared, job, &run, niceness, &cancelling).await;
        if let Err(outcome) = outcome {
            release_token(&shared, run.run);
            finish_running(
                &shared,
                job,
                outcome,
                chrono::Utc::now().timestamp_millis(),
            )
            .await;
        }
    });
}

/// The environment of a run and the redactor that goes with it.
struct Prepared {
    env: Vec<(OsString, Option<OsString>)>,
    redactor: Redactor,
}

/// Builds the run's environment, starts its process and hands it to the
/// watcher. `Err` is how a run that never got a process ends.
async fn launch_process(
    shared: &Arc<Shared>,
    job: JobId,
    run: &AutomationRun,
    niceness: u8,
    cancelling: &watch::Receiver<bool>,
) -> Result<(), PastOutcome> {
    if *cancelling.borrow() {
        return Err(PastOutcome::Cancelled);
    }
    let prepared = prepare(shared, run).await.map_err(|error| {
        tracing::warn!(%job, ?error, "an automation run's environment couldn't be built");
        PastOutcome::Exited { code: None }
    })?;
    if *cancelling.borrow() {
        return Err(PastOutcome::Cancelled);
    }
    let spec = runner::Run {
        job,
        command: &run.command,
        cwd: &run.checkout,
        worktree: &run.checkout,
        env: &prepared.env,
        redactor: &prepared.redactor,
        niceness,
        log: Some(&run.log),
    };
    let started = runner::start(&shared.config, &spec).map_err(|error| {
        tracing::warn!(%job, %error, "an automation run couldn't start");
        PastOutcome::Exited { code: None }
    })?;
    if let Some(known) = lock(&shared.agent.queue.inner)
        .jobs
        .iter_mut()
        .find(|known| known.view.id == job)
    {
        known.group = started
            .child
            .id()
            .map(|pid| Arc::new(super::detail::Group::new(pid)));
    }
    watch_exit(
        shared,
        job,
        started.child,
        started.copied,
        cancelling.clone(),
        Some(run.timeout),
    );
    Ok(())
}

/// The run's environment, built as it starts: the Project's, the control
/// URL and the run's token, the ids and the agent mark. A daemon whose
/// control server isn't listening, or that has no randomness for a token,
/// starts the run without them, as it does a Session.
async fn prepare(shared: &Shared, run: &AutomationRun) -> Result<Prepared, Failure> {
    let ProjectEnvironment { mut env, secrets } =
        terminals::project_environment(shared, run.project, &run.checkout).await?;
    let mut live = Vec::new();
    if let Some(endpoint) = server::endpoint(shared)
        && let Some(token) =
            server::registry(shared).mint_automation(run.project, run.automation, run.run)
    {
        live.push((launch::TOKEN.to_owned(), token.hex().into_bytes()));
        env.push(set(launch::URL, endpoint.url));
        env.push(set(launch::TOKEN, token.hex()));
    } else {
        tracing::warn!(run = %run.run, "an automation run starts without control tools");
    }
    env.push(set(PROJECT_ID, run.project.to_string()));
    env.push(set(AUTOMATION, run.automation.to_string()));
    env.push(agent_mark::for_automation(
        shared,
        run.project,
        &run.automation,
    ));
    let redactor = integrations::secrets::project_redactor(shared, &secrets, &live);
    Ok(Prepared { env, redactor })
}

/// The entry that sets `name` to `value`.
fn set(name: &str, value: String) -> (OsString, Option<OsString>) {
    (OsString::from(name), Some(OsString::from(value)))
}
