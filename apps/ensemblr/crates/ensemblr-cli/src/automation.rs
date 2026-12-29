//! `ensemblr automation list|enable|disable|run-now|log|limit|machine`: a
//! Project's automations and the Machine that runs them (ADR 0250, 0275,
//! 0276). Only this socket turns one on, off or runs it; the Control layer
//! has no such op.

use std::fmt::Write as _;
use std::future::Future;

use chrono::{DateTime, Utc};
use clap::{Args, Subcommand};
use ensemblr_client::{
    AutomationFailure, AutomationList, AutomationRunView, AutomationView, Client, ClientError,
    Failure, RunOutcome,
};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::BATCH_MAX;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};

use crate::refs::ProjectRef;
use crate::render::visible;
use crate::{CliError, json, out};

mod machine;
mod pickup;

use machine::{LimitArgument, MachineCommand, held_sentence, held_text};

/// What to do with a Project's automations.
#[derive(Debug, Subcommand)]
pub(crate) enum AutomationCommand {
    /// List the Project's automations: state, interval, next due and latest
    /// run.
    List {
        #[command(flatten)]
        project: ProjectArgument,
        /// Print the list as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Turn an automation on, showing the command it will run.
    Enable {
        /// The automation's name.
        name: AutomationName,
        #[command(flatten)]
        project: ProjectArgument,
    },
    /// Turn an automation off. A run going finishes.
    Disable {
        /// The automation's name.
        name: AutomationName,
        #[command(flatten)]
        project: ProjectArgument,
    },
    /// Queue a run now, whatever the interval.
    RunNow {
        /// The automation's name.
        name: AutomationName,
        #[command(flatten)]
        project: ProjectArgument,
    },
    /// Print the latest run's log, or the named run's.
    Log {
        /// The automation's name.
        name: AutomationName,
        #[command(flatten)]
        project: ProjectArgument,
        /// A run's id, instead of the latest.
        #[arg(long, value_name = "RUN-ID")]
        run: Option<AutomationRunId>,
    },
    /// Show or set how many issues of a repository this Machine works on at
    /// once.
    Limit {
        /// 1 to 10, or `default` for what each repository says.
        limit: Option<LimitArgument>,
    },
    /// Which Machine of the Fleet runs automations.
    Machine {
        /// What to do with that choice.
        #[command(subcommand)]
        command: MachineCommand,
    },
}

/// The `--project` option every automation command takes.
#[derive(Debug, Args)]
pub(crate) struct ProjectArgument {
    /// The Project: a name, an id, or the start of an id.
    #[arg(long, value_name = "PROJECT")]
    project: ProjectRef,
}

/// Carries out an `automation` command.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `command` - What to do.
///
/// # Errors
///
/// Returns the daemon's refusal, in English with the way forward where there
/// is one, or any failure writing the answer.
pub(crate) async fn automation(
    client: &Client,
    command: AutomationCommand,
) -> Result<(), CliError> {
    match command {
        AutomationCommand::List { project, json } => list(client, project, json).await,
        AutomationCommand::Enable { name, project } => {
            enable(client, project.project.resolve(client).await?, name).await
        }
        AutomationCommand::Disable { name, project } => {
            disable(client, project.project.resolve(client).await?, name).await
        }
        AutomationCommand::RunNow { name, project } => {
            let (_, run) =
                on_project(client, project, |id| client.run_automation_now(id, name)).await?;
            out(&format!("Queued run {} of {}.\n", run.id, run.automation))
        }
        AutomationCommand::Log { name, project, run } => log(client, project, name, run).await,
        AutomationCommand::Limit { limit } => machine::limit(client, limit).await,
        AutomationCommand::Machine { command } => machine::machine(client, command).await,
    }
}

/// Resolves the Project the user named and makes `call` of it, turning the
/// daemon's refusal of an automation request into one English line.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `project` - The Project the user named.
/// * `call` - The request to make of the Project.
///
/// # Returns
///
/// The Project and the daemon's answer.
///
/// # Errors
///
/// Returns the Project lookup's failure or the daemon's refusal.
async fn on_project<T, F>(
    client: &Client,
    project: ProjectArgument,
    call: impl FnOnce(ProjectId) -> F,
) -> Result<(ProjectId, T), CliError>
where
    F: Future<Output = Result<T, ClientError>>,
{
    let project = project.project.resolve(client).await?;
    let answer = call(project).await.map_err(refused(project))?;
    Ok((project, answer))
}

/// Turns `name` off. An automation the settings no longer declare is turned
/// off too, though the daemon answers that it is unknown.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `project` - The Project.
/// * `name` - The automation.
///
/// # Errors
///
/// Returns any other refusal of the daemon, or a failure writing the answer.
async fn disable(
    client: &Client,
    project: ProjectId,
    name: AutomationName,
) -> Result<(), CliError> {
    match client.disable_automation(project, name).await {
        Ok(view) => out(&format!("{} is off.\n", view.name)),
        Err(ClientError::Daemon(Failure::Automation(AutomationFailure::Unknown {
            automation,
        }))) => out(&format!(
            "{automation} is off: the Project's settings don't declare it.\n"
        )),
        Err(error) => Err(refused(project)(error)),
    }
}

/// Refreshes the checkout and prints the Project's automations.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `project` - The Project the user named.
/// * `json` - Print the list as JSON instead of a table.
///
/// # Errors
///
/// Returns the daemon's refusal, the failure of a fetch that left nothing to
/// list, or any failure writing the answer.
async fn list(client: &Client, project: ProjectArgument, json: bool) -> Result<(), CliError> {
    let (project, list) = on_project(client, project, |id| client.refresh_automations(id)).await?;
    if let Some(failure) = unfetched(&list, project) {
        return Err(failure);
    }
    if json {
        return out(&json::pretty(&list)?);
    }
    if let Some(error) = &list.fetch_error {
        eprintln!(
            "Couldn't get the latest settings from the git remote: {}. Nothing new starts until that works; these are the last version read.",
            visible(error)
        );
    }
    if list.busy {
        eprintln!("A run of this Project is queued or running.");
    }
    if let Some((held, clause)) = machine::held_now(client, project).await {
        eprintln!("{}", held_sentence(&held, &clause));
    }
    out(&table(&list.automations))
}

/// Prints a run's log under the line that describes the run.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `project` - The Project the user named.
/// * `name` - The automation.
/// * `run` - The run to print, or `None` for the latest.
///
/// # Errors
///
/// Returns the daemon's refusal, or any failure writing the answer.
async fn log(
    client: &Client,
    project: ProjectArgument,
    name: AutomationName,
    run: Option<AutomationRunId>,
) -> Result<(), CliError> {
    let (project, log) =
        on_project(client, project, |id| client.automation_log(id, name, run)).await?;
    if let Some(report) = &log.run.pickup {
        let mut workspaces = client.list_workspaces(Some(project), false).await?;
        workspaces.extend(client.list_workspaces(Some(project), true).await?);
        let text = format!(
            "{}\n{}",
            run_line(&log.run),
            pickup::record(report, &workspaces)
        );
        return crate::out_document(&text);
    }
    let mut text = format!("{}\n", run_line(&log.run));
    if log.truncated {
        text.push_str("(the log is cut: this is its end)\n");
    }
    text.push_str(&log.text);
    if !log.text.ends_with('\n') {
        text.push('\n');
    }
    crate::out_document(&text)
}

/// Fetches the checkout, prints what `name` declares and what it takes issues
/// from, then enables exactly that, so the daemon refuses when it changed in
/// between. What it is by then is printed too.
///
/// # Arguments
///
/// * `client` - The connected daemon client.
/// * `project` - The Project.
/// * `name` - The automation.
///
/// # Errors
///
/// Returns the fetch's error when it failed and `name` isn't in the list,
/// whatever else the list holds, a refusal when `name` isn't declared, and a
/// refusal when what it does changed.
async fn enable(client: &Client, project: ProjectId, name: AutomationName) -> Result<(), CliError> {
    let list = client
        .refresh_automations(project)
        .await
        .map_err(refused(project))?;
    let Some(declared) = list.automations.iter().find(|view| view.name == name) else {
        if let Some(failure) = fetch_failure(&list, project) {
            return Err(failure);
        }
        return Err(CliError::Failed(describe(
            &AutomationFailure::Unknown { automation: name },
            project,
        )));
    };
    out(&shown(&list, declared))?;
    let enabled = client
        .enable_automation(project, name, list.shown_of(&declared.action))
        .await;
    if matches!(
        enabled,
        Err(ClientError::Daemon(Failure::Automation(
            AutomationFailure::CommandChanged { .. }
        )))
    ) {
        let now = client
            .list_automations(project)
            .await
            .map_err(refused(project))?;
        if let Some(declared) = now.automations.iter().find(|view| view.name == name) {
            out(&format!("\nNow:\n{}", shown(&now, declared)))?;
        }
    }
    let view = enabled.map_err(refused(project))?;
    out(&format!("{} is on.\n", view.name))?;
    match machine::held_now(client, project).await {
        Some((_, clause)) => out(&format!("It won't run here: {clause}.\n")),
        None => Ok(()),
    }
}

/// What the user approves by enabling `declared` of `list`: what it does and, for
/// a pickup, every place it takes issues from, the forge's repository included.
fn shown(list: &AutomationList, declared: &AutomationView) -> String {
    let scope = match declared.pickup {
        Some(_) => pickup::scope_lines(&list.links, list.repository.as_ref()),
        None => Vec::new(),
    };
    let mut text = enabling(declared);
    for (at, line) in scope.iter().enumerate() {
        let label = if at == 0 { "scope" } else { "" };
        let _infallible = writeln!(text, "  {label:<8} {line}");
    }
    text
}

/// What `enable` prints before it turns `declared` on: everything the user
/// approves, then how often it fires and what else bounds it.
fn enabling(declared: &AutomationView) -> String {
    let (name, every) = (declared.name, declared.every);
    match &declared.action {
        Action::Command { command, timeout } => format!(
            "Enabling {name}\n  command  {}\n  every    {every}\n  timeout  {timeout}\n",
            visible(command)
        ),
        Action::Pickup {
            issues,
            prompt,
            max_active,
            batch,
        } => format!(
            "Enabling {name}\n  issues   {}\n  prompt   {}\n{}  every    {every}\n  at once  {}\n",
            visible(issues),
            visible(prompt),
            if *batch {
                format!("  batch    one Session for all ready issues, up to {BATCH_MAX}\n")
            } else {
                String::new()
            },
            declared
                .pickup
                .as_ref()
                .map_or(*max_active, |status| status.limit)
                .get()
        ),
    }
}

/// The failure for a refresh whose fetch failed, whatever the list still
/// holds from an earlier fetch.
///
/// # Arguments
///
/// * `list` - The refreshed list.
/// * `project` - The Project, named in the message.
///
/// # Returns
///
/// The failure to exit with, or `None` when the fetch succeeded.
fn fetch_failure(list: &AutomationList, project: ProjectId) -> Option<CliError> {
    let reason = list.fetch_error.clone()?;
    Some(CliError::Failed(describe(
        &AutomationFailure::NoCheckout { reason },
        project,
    )))
}

/// The failure for a list that holds nothing because the checkout was never
/// fetched: the fetch failed and no earlier fetch left declarations.
///
/// # Arguments
///
/// * `list` - The refreshed list.
/// * `project` - The Project, named in the message.
///
/// # Returns
///
/// The failure to exit with, or `None` when the list is usable.
fn unfetched(list: &AutomationList, project: ProjectId) -> Option<CliError> {
    list.automations
        .is_empty()
        .then(|| fetch_failure(list, project))
        .flatten()
}

/// Turns a daemon refusal of an automation request into one English line,
/// leaving every other error as it is.
///
/// # Arguments
///
/// * `project` - The Project the request named, for the hints.
///
/// # Returns
///
/// A function for `map_err`.
fn refused(project: ProjectId) -> impl Fn(ClientError) -> CliError {
    move |error| match error {
        ClientError::Daemon(Failure::Automation(failure)) => {
            CliError::Failed(describe(&failure, project))
        }
        other => CliError::Client(other),
    }
}

/// One English line for a refusal, with the command that fixes it where
/// there is one.
///
/// # Arguments
///
/// * `failure` - What the daemon refused with.
/// * `project` - The Project, named in the hint.
///
/// # Returns
///
/// The message.
fn describe(failure: &AutomationFailure, project: ProjectId) -> String {
    let enable = |automation: &AutomationName| {
        format!("ensemblr automation enable --project {project} -- {automation}")
    };
    match failure {
        AutomationFailure::Unknown { automation } => format!(
            "no automation {automation} is declared; see `ensemblr automation list --project {project}`"
        ),
        AutomationFailure::NoCheckout { reason } => {
            format!(
                "the Project's automation checkout isn't ready: {}",
                visible(reason)
            )
        }
        AutomationFailure::CommandChanged { automation } => format!(
            "what {automation} does changed while you were enabling it; nothing was enabled. \
             Run `{}` again to see it",
            enable(automation)
        ),
        AutomationFailure::Off { automation } => {
            format!(
                "{automation} is off; turn it on with `{}`",
                enable(automation)
            )
        }
        AutomationFailure::Changed { automation } => format!(
            "what {automation} does changed since it was enabled, so it stays off; \
             review and enable it again with `{}`",
            enable(automation)
        ),
        AutomationFailure::Busy { running } => {
            format!("a run of {running} holds this Project; wait until it ends")
        }
        AutomationFailure::UnknownRun => {
            "no such run; only the last 50 runs of an automation are kept".to_owned()
        }
        AutomationFailure::StoreFailed => {
            "the automation's store couldn't be read or written; the daemon's log says why"
                .to_owned()
        }
        AutomationFailure::Updating => "an update is installing; try again in a moment".to_owned(),
        AutomationFailure::Held {
            held,
            selected,
            machines,
        } => held_text(
            held,
            selected.as_deref(),
            &machines.iter().collect::<Vec<_>>(),
        ),
        AutomationFailure::SelectionChanged => {
            "the choice changed meanwhile; nothing was done".to_owned()
        }
        AutomationFailure::NotAMember => "no such member of the Fleet".to_owned(),
        AutomationFailure::RepositoryUnknown { automation, why } => format!(
            "{automation} stays off: it can't be told which repository it would read.\n{}",
            pickup::skipped(why)
        ),
    }
}

/// The automations as a table: name, state, every, next due, latest run.
///
/// # Arguments
///
/// * `views` - The automations, by name.
///
/// # Returns
///
/// The text, one row each under a header; a note when there are none.
fn table(views: &[AutomationView]) -> String {
    if views.is_empty() {
        return "No automations are declared in the Project's Base branch.\n".to_owned();
    }
    let mut text = format!(
        "{:<24} {:<8} {:<8} {:<8} {:<18} {}\n",
        "NAME", "KIND", "STATE", "EVERY", "NEXT DUE", "LATEST RUN"
    );
    for view in views {
        let next = view.next_due_at.map_or_else(|| "-".to_owned(), time);
        let latest = view
            .latest
            .as_ref()
            .map_or_else(|| "-".to_owned(), run_line);
        let _infallible = writeln!(
            text,
            "{:<24} {:<8} {:<8} {:<8} {:<18} {}",
            view.name,
            kind_word(&view.action),
            state_word(view.state),
            view.every.to_string(),
            next,
            latest
        );
    }
    text
}

/// The word for a kind of automation: a pickup that batches has its own.
const fn kind_word(action: &Action) -> &'static str {
    match action {
        Action::Command { .. } => "command",
        Action::Pickup { batch: true, .. } => "batch",
        Action::Pickup { .. } => "pickup",
    }
}

/// The word for a state.
const fn state_word(state: AutomationState) -> &'static str {
    match state {
        AutomationState::Off => "off",
        AutomationState::On => "on",
        AutomationState::Changed
        | AutomationState::LinksChanged
        | AutomationState::RepositoryChanged => "changed",
        AutomationState::Failing => "failing",
    }
}

/// The word for a run's outcome.
const fn outcome_word(outcome: RunOutcome) -> &'static str {
    match outcome {
        RunOutcome::Queued => "queued",
        RunOutcome::Running => "running",
        RunOutcome::Succeeded => "succeeded",
        RunOutcome::Failed => "failed",
        RunOutcome::TimedOut => "timed-out",
        RunOutcome::Cancelled => "cancelled",
        RunOutcome::FetchFailed => "fetch-failed",
    }
}

/// A run in one line: its id, outcome, start and exit code.
///
/// # Arguments
///
/// * `run` - The run.
///
/// # Returns
///
/// For example `run 0192… succeeded, started 2026-12-20 14:05 UTC, exit 0`.
fn run_line(run: &AutomationRunView) -> String {
    let mut line = format!("{} {}", outcome_word(run.outcome), run.id);
    let _infallible = match run.started_at {
        Some(started) => write!(line, ", started {}", time(started)),
        None => write!(line, ", queued {}", time(run.queued_at)),
    };
    if let Some(code) = run.exit_code {
        let _infallible = write!(line, ", exit {code}");
    }
    if let Some(reason) = &run.reason {
        let _infallible = write!(line, ", {}", visible(reason));
    }
    line
}

/// `millis` since the Unix epoch as `YYYY-MM-DD HH:MM UTC`.
fn time(millis: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(millis).map_or_else(
        || millis.to_string(),
        |moment| moment.format("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{AutomationRunView, RunOutcome};

    use super::{run_line, table, unfetched};

    #[test]
    fn a_run_without_a_recorded_start_is_labelled_queued_not_started() {
        let mut run: AutomationRunView = serde_json::from_value(serde_json::json!({
            "id": "0190f0e2-6c1e-7b1a-9f00-0000000000d1",
            "automation": "nightly",
            "cause": "interval",
            "outcome": "fetch_failed",
            "queued_at": 1_766_239_500_000_i64,
            "started_at": null,
            "ended_at": null,
            "exit_code": null,
            "reason": null
        }))
        .unwrap();
        assert!(matches!(run.outcome, RunOutcome::FetchFailed));

        let line = run_line(&run);
        assert!(line.contains(", queued 2025-12-20"), "{line}");
        assert!(!line.contains("started"), "{line}");

        run.started_at = Some(1_766_239_500_000);
        assert!(run_line(&run).contains(", started "));
    }

    #[test]
    fn the_tables_columns_line_up_under_their_headings() {
        let view = serde_json::from_value(serde_json::json!({
            "name": "nightly",
            "action": { "kind": "command", "command": "true", "timeout": "10m" },
            "every": "1h",
            "state": "off",
            "enabled_at": null,
            "last_fired_at": null,
            "next_due_at": null,
            "latest": null,
            "pickup": null
        }))
        .unwrap();

        let printed = table(&[view]);
        let mut lines = printed.lines();
        let (header, row) = (lines.next().unwrap(), lines.next().unwrap());

        for (heading, value) in [
            ("KIND", "command"),
            ("STATE", "off"),
            ("EVERY", "1h"),
            ("NEXT DUE", "-"),
        ] {
            assert_eq!(header.find(heading), row.find(value), "{printed}");
        }
    }

    #[test]
    fn a_list_of_a_never_fetched_project_whose_fetch_failed_is_a_failure() {
        let project = "0190f0e2-6c1e-7b1a-9f00-0000000000a1".parse().unwrap();
        let mut list: ensemblr_client::AutomationList = serde_json::from_value(serde_json::json!({
            "project": "0190f0e2-6c1e-7b1a-9f00-0000000000a1",
            "automations": [],
            "busy": false,
            "fetch_error": "remote unreachable",
            "active_pickups": 0,
            "links": [],
            "links_shown": vec![0; 32]
        }))
        .unwrap();
        assert!(unfetched(&list, project).is_some());
        list.fetch_error = None;
        assert!(unfetched(&list, project).is_none());
    }
}
