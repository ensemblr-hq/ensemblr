//! What the dialog that chooses a Machine offers to turn on there: every
//! automation the Machine can run, each ticked or not (ADR 0276).

use ensemblr_client::{AutomationList, AutomationView};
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

/// One automation the target can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offered {
    /// It, as the target declares it.
    pub(crate) view: AutomationView,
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

/// Whether an automation in `state` runs.
const fn runs(state: AutomationState) -> bool {
    matches!(state, AutomationState::On | AutomationState::Failing)
}

/// Whether `survey` runs `view`'s automation of the repository `key` with
/// the same text.
fn runs_the_same(survey: &Survey, key: &str, view: &AutomationView) -> bool {
    let Some(repo) = survey.repos.iter().find(|repo| repo.key == key) else {
        return false;
    };
    survey
        .lists
        .iter()
        .filter(|list| list.project == repo.project)
        .flat_map(|list| &list.automations)
        .any(|other| {
            other.name == view.name
                && runs(other.state)
                && other.action.shown() == view.action.shown()
        })
}

/// The dialog's plan for running automations on `target`. Ticked at first:
/// what runs at the target, and what runs with the same text on the Machine
/// selected now, or on any reachable member while none is. A changed one is
/// never ticked.
///
/// # Arguments
///
/// * `target` - The Machine being chosen.
/// * `others` - The reachable Environments besides it.
/// * `selected` - The Machine selected now.
///
/// # Returns
///
/// The offers by repository, what the target lacks and whether the selected
/// Machine was missing.
pub(crate) fn plan(target: &Survey, others: &[Survey], selected: Option<EnvironmentId>) -> Plan {
    let reference: Vec<&Survey> = others
        .iter()
        .filter(|survey| selected.is_none_or(|env| env == survey.env))
        .collect();
    let mut offers: Vec<Offer> = target
        .lists
        .iter()
        .filter(|list| !list.automations.is_empty())
        .filter_map(|list| {
            let repo = target
                .repos
                .iter()
                .find(|repo| repo.project == list.project)?;
            let automations = list
                .automations
                .iter()
                .map(|view| {
                    let on = runs(view.state);
                    let elsewhere = reference
                        .iter()
                        .any(|survey| runs_the_same(survey, &repo.key, view));
                    Offered {
                        on,
                        ticked: view.state != AutomationState::Changed && (on || elsewhere),
                        view: view.clone(),
                    }
                })
                .collect();
            Some(Offer {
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
        .filter(|repo| !target.repos.iter().any(|have| have.key == repo.key))
        .map(|repo| repo.label.clone())
        .collect();
    missing.sort();
    missing.dedup();
    let unread = selected
        .is_some_and(|env| env != target.env && !others.iter().any(|survey| survey.env == env));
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
    /// repository keeps its tick while its text is the one that was shown, and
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
                    offered.ticked =
                        old.ticked && old.view.action.shown() == offered.view.action.shown();
                }
            }
        }
        next
    }

    /// What confirming changes at the target: each ticked one that doesn't
    /// run, to turn on, then each unticked one that does, to turn off.
    pub(crate) fn changes(&self) -> Vec<(ProjectId, AutomationView, bool)> {
        let mut changes: Vec<(ProjectId, AutomationView, bool)> = self
            .offers
            .iter()
            .flat_map(|offer| {
                offer
                    .automations
                    .iter()
                    .filter(|offered| offered.ticked != offered.on)
                    .map(|offered| (offer.project, offered.view.clone(), offered.ticked))
            })
            .collect();
        changes.sort_by_key(|(_, _, on)| !on);
        changes
    }
}
