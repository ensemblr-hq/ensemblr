//! Repository choices use the same monotone picks as the default.

use super::{Duties, Duty, FleetList, Held, MachineKey, Pick, for_repository, is_member, selected};

/// Returns whether `repository` has no row or its full winning pick matches
/// the default's, before removed winners are filtered through membership.
#[must_use]
pub fn follows(list: &FleetList, repository: &str) -> bool {
    list.repositories
        .get(repository)
        .is_none_or(|row| latest(row) == latest(&list.automations))
}

/// Returns the highest selecting pick and its target in `duties`.
fn latest(duties: &Duties) -> Option<(Pick, MachineKey)> {
    duties
        .latest()
        .and_then(|machine| duties.get(machine).map(|duty| (duty.picked, machine)))
}

/// Returns `list` with `repositories` selected on `machine` by `by`.
/// Empty repositories move the default and followers; `None` restores following.
/// Unchanged requests preserve the whole list.
///
/// # Errors
/// Returns `Held::NoSelection` for an absent default or nonmember target,
/// or `Held::SharedIssues` when a move splits overlapping pickups.
pub fn select(
    list: &FleetList,
    repositories: &[String],
    machine: Option<MachineKey>,
    by: MachineKey,
) -> Result<FleetList, Held> {
    let target = machine
        .or_else(|| selected(list))
        .filter(|key| is_member(list, *key))
        .ok_or(Held::NoSelection)?;
    let default = repositories.is_empty() || machine.is_none();
    if unchanged(list, repositories, target, default) {
        return Ok(list.clone());
    }
    let pick = next_pick(list, by);
    let next = FleetList {
        repositories: moving_rows(list, repositories, target, pick, default),
        automations: if default {
            picking(&list.automations, target, pick)
        } else {
            list.automations.clone()
        },
        ..list.clone()
    };
    if let Some(held) = super::sources::refusal(list, &next) {
        return Err(held);
    }
    Ok(next)
}

/// Returns whether `repositories` already run on `target` with the requested
/// `default` relationship in `list` and still have permission under that pick.
fn unchanged(list: &FleetList, repositories: &[String], target: MachineKey, default: bool) -> bool {
    if default {
        selected(list) == Some(target)
            && list.automations.get(target).and_then(Duty::owed).is_some()
            && repositories
                .iter()
                .all(|repository| follows(list, repository))
    } else {
        repositories.iter().all(|repository| {
            if follows(list, repository) {
                return false;
            }
            let scoped = for_repository(list, Some(repository));
            selected(&scoped) == Some(target)
                && scoped
                    .automations
                    .get(target)
                    .and_then(Duty::owed)
                    .is_some()
        })
    }
}

/// Returns rows from `list` with `repositories`, and followers when `default`
/// moves, picking `target` under the one `pick`.
fn moving_rows(
    list: &FleetList,
    repositories: &[String],
    target: MachineKey,
    pick: Pick,
    default: bool,
) -> std::collections::BTreeMap<String, Duties> {
    list.repositories
        .keys()
        .chain(repositories)
        .map(|key| {
            let row = list.repositories.get(key).cloned().unwrap_or_default();
            let moving = repositories.contains(key) || (default && follows(list, key));
            (
                key.clone(),
                if moving {
                    picking(&row, target, pick)
                } else {
                    row
                },
            )
        })
        .collect()
}

/// Returns a pick by `by` above all default and repository revisions in `list`.
fn next_pick(list: &FleetList, by: MachineKey) -> Pick {
    let highest = std::iter::once(&list.automations)
        .chain(list.repositories.values())
        .flat_map(Duties::iter)
        .map(|(_, duty)| duty.picked.revision)
        .max()
        .unwrap_or_default();
    Pick {
        revision: highest.saturating_add(1),
        by,
    }
}

/// Returns `duties` with `target` picked under `pick`, preserving its stop.
fn picking(duties: &Duties, target: MachineKey, pick: Pick) -> Duties {
    duties.with(
        target,
        Duty {
            picked: pick,
            stopped: duties.get(target).and_then(|duty| duty.stopped),
        },
    )
}
