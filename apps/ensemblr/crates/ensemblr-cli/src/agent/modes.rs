//! `ensemblr mode|plan|queue` (phase 11, Builder B).

use std::fmt::Write as _;

use ensemblr_client::{Client, JobState, JobView, PlanAnswer};
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::queue::{JobId, JobOwner};

use super::{ModeWord, PlanCommand, QueueCommand};
use crate::refs::SessionRef;
use crate::{CliError, json, out, out_document};

/// `ensemblr mode <session> plan|afk|off`.
pub(super) async fn mode(
    client: &Client,
    session: &SessionRef,
    mode: ModeWord,
) -> Result<(), CliError> {
    let change = match mode {
        ModeWord::Plan => ModeChange::Plan(true),
        ModeWord::Afk => ModeChange::Afk(true),
        ModeWord::Off => ModeChange::Off,
    };
    let id = session.resolve(client).await?;
    let modes = client.set_session_modes(id, change).await?;
    eprintln!("{}", modes_text(modes));
    Ok(())
}

/// `ensemblr plan show|approve|refine|handoff <session>`.
pub(super) async fn plan(client: &Client, command: PlanCommand) -> Result<(), CliError> {
    match command {
        PlanCommand::Show { session } => {
            let (plan, markdown) = client.read_plan(session.resolve(client).await?).await?;
            eprintln!(
                "{} (revision {}, {})",
                crate::render::visible(&plan.title),
                plan.revision,
                crate::render::visible(plan.path.as_str())
            );
            out_document(&format!("{}\n", markdown.trim_end()))
        }
        PlanCommand::Approve { session } => {
            let id = session.resolve(client).await?;
            client
                .answer_plan(id, PlanAnswer::Approve { message: None })
                .await?;
            eprintln!("Approved: Plan Mode is off, and the Session implements the plan.");
            Ok(())
        }
        PlanCommand::Refine { session } => {
            let id = session.resolve(client).await?;
            client.answer_plan(id, PlanAnswer::Refine).await?;
            eprintln!("Refining: send the Session what to change.");
            Ok(())
        }
        PlanCommand::Handoff { session, model } => {
            let id = session.resolve(client).await?;
            let opened = client
                .answer_plan(id, PlanAnswer::HandOff { model })
                .await?;
            match opened {
                Some(summary) => {
                    eprintln!("Handed off to a new Session:");
                    out(&format!("{}\n", summary.id))
                }
                None => Err(CliError::Usage(
                    "the daemon didn't say which Session took the plan".to_owned(),
                )),
            }
        }
    }
}

/// `ensemblr queue list|cancel|start-now`.
pub(super) async fn queue(client: &Client, command: QueueCommand) -> Result<(), CliError> {
    match command {
        QueueCommand::List { json } => {
            let jobs = client.list_jobs().await?;
            if json {
                out(&json::pretty(&jobs)?)
            } else {
                out(&job_table(&jobs))
            }
        }
        QueueCommand::Cancel { job } => {
            client.cancel_job(job_id(&job)?).await?;
            eprintln!("Cancelled.");
            Ok(())
        }
        QueueCommand::StartNow { job } => {
            client.start_job_now(job_id(&job)?).await?;
            eprintln!("Started.");
            Ok(())
        }
    }
}

/// What a Session's modes are, in a sentence.
fn modes_text(modes: SessionModes) -> &'static str {
    match (modes.plan, modes.afk) {
        (true, _) => "Plan Mode is on: the agent reads and plans, and writes nothing.",
        (false, true) => "AFK is on: the agent works without asking you.",
        (false, false) => "Plan Mode and AFK are off.",
    }
}

/// `typed` as a job's id.
fn job_id(typed: &str) -> Result<JobId, CliError> {
    typed
        .parse()
        .map_err(|_| CliError::Usage(format!("{typed} isn't a job's id; see ensemblr queue list")))
}

/// Whose a job is: `workspace <id>`, or `automation <project>/<name>`.
fn owner_text(owner: &JobOwner) -> String {
    match owner {
        JobOwner::Workspace { workspace } => format!("workspace {workspace}"),
        JobOwner::Automation {
            project,
            automation,
        } => format!("automation {project}/{automation}"),
    }
}

/// The jobs, one a line: id, where it stands, whose it is, its label.
fn job_table(jobs: &[JobView]) -> String {
    let mut table = String::new();
    for job in jobs {
        let state = match job.state {
            JobState::Queued { position } => format!("queued #{position}"),
            JobState::Running { .. } => "running".to_owned(),
            JobState::Exited { code: Some(code) } => format!("exited {code}"),
            JobState::Exited { code: None } => "killed".to_owned(),
            JobState::Cancelled => "cancelled".to_owned(),
        };
        let _infallible = writeln!(
            table,
            "{}  {state:<12}  {}  {}",
            job.id,
            owner_text(&job.owner),
            crate::render::visible(&job.label)
        );
    }
    table
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{JobState, JobView};
    use ensemblr_core::WorkspaceId;
    use ensemblr_core::modes::SessionModes;
    use ensemblr_core::queue::{JobId, JobOwner};

    use super::{job_id, job_table, modes_text};

    #[test]
    fn a_job_line_says_where_it_stands() {
        let job = |state| JobView {
            id: "0190f0e2-6c1e-7b1a-9f00-0000000000d1"
                .parse::<JobId>()
                .unwrap(),
            owner: JobOwner::Workspace {
                workspace: "0190f0e2-6c1e-7b1a-9f00-0000000000a1"
                    .parse::<WorkspaceId>()
                    .unwrap(),
            },
            session: None,
            label: "cargo test".to_owned(),
            command: "cargo test --workspace".to_owned(),
            state,
            queued_at: 0,
            log: ".context/compute-queue/x.log".to_owned(),
        };

        let table = job_table(&[
            job(JobState::Queued { position: 2 }),
            job(JobState::Exited { code: Some(1) }),
        ]);

        assert!(
            table.contains("queued #2") && table.contains("exited 1"),
            "{table}"
        );
        assert!(table.lines().all(|line| line.ends_with("cargo test")));
        assert!(job_id("not-a-job").is_err());
        assert!(modes_text(SessionModes::OFF).contains("off"));
    }
}
