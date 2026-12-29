//! The compute queue's ops (§4; rows 15–17) on phase 11's queue:
//! `run_queued` queues a heavy command and, by default, waits for it;
//! `wait_for_job` waits for the caller's jobs; `cancel_job` cancels one. A
//! wait is capped at `app.agentControl.waitTimeoutMs`, never polls (it
//! waits on each job's end), and ends early when the user writes to the
//! caller (C's `interjected`): the jobs keep their place either way, and
//! the note names the call that waits again.
//!
//! Each job's report carries the end of its output, redacted and fitted
//! from the front, the verdict being last.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::args::terminal::{CancelJob, RunQueued, WaitForJob};
use ensemblr_control::fit::{self, MAX_AGENT_PAYLOAD_CHARS};
use ensemblr_control::{Code, Envelope, Origin, Reply};
use ensemblr_core::WorkspaceId;
use ensemblr_core::queue::JobId;
use ensemblr_policy::Spelling;
use ensemblr_protocol::JobState;
use serde_json::{Value, json};

use super::{own_workspace, redact, refused};
use crate::compute_queue::{self, Report, Submit};
use crate::context_files;
use crate::control::dispatch::look;
use crate::control::ops::conversation::interjected;
use crate::shared::Shared;

/// How much of a log's end is read for its tail.
const LOG_WINDOW: u64 = 1 << 20;

/// The most of one job's tail a report carries.
const TAIL_CHARS: usize = 8_000;

/// What a report's other fields take of the payload.
const REPORT_OVERHEAD: usize = 2_000;

/// The longest command a job takes, in bytes of its JSON form, which a
/// control character takes six of. A job's row stays in every queue
/// snapshot until it is pruned, and a snapshot must fit in one frame
/// (ADR 0108), so neither its command nor its label grows unbounded.
const MAX_COMMAND_BYTES: usize = 8_000;

/// The most of a label a job's row keeps, in characters.
const MAX_LABEL_CHARS: usize = 200;

/// How a wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// Every job it waited on ended (or nothing was waited on).
    Settled,
    /// The cap ran out first.
    TimedOut,
    /// The user wrote to the caller.
    Interrupted,
    /// Nothing was waited on: `wait: false`.
    Queued,
}

/// `run_queued`: queues `command` in the caller's Workspace, spending its
/// tree's queue budget, and waits for it unless `wait: false`. A command that
/// starts a Harness CLI is refused before it is queued (ADR 0235), and so is
/// one on AFK's list while AFK is on for the caller (ADR 0197).
pub(super) async fn run_queued(shared: &Arc<Shared>, origin: &Origin, args: RunQueued) -> Reply {
    let workspace = own_workspace(origin)?;
    let encoded = serde_json::to_string(&args.command).map_or(usize::MAX, |json| json.len());
    if encoded > MAX_COMMAND_BYTES {
        return Err(Envelope::new(
            Code::InvalidArgs,
            format!(
                "`command` is too long for a queue row (over {MAX_COMMAND_BYTES} bytes encoded): \
                 put it in a script and queue the script."
            ),
        ));
    }
    if let Some(launch) = ensemblr_policy::shell::harness_launch(&args.command) {
        return Err(Envelope::new(
            Code::DeniedScope,
            format!(
                "{} Nothing was queued.",
                ensemblr_policy::Refusal::harness_launch(origin.spelling, &launch).message
            ),
        ));
    }
    if look::afk(shared, origin)
        && let Some(refusal) = ensemblr_policy::Refusal::afk_history(&args.command)
    {
        return Err(Envelope::new(
            Code::DeniedPermission,
            format!("{} Nothing was queued.", refusal.message),
        ));
    }
    let worktree = crate::workspaces::live_worktree(shared, workspace)
        .map_err(|failure| refused(&failure, origin.spelling))?;
    // A job a Session in a Child worktree queues runs in that child's
    // folder, and its `cwd` is relative to it (ADR 0205).
    let child = super::super::worktree::callers_worktree(shared, origin);
    let folder = match child {
        None => worktree,
        Some(id) => crate::workspaces::children::path(shared, workspace, id).ok_or_else(|| {
            refused(
                &ensemblr_protocol::Failure::WorktreeNotFound,
                origin.spelling,
            )
        })?,
    };
    let cwd = match args.cwd.as_deref() {
        Some(cwd) => Some(inside(&folder, cwd)?),
        None => child.map(|_| folder.clone()),
    };
    let settings = shared.state.user_config().policy.compute_queue;
    let label = args
        .label
        .filter(|label| !label.trim().is_empty())
        .or_else(|| {
            ensemblr_policy::shell::heavy(&args.command, &settings).map(|heavy| heavy.label)
        })
        .unwrap_or_else(|| first_words(&args.command));
    let label = fit::head(&label, MAX_LABEL_CHARS).text;
    let submit = Submit {
        workspace,
        session: origin.session(),
        label,
        command: args.command,
        cwd,
        worktree: child,
        tree: Some(origin.tree()),
        mark: Some(crate::agent_mark::for_origin(shared, origin)),
    };
    let job = compute_queue::submit(shared, submit)
        .await
        .map_err(|failure| refused(&failure, origin.spelling))?;
    if args.wait == Some(false) {
        return Ok(reports(shared, origin, &[job.id], Ended::Queued));
    }
    let ended = wait(shared, origin, &[job.id], args.timeout_ms).await;
    Ok(reports(shared, origin, &[job.id], ended))
}

/// `wait_for_job`: waits for `jobIds`, or the caller's unfinished jobs.
pub(super) async fn wait_for_job(shared: &Arc<Shared>, origin: &Origin, args: WaitForJob) -> Reply {
    let jobs = match args.job_ids {
        Some(ids) => own_jobs(shared, origin, &ids)?,
        None => compute_queue::unfinished_of(shared, &origin.tree(), origin.session()),
    };
    if jobs.is_empty() {
        return Ok(json!({"jobs": [], "note": "You have no unfinished jobs."}));
    }
    let ended = wait(shared, origin, &jobs, args.timeout_ms).await;
    Ok(reports(shared, origin, &jobs, ended))
}

/// `cancel_job`: a queued job leaves the queue, a running one stops. It
/// answers once the job's process is gone, so the report says `cancelled`.
pub(super) async fn cancel_job(shared: &Arc<Shared>, origin: &Origin, args: &CancelJob) -> Reply {
    let job = own_job(shared, origin, &args.job_id)?;
    compute_queue::cancel(shared, job).map_err(|failure| refused(&failure, origin.spelling))?;
    // Past the wait the report says what the job is: still running.
    let _ended =
        tokio::time::timeout(compute_queue::CANCEL_WAIT, compute_queue::wait(shared, job)).await;
    let report = compute_queue::report(shared, job).map_or(Value::Null, |report| {
        job_report(shared, &report, TAIL_CHARS)
    });
    Ok(json!({"job": report}))
}

/// The jobs `ids` name, each once: a repeated id is looked up and reported
/// once, so the list is at most as long as the queue is.
fn own_jobs(shared: &Shared, origin: &Origin, ids: &[String]) -> Result<Vec<JobId>, Envelope> {
    let mut jobs: Vec<JobId> = Vec::new();
    for id in ids {
        let seen = id.parse::<JobId>().is_ok_and(|job| jobs.contains(&job));
        if !seen {
            jobs.push(own_job(shared, origin, id)?);
        }
    }
    Ok(jobs)
}

/// The job `id` names, if it is one of the caller's Workspace's.
fn own_job(shared: &Shared, origin: &Origin, id: &str) -> Result<JobId, Envelope> {
    let unknown = || {
        Envelope::new(
            Code::NotFound,
            format!(
                "No job {id} in your Workspace. Pass the jobId {} answered.",
                origin.spelling.tool("run_queued")
            ),
        )
    };
    let job: JobId = id.parse().map_err(|_| unknown())?;
    let report = compute_queue::report(shared, job).ok_or_else(unknown)?;
    let Some(owner) = report.view.owner.workspace() else {
        return Err(unknown());
    };
    if origin.workspace.is_some_and(|own| own != owner) {
        return Err(unknown());
    }
    Ok(job)
}

/// Waits for every one of `jobs` to end, at most the asked time under the
/// cap, ending early when the user writes to the caller.
async fn wait(shared: &Arc<Shared>, origin: &Origin, jobs: &[JobId], asked: Option<u64>) -> Ended {
    let cap = shared.state.user_config().control.wait_timeout_ms;
    let limit = Duration::from_millis(asked.map_or(cap, |asked| asked.min(cap)));
    let all = async {
        for job in jobs {
            // A job the queue forgot has ended as far as a wait goes.
            let _ended = compute_queue::wait(shared, *job).await;
        }
    };
    let interrupted = async {
        match origin.session() {
            Some(session) => interjected(shared, session).await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        () = all => Ended::Settled,
        () = tokio::time::sleep(limit) => Ended::TimedOut,
        () = interrupted => Ended::Interrupted,
    }
}

/// The answer: each job's report, fitted to the payload, and the note.
fn reports(shared: &Shared, origin: &Origin, jobs: &[JobId], ended: Ended) -> Value {
    let budget = (MAX_AGENT_PAYLOAD_CHARS.saturating_sub(REPORT_OVERHEAD * jobs.len()))
        .checked_div(jobs.len())
        .unwrap_or(TAIL_CHARS)
        .min(TAIL_CHARS);
    let known: Vec<Report> = jobs
        .iter()
        .filter_map(|job| compute_queue::report(shared, *job))
        .collect();
    let mut answer = json!({
        "jobs": known.iter().map(|report| job_report(shared, report, budget)).collect::<Vec<_>>(),
        "note": note(&known, ended, origin.spelling),
    });
    if let Some(fields) = answer.as_object_mut() {
        match ended {
            Ended::TimedOut => {
                fields.insert("timedOut".to_owned(), true.into());
            }
            Ended::Interrupted => {
                fields.insert("interrupted".to_owned(), "user-message".into());
            }
            Ended::Settled | Ended::Queued => {}
        }
    }
    answer
}

/// What the caller is told to do next: after `jobs` `ended` so, in the tool
/// names `spelling` writes.
fn note(jobs: &[Report], ended: Ended, spelling: Spelling) -> String {
    let waiting = spelling.tool("wait_for_job");
    let unfinished: Vec<String> = jobs
        .iter()
        .filter_map(|report| match report.view.state {
            JobState::Queued { position } => {
                Some(format!("{} (queued, position {position})", report.view.id))
            }
            JobState::Running { .. } => Some(format!("{} (running)", report.view.id)),
            _ => None,
        })
        .collect();
    let ids: Vec<String> = jobs
        .iter()
        .map(|report| format!("\"{}\"", report.view.id))
        .collect();
    let again = format!("{waiting} with jobIds [{}]", ids.join(", "));
    match ended {
        Ended::Settled => "Every job has ended; the whole output is in each logPath.".to_owned(),
        Ended::Queued => format!("Queued. Collect it with {again}."),
        Ended::TimedOut => format!(
            "The wait ended before the jobs did: {}. They keep their place and keep running; \
             call {again} to wait again.",
            unfinished.join(", ")
        ),
        Ended::Interrupted => format!(
            "The user wrote to you, so the wait ended early; the jobs keep running. Answer \
             them, then call {again}."
        ),
    }
}

/// One job as `QueuedJobReport` gives it, its tail at most `budget`
/// characters.
fn job_report(shared: &Shared, report: &Report, budget: usize) -> Value {
    let view = &report.view;
    let now = chrono::Utc::now().timestamp_millis();
    let (state, position, exit) = match view.state {
        JobState::Queued { position } => ("queued", Some(position), None),
        JobState::Running { .. } => ("running", None, None),
        JobState::Exited { code } => ("exited", None, code),
        JobState::Cancelled => ("cancelled", None, None),
    };
    let waited = report.started_at.unwrap_or(now) - view.queued_at;
    let ran = report
        .started_at
        .map(|started| report.ended_at.unwrap_or(now) - started);
    let (tail, omitted) = tail(
        shared,
        view.owner.workspace(),
        &report.worktree,
        &view.log,
        budget,
    );
    json!({
        "jobId": view.id,
        "label": view.label,
        "state": state,
        "position": position,
        "exitCode": exit,
        "signal": Value::Null,
        "waitedMs": waited.max(0),
        "ranMs": ran.map(|ran| ran.max(0)),
        "tail": tail,
        "omittedChars": omitted,
        "logPath": view.log,
    })
}

/// The end of the log at `log` in `worktree`, redacted, at most `budget`
/// characters, and about how many characters came before it. The agent
/// writes in that folder, so a log it swapped for a link, a pipe or a
/// device reads as nothing.
fn tail(
    shared: &Shared,
    workspace: Option<WorkspaceId>,
    worktree: &Path,
    log: &str,
    budget: usize,
) -> (String, usize) {
    if budget == 0 {
        return (String::new(), 0);
    }
    let log = Path::new(log);
    let (Some(folder), Some(name)) = (log.parent(), log.file_name()) else {
        return (String::new(), 0);
    };
    let Ok((read, skipped)) = context_files::dir_inside(worktree, folder, 0o777)
        .and_then(|folder| context_files::read_tail(&folder.join(name), LOG_WINDOW))
    else {
        return (String::new(), 0);
    };
    let (text, _) = redact(shared, workspace, &String::from_utf8_lossy(&read));
    let fitted = fit::tail(&text, budget);
    let before = usize::try_from(skipped).unwrap_or(usize::MAX);
    (fitted.text, fitted.omitted.saturating_add(before))
}

/// `cwd` under `worktree`, refused if it leaves it through a link.
fn inside(worktree: &Path, cwd: &str) -> Result<std::path::PathBuf, Envelope> {
    let joined = worktree.join(cwd);
    let escapes = match (joined.canonicalize(), worktree.canonicalize()) {
        (Ok(resolved), Ok(root)) => !resolved.starts_with(root),
        (Err(_), _) => {
            return Err(Envelope::new(
                Code::InvalidArgs,
                format!("`{cwd}` isn't a directory of the Workspace."),
            ));
        }
        (_, Err(_)) => false,
    };
    if escapes {
        return Err(Envelope::new(
            Code::InvalidArgs,
            format!("`{cwd}` leads outside the Workspace. Pass a directory inside it."),
        ));
    }
    Ok(joined)
}

/// What the panel calls a command nothing labels: its first words.
fn first_words(command: &str) -> String {
    command
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
}
