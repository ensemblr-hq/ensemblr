//! What the dialog that chooses a Machine offers to turn on there: every
//! automation the Machine can run, each ticked or not (ADR 0276).

use ensemblr_client::{AutomationList, AutomationView, PickupLinks, PickupRepository};
use ensemblr_core::automation::declaration::Shown;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};

/// A repository as one Environment has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Repo {
    /// Its Project there.
    pub(crate) project: ProjectId,
    /// What names the repository on every Environment: its `origin`, else
    /// something no other Environment has.
    pub(crate) key: String,
    /// What the dialog calls it.
    pub(crate) label: String,
}

/// One Environment's repositories and the automations they declare.
#[derive(Debug, Clone)]
pub(crate) struct Survey {
    /// The Environment.
    pub(crate) env: EnvironmentId,
    /// Every Project it has.
    pub(crate) repos: Vec<Repo>,
    /// The lists of the Projects that declare an automation.
    pub(crate) lists: Vec<AutomationList>,
}

impl Survey {
    /// This survey with `lists` in place of those it has of the same Projects.
    #[must_use]
    pub(crate) fn with(self, lists: Vec<AutomationList>) -> Self {
        let kept: Vec<AutomationList> = self
            .lists
            .into_iter()
            .filter(|had| lists.iter().all(|new| new.project != had.project))
            .collect();
        Self {
            lists: kept.into_iter().chain(lists).collect(),
            ..self
        }
    }
}

/// One automation the target can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    /// It, as the target declares it.
    pub(crate) view: AutomationView,
    /// What turning it on approves: its text, and the Issue links in effect at
    /// the target.
    pub(crate) shown: Shown,
    /// It runs at the target now.
    pub(crate) on: bool,
    /// The dialog's box.
    pub(crate) ticked: bool,
}

/// One repository's automations at the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    /// The Project at the target.
    pub(crate) project: ProjectId,
    /// The repository.
    pub(crate) label: String,
    /// The Issue links in effect at the target, which its pickups go by; none
    /// without a pickup.
    pub(crate) links: Vec<PickupLinks>,
    /// The repository its pickups' forge issues come from at the target; `None`
    /// without a pickup.
    pub(crate) repository: Option<PickupRepository>,
    /// Its automations.
    pub(crate) automations: Vec<Offered>,
}

/// What the dialog shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The repositories of the target that declare an automation.
    pub(crate) offers: Vec<Offer>,
    /// The repositories that declare one elsewhere and aren't at the target.
    pub(crate) missing: Vec<String>,
    /// The Machine selected now couldn't be read, so what runs there ticked
    /// nothing.
    pub(crate) unread: bool,
}

impl Plan {
    /// Every repository the choice moves that declares an automation, by name.
    pub(crate) fn moved(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .offers
            .iter()
            .map(|offer| offer.label.clone())
            .chain(self.missing.iter().cloned())
            .collect();
        names.sort();
        names
    }
}

/// Whether an automation in `state` runs.
const fn runs(state: AutomationState) -> bool {
    matches!(state, AutomationState::On | AutomationState::Failing)
}

/// Whether `survey` runs the automation `name` of the repository `key` and shows
/// the same of it as `shown`.
fn runs_the_same(survey: &Survey, key: &str, name: AutomationName, shown: &Shown) -> bool {
    let Some(repo) = survey.repos.iter().find(|repo| repo.key == key) else {
        return false;
    };
    survey
        .lists
        .iter()
        .filter(|list| list.project == repo.project)
        .any(|list| {
            list.automations.iter().any(|other| {
                other.name == name && runs(other.state) && list.shown_of(&other.action) == *shown
            })
        })
}

/// Which repositories a choice moves and where each runs now.
pub(crate) struct Moving<'a> {
    /// Whether the choice moves the repository with this key.
    pub(crate) includes: &'a dyn Fn(&str) -> bool,
    /// The Environment that runs it now.
    pub(crate) selected: &'a dyn Fn(&str) -> Option<EnvironmentId>,
}

/// The dialog's plan for running the automations of the repositories `moving`
/// includes on `target`. Ticked at first: what runs at the target, and what
/// runs and shows the same on the Machine that runs the repository now, or on
/// any reachable member while none does. A changed one is never ticked.
///
/// # Arguments
///
/// * `target` - The Machine being chosen.
/// * `others` - The reachable Environments besides it.
/// * `moving` - What the choice moves.
///
/// # Returns
///
/// The offers by repository, what the target lacks and whether a Machine that
/// runs one now was missing.
pub(crate) fn plan(target: &Survey, others: &[Survey], moving: &Moving<'_>) -> Plan {
    let mut offers: Vec<Offer> = target
        .lists
        .iter()
        .filter(|list| !list.automations.is_empty())
        .filter_map(|list| {
            let repo = target
                .repos
                .iter()
                .find(|repo| repo.project == list.project && (moving.includes)(&repo.key))?;
            let selected = (moving.selected)(&repo.key);
            let reference: Vec<&Survey> = others
                .iter()
                .filter(|survey| selected.is_none_or(|env| env == survey.env))
                .collect();
            let automations = list
                .automations
                .iter()
                .map(|view| {
                    let on = runs(view.state);
                    let shown = list.shown_of(&view.action);
                    let elsewhere = reference
                        .iter()
                        .any(|survey| runs_the_same(survey, &repo.key, view.name, &shown));
                    Offered {
                        on,
                        ticked: !view.state.changed() && (on || elsewhere),
                        shown,
                        view: view.clone(),
                    }
                })
                .collect();
            let picks_up = list.automations.iter().any(|view| view.pickup.is_some());
            let links = list.links.iter().filter(|_| picks_up);
            Some(Offer {
                links: links.cloned().collect(),
                repository: list.repository.clone().filter(|_| picks_up),
                project: list.project,
                label: repo.label.clone(),
                automations,
            })
        })
        .collect();
    offers.sort_by(|a, b| a.label.cmp(&b.label));
    let mut missing: Vec<String> = others
        .iter()
        .flat_map(|survey| {
            survey
                .lists
                .iter()
                .filter(|list| !list.automations.is_empty())
                .filter_map(|list| {
                    survey
                        .repos
                        .iter()
                        .find(|repo| repo.project == list.project)
                })
        })
        .filter(|repo| {
            (moving.includes)(&repo.key) && !target.repos.iter().any(|have| have.key == repo.key)
        })
        .map(|repo| repo.label.clone())
        .collect();
    missing.sort();
    missing.dedup();
    let unread = target
        .repos
        .iter()
        .chain(others.iter().flat_map(|survey| &survey.repos))
        .filter(|repo| (moving.includes)(&repo.key))
        .filter_map(|repo| (moving.selected)(&repo.key))
        .any(|env| env != target.env && !others.iter().any(|survey| survey.env == env));
    Plan {
        offers,
        missing,
        unread,
    }
}

impl Plan {
    /// This plan with `project`'s `name` ticked as `ticked` says.
    #[must_use]
    pub(crate) fn ticked(&self, project: ProjectId, name: AutomationName, ticked: bool) -> Self {
        let mut next = self.clone();
        next.offers
            .iter_mut()
            .filter(|offer| offer.project == project)
            .flat_map(|offer| &mut offer.automations)
            .filter(|offered| offered.view.name == name)
            .for_each(|offered| offered.ticked = ticked);
        next
    }

    /// This plan, read again, with the boxes of `was`: an automation of a
    /// repository keeps its tick while it shows what was shown before, and
    /// is unticked once it isn't. One `was` didn't offer keeps the plan's own.
    #[must_use]
    pub(crate) fn carrying(&self, was: &Self) -> Self {
        let mut next = self.clone();
        for offer in &mut next.offers {
            let before = was
                .offers
                .iter()
                .filter(|before| before.project == offer.project);
            let before: Vec<&Offered> = before.flat_map(|before| &before.automations).collect();
            for offered in &mut offer.automations {
                if let Some(old) = before.iter().find(|old| old.view.name == offered.view.name) {
                    offered.ticked = old.ticked && old.shown == offered.shown;
                }
            }
        }
        next
    }

    /// What confirming changes at the target: each ticked one that doesn't
    /// run, to turn on, then each unticked one that does, to turn off.
    pub(crate) fn changes(&self) -> Vec<(ProjectId, Offered)> {
        let mut changes: Vec<(ProjectId, Offered)> = self
            .offers
            .iter()
            .flat_map(|offer| {
                offer
                    .automations
                    .iter()
                    .filter(|offered| offered.ticked != offered.on)
                    .map(|offered| (offer.project, offered.clone()))
            })
            .collect();
        changes.sort_by_key(|(_, offered)| !offered.ticked);
        changes
    }
}
