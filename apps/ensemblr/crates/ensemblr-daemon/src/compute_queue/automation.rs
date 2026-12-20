//! An automation's run as a job of the compute queue (ADR 0250, 0251): it
//! waits in its Project's lane beside the Workspaces' and holds a slot like
//! any heavy command, but its environment is built as it starts: the
//! Project's Secrets, the control URL and a token that reaches only the
//! Project, the Project's and the automation's ids and the agent mark. Its
//! log is a file outside every worktree, written through the Project-level
//! redactor. Its token goes the moment its process is gone, and also when
//! it times out, is cancelled or fails to start. A run that was turned off
//! or whose command changed while it waited never starts, and one whose
//! control credentials can't be had fails with the reason recorded.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ensemblr_core::automation::AutomationName;
use ensemblr_core::automation::declaration::command_fingerprint;
use ensemblr_core::automation::interval::Span;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::settings::RepoSettings;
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
    /// The settings at the revision the checkout was verified at, which the
    /// run's environment is built from, never the checkout's working tree.
    pub(crate) settings: RepoSettings,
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
    pub(super) settings: Arc<RepoSettings>,
    pub(super) checkout: PathBuf,
    pub(super) log: PathBuf,
    pub(super) timeout: Duration,
}

/// How an automation's job ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AutomationEnd {
    /// Its final state: exited, or cancelled for a user's cancel and a timeout alike.
    pub(crate) state: JobState,
    /// Its timeout ended it, not a user's cancel.
    pub(crate) timed_out: bool,
    /// When it started, in milliseconds since the Unix epoch; `None` if it never did.
    pub(crate) started_at: Option<i64>,
    /// When it ended, in milliseconds since the Unix epoch.
    pub(crate) ended_at: Option<i64>,
    /// Why it never got a process, when it didn't.
    pub(crate) failure: Option<String>,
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
        settings: Arc::new(submit.settings),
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
        failure: None,
    };
    enqueue(shared, job)
}

/// Waits until `job` ends → how, or `None` when the queue never knew it.
/// The result is the one the queue published as the job ended, so it
/// survives the queue forgetting the job.
pub(crate) async fn wait_automation(shared: &Shared, job: JobId) -> Option<AutomationEnd> {
    let finished = super::wait_finished(shared, job).await.ok()?;
    Some(AutomationEnd {
        state: finished.state,
        timed_out: finished.timed_out,
        started_at: finished.started_at,
        ended_at: finished.ended_at,
        failure: finished.failure,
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

/// Why a run never got a process.
struct Unstarted {
    outcome: PastOutcome,
    reason: String,
}

impl Unstarted {
    /// A run cancelled before it started.
    ///
    /// # Arguments
    ///
    /// * `reason` - why.
    ///
    /// # Returns
    ///
    /// The cancelled outcome with its reason.
    fn cancelled(reason: &str) -> Self {
        Self {
            outcome: PastOutcome::Cancelled,
            reason: reason.to_owned(),
        }
    }

    /// A run that failed before it started.
    ///
    /// # Arguments
    ///
    /// * `reason` - why.
    ///
    /// # Returns
    ///
    /// The failed outcome with its reason.
    fn failed(reason: String) -> Self {
        Self {
            outcome: PastOutcome::Exited { code: None },
            reason,
        }
    }
}

/// Starts the process of the automation `run`, the queued job `job` of
/// `shared`, off the queue's lock: its environment resolves the Project's
/// secrets, which waits. The job is `Running` and holds its slot meanwhile;
/// a cancel in that time ends it unstarted.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `job` - the queued job.
/// * `run` - what the job runs.
/// * `niceness` - the priority the process gets.
/// * `cancelling` - turns when the job is cancelled.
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
        if let Err(unstarted) = outcome {
            release_token(&shared, run.run);
            if let Some(known) = lock(&shared.agent.queue.inner)
                .jobs
                .iter_mut()
                .find(|known| known.view.id == job)
            {
                known.failure = Some(unstarted.reason);
            }
            finish_running(
                &shared,
                job,
                unstarted.outcome,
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

/// Whether the user still has `run` turned on with the command it runs: the
/// check that stops a run that waited for a slot while it was turned off or
/// its command changed.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `run` - the run about to start.
///
/// # Returns
///
/// `true` when the store still holds an approval of exactly its command.
fn still_approved(shared: &Shared, run: &AutomationRun) -> bool {
    crate::automation::store::enabled(&shared.state.store(), run.project)
        .ok()
        .and_then(|mut enabled| enabled.remove(&run.automation))
        .is_some_and(|approved| {
            !approved.invalidated && approved.fingerprint == command_fingerprint(&run.command)
        })
}

/// Resolves once the job is cancelled, or the queue no longer holds it.
///
/// # Arguments
///
/// * `cancelling` - turns when the job is cancelled.
async fn cancelled_signal(cancelling: &mut watch::Receiver<bool>) {
    drop(cancelling.wait_for(|cancelled| *cancelled).await);
}

/// Builds the run's environment outside the Project's gate, where it races
/// the job's cancellation: a secrets read that blocks can't hold the slot.
/// Then, under the gate, checks again that the user still has the automation
/// on with this command and that the job wasn't cancelled, starts its process
/// and hands it to the watcher, all before the gate is released, so a disable
/// either lands before the check, and nothing starts, or after the process
/// exists. `Err` is how a run that never got a process ends.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `job` - the queued job.
/// * `run` - what the job runs.
/// * `niceness` - the priority the process gets.
/// * `cancelling` - turns when the job is cancelled.
///
/// # Errors
///
/// An [`Unstarted`] saying how the run ends without a process.
async fn launch_process(
    shared: &Arc<Shared>,
    job: JobId,
    run: &AutomationRun,
    niceness: u8,
    cancelling: &watch::Receiver<bool>,
) -> Result<(), Unstarted> {
    let cancelled = || Unstarted::cancelled("cancelled before it started");
    let mut cancel = cancelling.clone();
    let prepared = tokio::select! {
        () = cancelled_signal(&mut cancel) => return Err(cancelled()),
        prepared = prepare(shared, run) => prepared.map_err(|reason| {
            tracing::warn!(%job, %reason, "an automation run's environment couldn't be built");
            Unstarted::failed(reason)
        })?,
    };
    let gate = shared.automations.gate(run.project);
    let _held = tokio::select! {
        () = cancelled_signal(&mut cancel) => return Err(cancelled()),
        held = gate.lock_owned() => held,
    };
    if *cancelling.borrow() {
        return Err(cancelled());
    }
    if !still_approved(shared, run) {
        return Err(Unstarted::cancelled(
            "turned off, or its command changed, before it started",
        ));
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
        shell: Some(shared.terminals.script_shell()),
    };
    let started = runner::start(&shared.config, &spec).map_err(|error| {
        tracing::warn!(%job, %error, "an automation run couldn't start");
        Unstarted::failed(format!("couldn't start: {error}"))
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

/// The run's environment, built as it starts: the Project's, from the
/// settings at the verified revision, the control URL and the run's token,
/// the ids and the agent mark. A run without the control URL and a token
/// can't do what the automation is for, so a daemon whose control server
/// isn't listening, or that has no randomness for a token, fails the run
/// with the reason.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `run` - the run to build the environment for.
///
/// # Errors
///
/// The reason the environment couldn't be built.
async fn prepare(shared: &Shared, run: &AutomationRun) -> Result<Prepared, String> {
    shared.automations.preparation_point().await;
    let mark = agent_mark::for_automation(shared, run.project, &run.automation);
    let ProjectEnvironment { mut env, secrets } = terminals::project_environment(
        shared,
        run.project,
        &run.checkout,
        (*run.settings).clone(),
        &mark,
    )
    .await
    .map_err(|failure| format!("the Project's environment couldn't be built: {failure:?}"))?;
    let endpoint = server::endpoint(shared)
        .ok_or_else(|| "the control server isn't listening: no control URL".to_owned())?;
    let token = server::registry(shared)
        .mint_automation(run.project, run.automation, run.run)
        .ok_or_else(|| "a control token couldn't be minted".to_owned())?;
    let live = vec![(launch::TOKEN.to_owned(), token.hex().into_bytes())];
    env.push(set(launch::URL, endpoint.url));
    env.push(set(launch::TOKEN, token.hex()));
    env.push(set(PROJECT_ID, run.project.to_string()));
    env.push(set(AUTOMATION, run.automation.to_string()));
    env.push(mark);
    let redactor = integrations::secrets::project_redactor(shared, &secrets, &live);
    Ok(Prepared { env, redactor })
}

/// The entry that sets `name` to `value`.
///
/// # Arguments
///
/// * `name` - the variable.
/// * `value` - what it is set to.
///
/// # Returns
///
/// The environment entry.
fn set(name: &str, value: String) -> (OsString, Option<OsString>) {
    (OsString::from(name), Some(OsString::from(value)))
}
