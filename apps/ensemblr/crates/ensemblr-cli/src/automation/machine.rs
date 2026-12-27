//! `ensemblr automation limit` and `ensemblr automation machine
//! show|set|give-up`: what this Machine keeps for itself, and which Machine of
//! the Fleet runs automations (ADR 0276).

use std::str::FromStr;

use clap::Subcommand;
use ensemblr_client::{
    AutomationFailure, AutomationHost, Client, ClientError, Failure, MachineRef, Stopping,
};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Held;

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
    /// Run automations on a member of the Fleet, and nowhere else.
    Set {
        /// The member's name, or the start of its fingerprint.
        member: String,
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
        MachineCommand::Set { member, yes } => set(client, &member, yes).await,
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
async fn set(client: &Client, member: &str, yes: bool) -> Result<(), CliError> {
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
    let stops = match &host.selected {
        Some(old) if old.key != key => format!(
            " {} stops first; work already started there runs to its end.",
            visible(&old.name)
        ),
        _ => String::new(),
    };
    if !yes && !fleet::ask(&format!("Run automations on {name}?{stops}"))? {
        return out("Nothing changed.\n");
    }
    let host = client
        .select_automation_machine(key)
        .await
        .map_err(refusal)?;
    out(&format!(
        "{}Turn on what it should run with `ensemblr automation enable`, on {name}.\n",
        state(&host)
    ))
}

/// `machine give-up`: asks, unless `yes`, then takes `member` off the list the
/// selected Machine waits for.
async fn give_up(client: &Client, member: &str, yes: bool) -> Result<(), CliError> {
    let host = client.automation_host().await.map_err(refusal)?;
    let waited = waited_for(&host.stopping, member)?;
    let name = visible(&waited.machine.name);
    let selected = host
        .selected
        .as_ref()
        .map_or_else(|| "The selected Machine".to_owned(), |it| visible(&it.name));
    let question = format!(
        "{name} won't come back? {selected} stops waiting for it. If it is still on somewhere, \
         it can run automations too until it reaches your Fleet again, and what is running there \
         then goes on to its end."
    );
    if !yes && !fleet::ask(&question)? {
        return out("Nothing changed.\n");
    }
    let host = client
        .give_up_automation_machine(waited.machine.key, waited.pick)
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
fn waited_for<'a>(stopping: &'a [Stopping], text: &str) -> Result<&'a Stopping, CliError> {
    let compact = |text: &str| {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let wanted = compact(text);
    let starts = |key: MachineKey| !wanted.is_empty() && key.to_hex().starts_with(&wanted);
    let named: Vec<&Stopping> = stopping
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

/// Who runs automations, who turns this Machine away and who is waited for, a
/// line each.
fn state(host: &AutomationHost) -> String {
    if !host.fleet {
        return "This Machine is not in a Fleet, so it runs its own automations.\n".to_owned();
    }
    let mut selected = host.selected.as_ref().map_or_else(
        || "No Machine is chosen, so no automation runs.\n".to_owned(),
        |machine| format!("Automations run on {}.\n", visible(&machine.name)),
    );
    if let Some(held @ Held::TurnedAway { .. }) = &host.held {
        let by: Vec<&MachineRef> = host.turned_away.iter().collect();
        let clause = held_text(held, host.selected.as_ref(), &by);
        selected = format!("{selected}{}\n", held_sentence(held, &clause));
    }
    host.stopping.iter().fold(selected, |text, entry| {
        format!(
            "{text}Waiting for {} to stop.\n",
            visible(&entry.machine.name)
        )
    })
}

/// Why this Machine starts nothing, when it doesn't, with [`held_text`]'s
/// clause for it; `None` when it does, or when the daemon can't say, since this
/// only adds a note to other output.
pub(super) async fn held_now(client: &Client) -> Option<(Held, String)> {
    let host = client.automation_host().await.ok()?;
    let named: Vec<&MachineRef> = if host.turned_away.is_empty() {
        host.stopping.iter().map(|entry| &entry.machine).collect()
    } else {
        host.turned_away.iter().collect()
    };
    let clause = held_text(host.held.as_ref()?, host.selected.as_ref(), &named);
    host.held.clone().map(|held| (held, clause))
}

/// One English clause for why a Machine starts nothing.
pub(super) fn held_text(
    held: &Held,
    selected: Option<&MachineRef>,
    about: &[&MachineRef],
) -> String {
    match held {
        Held::Elsewhere { .. } => format!(
            "automations run on {}, not on this Machine",
            selected.map_or_else(|| "another Machine".to_owned(), |it| visible(&it.name))
        ),
        Held::NoSelection => {
            "no Machine is chosen; choose one with `ensemblr automation machine set NAME`"
                .to_owned()
        }
        Held::TurnedAway { .. } => {
            let names: Vec<String> = about.iter().map(|it| visible(&it.name)).collect();
            format!(
                "{} won't let this Machine in, as happens once it was removed from the Fleet; \
                 a Machine that is gone for good can be taken out with `ensemblr fleet remove NAME`",
                names.join(", ")
            )
        }
        Held::WaitingFor { .. } => {
            let names: Vec<String> = about.iter().map(|it| visible(&it.name)).collect();
            format!("waiting for {} to stop", names.join(", "))
        }
        Held::Unasked => "this Machine asks the Fleet before it starts anything".to_owned(),
        Held::Leaving => "this Machine is leaving the Fleet".to_owned(),
    }
}

/// `clause`, [`held_text`]'s for `held`, as a sentence: its first letter
/// capital, a full stop after it. A clause that starts with a Machine's name
/// keeps the name as it is written.
pub(super) fn held_sentence(held: &Held, clause: &str) -> String {
    if matches!(held, Held::TurnedAway { .. }) {
        return format!("{clause}.");
    }
    let mut letters = clause.chars();
    let first: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .collect();
    format!("{first}{}.", letters.as_str())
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
mod tests {
    use super::*;

    /// The Machine `byte` names.
    fn machine(byte: u8, name: &str) -> MachineRef {
        MachineRef {
            key: MachineKey([byte; 32]),
            environment: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn a_machine_turned_away_is_told_by_whom_and_the_way_out() {
        let by = machine(1, "macbook");
        let held = Held::TurnedAway {
            machines: vec![by.key],
        };

        let says = held_text(&held, None, &[&by]);

        assert!(
            says.starts_with("macbook won't let this Machine in"),
            "{says}"
        );
        assert!(says.contains("`ensemblr fleet remove NAME`"), "{says}");
    }

    #[test]
    fn the_state_of_a_machine_turned_away_names_who_did_it() {
        let by = machine(1, "macbook");
        let host = AutomationHost {
            environment: by.environment,
            fleet: true,
            selected: Some(machine(2, "studio")),
            stopping: Vec::new(),
            held: Some(Held::TurnedAway {
                machines: vec![by.key],
            }),
            turned_away: vec![by],
            limit: None,
            needs_selection: false,
        };

        let says = state(&host);

        assert!(
            says.starts_with("Automations run on studio.\nmacbook won't let this Machine in"),
            "{says}"
        );
        assert!(says.ends_with("`ensemblr fleet remove NAME`.\n"), "{says}");
    }

    #[test]
    fn a_refused_choice_says_why_and_names_who_is_waited_for() {
        let busy = AutomationFailure::Held {
            held: Held::WaitingFor {
                machines: vec![MachineKey([1; 32])],
            },
            selected: Some(Box::new(machine(2, "studio"))),
            machines: vec![machine(1, "macbook"), machine(3, "mini")],
        };
        for (failure, says) in [
            (busy, "waiting for macbook, mini to stop"),
            (
                AutomationFailure::SelectionChanged,
                "the choice changed meanwhile; nothing was done",
            ),
            (AutomationFailure::NotAMember, "no such member of the Fleet"),
        ] {
            let refused = refusal(ClientError::Daemon(Failure::Automation(failure)));

            assert!(matches!(&refused, CliError::Failed(text) if text == says));
        }
    }
}
