//! `ensemblr automation limit` and `ensemblr automation machine
//! show|set|follow|give-up`: what this Machine keeps for itself, and which
//! Machine of the Fleet runs automations, by default or for one repository
//! (ADR 0276, 0316).

use std::str::FromStr;

use clap::Subcommand;
use ensemblr_client::{AutomationFailure, Client, ClientError, Failure, MachineGiveUp};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;

mod project;
mod text;

use text::state;
pub(super) use text::{held_now, held_sentence, held_text};

use crate::render::visible;
use crate::{CliError, fleet, json, out};

/// What to do about the Machine that runs automations.
#[derive(Debug, Subcommand)]
pub(crate) enum MachineCommand {
    /// The selected Machine, and who it waits for.
    Show {
        /// Print it as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Make a member of the Fleet the default Machine, or with --project run
    /// those repositories on it and leave the default as it is.
    Set {
        /// The member's name, or the start of its fingerprint.
        member: String,
        /// Projects by name, id, or canonical host/path; omit to move the default.
        #[arg(long = "project")]
        projects: Vec<String>,
        /// Don't ask first.
        #[arg(long)]
        yes: bool,
    },
    /// Make repositories follow the default Machine again.
    Follow {
        /// Projects by name, id, or canonical host/path.
        #[arg(long = "project", required = true)]
        projects: Vec<String>,
        /// Don't ask first.
        #[arg(long)]
        yes: bool,
    },
    /// Stop waiting for a Machine that won't come back.
    GiveUp {
        /// Its name, or the start of its fingerprint.
        member: String,
        /// Don't ask first.
        #[arg(long)]
        yes: bool,
    },
}

/// What `limit` is given: a number, or `default` for none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LimitArgument(Option<PickupLimit>);

impl FromStr for LimitArgument {
    type Err = String;

    /// The limit `text` spells.
    ///
    /// # Errors
    ///
    /// A message naming what is allowed.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if text == "default" {
            return Ok(Self(None));
        }
        text.parse()
            .ok()
            .and_then(PickupLimit::new)
            .map(|limit| Self(Some(limit)))
            .ok_or_else(|| {
                format!(
                    "a limit is from {} to {}, or `default`",
                    PickupLimit::MIN,
                    PickupLimit::MAX
                )
            })
    }
}

/// Shows this Machine's limit, or sets it first.
///
/// # Errors
///
/// The daemon's refusal, or a failure writing the answer.
pub(super) async fn limit(client: &Client, limit: Option<LimitArgument>) -> Result<(), CliError> {
    let host = match limit {
        Some(LimitArgument(limit)) => client.set_automation_limit(limit).await,
        None => client.automation_host().await,
    }
    .map_err(refusal)?;
    out(&match host.limit.map(PickupLimit::get) {
        None => {
            "This Machine works on as many issues at once as each repository says.\n".to_owned()
        }
        Some(1) => "This Machine works on at most 1 issue of a repository at once.\n".to_owned(),
        Some(most) => {
            format!("This Machine works on at most {most} issues of a repository at once.\n")
        }
    })
}

/// Carries out a `machine` command.
///
/// # Errors
///
/// The daemon's refusal, a name nobody has, or a failure to ask or to write.
pub(super) async fn machine(client: &Client, command: MachineCommand) -> Result<(), CliError> {
    match command {
        MachineCommand::Show { json } => show(client, json).await,
        MachineCommand::Set {
            member,
            projects,
            yes,
        } => set(client, &member, &projects, yes).await,
        MachineCommand::Follow { projects, yes } => follow(client, &projects, yes).await,
        MachineCommand::GiveUp { member, yes } => give_up(client, &member, yes).await,
    }
}

/// `machine show`.
async fn show(client: &Client, json: bool) -> Result<(), CliError> {
    let host = client.automation_host().await.map_err(refusal)?;
    if json {
        return out(&json::pretty(&host)?);
    }
    out(&state(&host))
}

/// `machine set`: asks, unless `yes`, then selects `member`.
async fn set(
    client: &Client,
    member: &str,
    projects: &[String],
    yes: bool,
) -> Result<(), CliError> {
    let host = client.automation_host().await.map_err(refusal)?;
    if !host.fleet {
        return Err(CliError::Failed(
            "this Machine is not in a Fleet, so it runs its own automations".to_owned(),
        ));
    }
    let view = client.fleet_view().await?;
    let key = fleet::find(&view.list, member)?;
    let name = view
        .list
        .members
        .get(&key)
        .map_or_else(|| key.fingerprint(), |found| visible(&found.name));
    let repositories = project::resolve(client, projects).await?;
    if !yes && !fleet::ask(&text::selection_question(&host, &repositories, key, &name))? {
        return out("Nothing changed.\n");
    }
    let host = client
        .select_automation_repositories(repositories.clone(), Some(key), None)
        .await
        .map_err(|error| scoped_refusal(error, &repositories))?;
    out(&format!(
        "{}Turn on what it should run with `ensemblr automation enable`, on {name}.\n",
        state(&host)
    ))
}

/// Makes `projects` follow the default, returning its host or a refusal.
async fn follow(client: &Client, projects: &[String], yes: bool) -> Result<(), CliError> {
    let repositories = project::resolve(client, projects).await?;
    if !yes
        && !fleet::ask(&format!(
            "Use the default Machine for {}?",
            repositories.join(", ")
        ))?
    {
        return out("Nothing changed.\n");
    }
    let host = client
        .select_automation_repositories(repositories.clone(), None, None)
        .await
        .map_err(|error| scoped_refusal(error, &repositories))?;
    out(&state(&host))
}

/// Adds the requested repositories to a refusal so both sides are named.
fn scoped_refusal(error: ClientError, repositories: &[String]) -> CliError {
    let error = refusal(error);
    match error {
        CliError::Failed(reason) if !repositories.is_empty() => CliError::Failed(format!(
            "{}: {reason}",
            repositories
                .iter()
                .map(|it| visible(it))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        other => other,
    }
}

/// `machine give-up`: asks, unless `yes`, then takes `member` off the list the
/// selected Machine waits for.
async fn give_up(client: &Client, member: &str, yes: bool) -> Result<(), CliError> {
    let host = client.automation_host().await.map_err(refusal)?;
    let waited = waited_for(&host.give_up, member)?;
    let name = visible(&waited.machine.name);
    let selected = host
        .selected
        .as_ref()
        .map_or_else(|| "The selected Machine".to_owned(), |it| visible(&it.name));
    let scopes = waited
        .scopes
        .iter()
        .map(|scope| {
            scope
                .repository
                .as_deref()
                .map_or_else(|| "the default".to_owned(), visible)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let question = format!(
        "Stop waiting for {name} ({scopes})? Do this if it won't come back. {selected} then no longer waits for it to stop. If it is still on somewhere, \
         it can run automations too until it reaches your Fleet again, and what is running there \
         then goes on to its end."
    );
    if !yes && !fleet::ask(&question)? {
        return out("Nothing changed.\n");
    }
    let host = client
        .give_up_automation_machine(waited.machine.key, waited.scopes.clone())
        .await
        .map_err(refusal)?;
    out(&state(&host))
}

/// The entry of `stopping` that `text` names, by its name or by the start of
/// its key or fingerprint.
///
/// # Errors
///
/// [`CliError::Usage`] when none or more than one does.
fn waited_for<'a>(
    stopping: &'a [MachineGiveUp],
    text: &str,
) -> Result<&'a MachineGiveUp, CliError> {
    let compact = |text: &str| {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let wanted = compact(text);
    let starts = |key: MachineKey| !wanted.is_empty() && key.to_hex().starts_with(&wanted);
    let named: Vec<&MachineGiveUp> = stopping
        .iter()
        .filter(|entry| entry.machine.name.eq_ignore_ascii_case(text.trim()))
        .collect();
    let matches = if named.is_empty() {
        stopping
            .iter()
            .filter(|entry| starts(entry.machine.key))
            .collect()
    } else {
        named
    };
    match matches.as_slice() {
        [one] => Ok(one),
        [] => Err(CliError::Usage(format!(
            "no Machine named `{}` is being waited for; `ensemblr automation machine show` shows them",
            text.trim()
        ))),
        _ => Err(CliError::Usage(format!(
            "`{}` matches more than one Machine; give more of its fingerprint",
            text.trim()
        ))),
    }
}

/// The daemon's refusal of a choice or a limit, in one English line.
fn refusal(error: ClientError) -> CliError {
    match error {
        ClientError::Daemon(Failure::Automation(failure)) => CliError::Failed(match failure {
            AutomationFailure::SelectionChanged => {
                "the choice changed meanwhile; nothing was done".to_owned()
            }
            AutomationFailure::Held {
                held,
                selected,
                machines,
            } => held_text(
                &held,
                selected.as_deref(),
                &machines.iter().collect::<Vec<_>>(),
            ),
            other => other.to_string(),
        }),
        other => CliError::Client(other),
    }
}

#[cfg(test)]
mod tests;
