//! Human-readable Machine choices and holds.

use crate::render::visible;
use ensemblr_client::{AutomationHost, Client, MachineRef, RepositoryHost};
use ensemblr_core::ProjectId;
use ensemblr_core::fleet::automations::Held;

/// Who runs automations, who turns this Machine away and who is waited for, a
/// line each.
pub(crate) fn state(host: &AutomationHost) -> String {
    if !host.fleet {
        return "This Machine is not in a Fleet, so it runs its own automations.\n".to_owned();
    }
    let mut selected = host.selected.as_ref().map_or_else(
        || "No Machine is chosen, so no automation runs.\n".to_owned(),
        |machine| format!("Automations run on {}.\n", visible(&machine.name)),
    );
    if let Some(held @ (Held::TurnedAway { .. } | Held::SharedIssues { .. })) = &host.held {
        let by: Vec<&MachineRef> = host.turned_away.iter().collect();
        let clause = held_text(held, host.selected.as_ref(), &by);
        selected = format!("{selected}{}\n", held_sentence(held, &clause));
    }
    let selected = host.stopping.iter().fold(selected, |text, entry| {
        format!(
            "{text}Waiting for {} to stop.\n",
            visible(&entry.machine.name)
        )
    });
    host.repositories.iter().fold(selected, |text, row| {
        format!("{text}{}", repository_state(row))
    })
}

/// Describes the selected Machine and every hold for `row` in one output line.
fn repository_state(row: &RepositoryHost) -> String {
    let machine = row
        .selected
        .as_ref()
        .map_or_else(|| "no Machine".to_owned(), |it| visible(&it.name));
    let mode = if row.follows {
        "follows default"
    } else {
        "exception"
    };
    let waits = row
        .stopping
        .iter()
        .map(|it| visible(&it.machine.name))
        .collect::<Vec<_>>()
        .join(", ");
    let held = row.held.as_ref().map_or_else(String::new, |held| {
        held_text(
            held,
            row.selected.as_ref(),
            &row.stopping
                .iter()
                .map(|it| &it.machine)
                .collect::<Vec<_>>(),
        )
    });
    format!(
        "{}: {machine} ({mode}). {}{}\n",
        visible(&row.repository),
        if waits.is_empty() {
            String::new()
        } else {
            format!("Waiting for {waits} to stop. ")
        },
        held
    )
}

/// Why this Machine starts nothing for `project`, when it doesn't, with
/// [`held_text`]'s clause for it: by the Machine chosen for its repository,
/// else by the default. `None` when it does, or when the daemon can't say,
/// since this only adds a note to other output.
pub(crate) async fn held_now(client: &Client, project: ProjectId) -> Option<(Held, String)> {
    let host = client.automation_host().await.ok()?;
    let known = client.list_projects().await.ok()?;
    let origin = known
        .into_iter()
        .find(|it| it.id == project)
        .and_then(|it| it.origin);
    let own = host
        .repositories
        .iter()
        .find(|row| Some(&row.repository) == origin.as_ref());
    let (held, selected) = own.map_or((&host.held, &host.selected), |row| {
        (&row.held, &row.selected)
    });
    let held = held.clone()?;
    let clause = held_text(&held, selected.as_ref(), &named_by(&held, &host));
    Some((held, clause))
}

/// The Machines `held` is about, as `host` names them.
fn named_by<'a>(held: &Held, host: &'a AutomationHost) -> Vec<&'a MachineRef> {
    let keys = match held {
        Held::TurnedAway { machines } | Held::WaitingFor { machines } => machines.as_slice(),
        Held::SharedIssues { machine, .. } => std::slice::from_ref(machine),
        _ => &[],
    };
    let rows = &host.repositories;
    keys.iter()
        .filter_map(|key| {
            host.selected
                .iter()
                .chain(&host.turned_away)
                .chain(host.stopping.iter().map(|it| &it.machine))
                .chain(rows.iter().flat_map(|row| &row.selected))
                .chain(
                    rows.iter()
                        .flat_map(|row| &row.stopping)
                        .map(|it| &it.machine),
                )
                .find(|machine| machine.key == *key)
        })
        .collect()
}

/// One English clause for why a Machine starts nothing.
pub(crate) fn held_text(
    held: &Held,
    selected: Option<&MachineRef>,
    about: &[&MachineRef],
) -> String {
    match held {
        Held::Elsewhere { .. } => format!(
            "automations run on {}, not on this Machine",
            selected.map_or_else(|| "another Machine".to_owned(), |it| visible(&it.name))
        ),
        Held::RepositoryUnreadable => {
            let machine = about
                .first()
                .copied()
                .or(selected)
                .map_or_else(|| "this Machine".to_owned(), |it| visible(&it.name));
            format!("{machine} can't read this repository's git remote. Check the clone there")
        }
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
        Held::SharedIssues {
            repository,
            machine,
            from,
        } => {
            let name = about
                .iter()
                .find(|it| it.key == *machine)
                .map_or_else(|| machine.fingerprint(), |it| visible(&it.name));
            if from.is_unknown() {
                return format!(
                    "a pickup's Workspace on {name}, \"{}\", is still open, and which issues it holds can't be read there; archive that Workspace, or clone its repository again if it is missing",
                    visible(repository)
                );
            }
            format!(
                "shares issues with {} on {name}: {}; run both repositories on one Machine",
                visible(repository),
                visible(&from.to_string())
            )
        }
        Held::Leaving => "this Machine is leaving the Fleet".to_owned(),
    }
}

/// `clause`, [`held_text`]'s for `held`, as a sentence: its first letter
/// capital, a full stop after it. A clause that starts with a Machine's name
/// keeps the name as it is written.
pub(crate) fn held_sentence(held: &Held, clause: &str) -> String {
    if matches!(held, Held::TurnedAway { .. } | Held::RepositoryUnreadable) {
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

/// Describes selecting `key` named `name` for `repositories` in `host`.
/// Returns the question shown before making the choice.
pub(super) fn selection_question(
    host: &AutomationHost,
    repositories: &[String],
    key: ensemblr_core::fleet::MachineKey,
    name: &str,
) -> String {
    let old = if repositories.is_empty() {
        host.selected.iter().collect::<Vec<_>>()
    } else {
        repositories
            .iter()
            .filter_map(|repository| {
                host.repositories
                    .iter()
                    .find(|row| row.repository == *repository)
                    .map_or(host.selected.as_ref(), |row| row.selected.as_ref())
            })
            .collect()
    };
    let stops = old
        .iter()
        .filter(|machine| machine.key != key)
        .map(|machine| visible(&machine.name))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let stops = if stops.is_empty() {
        String::new()
    } else {
        format!(
            " {} stops first; work already started there runs to its end.",
            stops.join(", ")
        )
    };
    let what = if repositories.is_empty() {
        "automations".to_owned()
    } else {
        format!(
            "automations of {}",
            repositories
                .iter()
                .map(|it| visible(it))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    format!("Run {what} on {name}?{stops}")
}
