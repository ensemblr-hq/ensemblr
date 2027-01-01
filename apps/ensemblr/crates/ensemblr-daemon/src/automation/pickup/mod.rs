//! Issue pickup (ADR 0275): a run finds a Project's ready issues and starts an
//! AFK Session in a Workspace for each, while the Project has a free place, or
//! one for all of them when the block says `batch` (ADR 0281).
//!
//! - [`pass`]: one run.
//! - [`taken`]: which live Workspaces block an issue for one block, and whether
//!   another is done with one.
//! - [`archive`]: which Workspaces their block is done with, and their archive.
//! - [`report`]: what a run did, as the store keeps it, and what a stopped
//!   daemon's runs are settled as.
//! - [`hold`]: whether a pickup of this Environment still holds a ready issue.

mod archive;
mod hold;
mod pass;
pub(super) mod report;
mod taken;
pub(crate) mod takes;

use std::sync::Arc;

use ensemblr_core::automation::AutomationRef;
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope};
use ensemblr_core::automation::state::{Approval, Fingerprint};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{IssueSource, PickedLinks};
use ensemblr_core::review::merge::{LinkedIssue, linked_issue};
use ensemblr_core::settings::RepoSettings;
use ensemblr_core::setup::{Check, CheckProblem, CheckState};
use ensemblr_core::{AutomationName, Lifecycle, ProjectId, SessionId, Workspace, WorkspaceId};
use ensemblr_protocol::{
    AutomationRunView, PickupNotice, PickupReport, PickupStatus, SessionState, SourceProblem,
};

pub(super) use archive::{Guard, archive_unmarked};
pub(crate) use hold::{holds_an_issue, working};
pub(crate) use report::interrupted;
pub(super) use taken::{stopped_elsewhere, stopped_here};

use super::{limit, store};
use crate::control::ops::conversation::turn_open;
use crate::integrations::links::Links;
use crate::integrations::trackers::ready;
use crate::shared::Shared;
use crate::store::StoreError;

/// A pickup block as the gate verified it.
pub(super) struct Declared {
    /// The ready marker.
    pub(super) issues: String,
    /// What the Session is told.
    pub(super) prompt: String,
    /// The block's `max_active`.
    pub(super) max_active: PickupLimit,
    /// Whether one Session takes every free ready issue.
    pub(super) batch: bool,
    /// The approval the run started under.
    pub(super) approved: Approval,
    /// The fingerprint the run began with, its links' too.
    pub(super) fingerprint: Fingerprint,
    /// The Issue links in effect that fingerprint covers: the run's issues are
    /// looked for by these and no others.
    pub(super) links: Links,
    /// The whole settings file at the verified revision.
    pub(super) settings: Arc<RepoSettings>,
    /// The picks and accounts the run's reading rests on.
    pub(super) basis: takes::Basis,
}

/// Starts the pass of `run`, a run of `project` already recorded as running,
/// and keeps its task for the daemon's stop to end. With `check_only`, the pass
/// reads and reports but starts nothing.
pub(super) fn begin(
    shared: &Arc<Shared>,
    project: ProjectId,
    run: &AutomationRunView,
    declared: Declared,
    check_only: bool,
) {
    let pass = pass::Pass {
        project,
        automation: run.automation,
        run: run.id,
        declared,
        check_only,
        repository: None,
        sources: std::collections::BTreeSet::new(),
    };
    let shared_for_task = Arc::clone(shared);
    let task = tokio::spawn(async move { pass::run(&shared_for_task, pass).await });
    shared.automations.track(task);
}

/// A root Session a pickup started, in a live Workspace.
struct PickedSession {
    /// The Session.
    session: SessionId,
    /// Its Workspace.
    workspace: WorkspaceId,
    /// The Project that owns its Workspace now, including after a Move.
    project: ProjectId,
    /// The automation run that started it.
    by: AutomationRef,
}

/// Every pickup Session of a live Workspace. It reads the Sessions' lineage,
/// since run records are pruned.
fn picked_sessions(shared: &Shared) -> Vec<PickedSession> {
    sessions_picked(shared, |lifecycle| lifecycle == Lifecycle::Live)
}

/// Every pickup Session of a Workspace whose lifecycle `keeps` takes.
fn sessions_picked(shared: &Shared, keeps: impl Fn(Lifecycle) -> bool) -> Vec<PickedSession> {
    shared
        .state
        .records()
        .workspaces
        .values()
        .filter(|entry| keeps(entry.workspace.lifecycle))
        .flat_map(|entry| {
            let workspace = entry.workspace.id;
            let project = entry.workspace.project;
            entry
                .workspace
                .sessions
                .iter()
                .filter_map(move |(session, record)| {
                    let by = record.lineage.automation.filter(|by| by.pickup)?;
                    Some(PickedSession {
                        session: *session,
                        workspace,
                        project,
                        by,
                    })
                })
        })
        .collect()
}

/// The issues `workspace` was made for: the one its source names, or those of
/// its batch.
fn issues_of(workspace: &Workspace) -> Vec<LinkedIssue> {
    let own = linked_issue(&workspace.source).into_iter();
    own.chain(workspace.issues.iter().cloned()).collect()
}

/// Whether `session` is at work: starting, running, waiting for the user, or
/// waiting for its usage limit to reset, after which it continues by itself.
/// The turn is asked about last: the switch goes only once the turn that
/// continues is open.
fn at_work(shared: &Shared, session: SessionId) -> bool {
    shared.live.hub.session(session).is_some_and(|feed| {
        let summary = feed.summary();
        summary.state.in_turn()
            || summary.state == SessionState::AwaitingPlanReview
            || summary.continue_at.is_some()
            || turn_open(shared, session)
    })
}

/// The pickup Sessions at work in `project`'s current Workspaces, including moved ones.
pub(crate) fn active(shared: &Shared, project: ProjectId) -> Vec<SessionId> {
    picked_sessions(shared)
        .into_iter()
        .filter(|picked| picked.project == project && at_work(shared, picked.session))
        .map(|picked| picked.session)
        .collect()
}

/// How the pickup `action` declares for `project` stands now, without asking
/// any tracker; `None` for a command.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project.
/// * `automation` - the automation.
/// * `action` - what the automation does.
/// * `picked` - the Issue links picked in the app.
/// * `latest` - its latest run's report.
pub(super) fn status(
    shared: &Shared,
    project: ProjectId,
    automation: AutomationName,
    action: &Action,
    picked: &[PickedLinks],
    latest: Option<&PickupReport>,
) -> Option<PickupStatus> {
    let Action::Pickup { max_active, .. } = action else {
        return None;
    };
    let cached = shared.automations.cached(shared, project);
    let settings = cached.settings.unwrap_or_default();
    let limit = limit_in_force(shared, *max_active).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read this Environment's pickup limit");
        *max_active
    });
    let sign_in = sign_in_notice(shared, project);
    let links = Links::over(picked, &settings, &cached.unread_links);
    let mut notices = ready::unasked(shared, &links);
    let earlier = latest.into_iter().flat_map(|report| &report.notices);
    notices.extend(
        earlier
            .filter(|notice| match notice {
                PickupNotice::NoScope { .. }
                | PickupNotice::NotConnected { .. }
                | PickupNotice::LinksUnreadable { .. }
                | PickupNotice::RepositoryChanged { .. } => false,
                PickupNotice::Unread { tracker, .. } => !matches!(
                    &sign_in,
                    Some(PickupNotice::Unread { tracker: current, .. }) if current == tracker
                ),
                PickupNotice::ForgeUnknown
                | PickupNotice::Ambiguous { .. }
                | PickupNotice::UnknownLink { .. }
                | PickupNotice::UnknownMarker { .. }
                | PickupNotice::Truncated { .. } => true,
            })
            .cloned(),
    );
    notices.extend(sign_in);
    let moved = store::moved_notice(&shared.state.store(), project, automation)
        .inspect_err(|error| tracing::warn!(%project, %error, "couldn't read the repository"));
    notices.extend(moved.ok().flatten());
    Some(PickupStatus {
        scope: PickupScope::of(&settings),
        limit,
        notices,
    })
}

/// The limit on a Project's active pickups here: this Environment's, else the
/// block's `max_active`.
///
/// # Errors
///
/// A [`StoreError`] when it can't be told whether this Environment has one.
fn limit_in_force(shared: &Shared, max_active: PickupLimit) -> Result<PickupLimit, StoreError> {
    limit::limit(&shared.state.store()).map(|own| own.unwrap_or(max_active))
}

/// The notice for a `gh` or `glab` that `project`'s forge needs and the
/// daemon's Setup checks already found missing or signed out.
fn sign_in_notice(shared: &Shared, project: ProjectId) -> Option<PickupNotice> {
    let repo = crate::forge::resolve(shared, project)?;
    let (report, _) = crate::setup::snapshot(shared);
    let tracker = match repo.forge {
        Forge::Github => IssueSource::Github,
        Forge::Gitlab => IssueSource::Gitlab,
    };
    let problem = missing_sign_in(repo.forge, &repo.host, &report.checks)?;
    Some(PickupNotice::Unread { tracker, problem })
}

/// What `checks` say is wrong with the program `forge` on `host` is read
/// through.
fn missing_sign_in(forge: Forge, host: &str, checks: &[Check]) -> Option<SourceProblem> {
    checks.iter().find_map(|check| {
        let CheckState::Failed(problem) = &check.state else {
            return None;
        };
        match (forge, problem) {
            (Forge::Github, CheckProblem::GhMissing) => Some(SourceProblem::GhMissing),
            (Forge::Github, CheckProblem::GhSignedOut) => Some(SourceProblem::GhNotAuthenticated),
            (Forge::Gitlab, CheckProblem::GlabMissing) => Some(SourceProblem::GlabMissing),
            (Forge::Gitlab, CheckProblem::GlabSignedOut { hosts })
                if hosts.is_empty() || hosts.iter().any(|missing| missing == host) =>
            {
                Some(SourceProblem::GlabNotAuthenticated {
                    host: host.to_owned(),
                })
            }
            _ => None,
        }
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{CheckId, Role};

    use super::*;

    /// A failed check of `id` for `problem`.
    fn failed(id: CheckId, problem: CheckProblem) -> Check {
        Check {
            id,
            state: CheckState::Failed(problem),
            role: Role::Needed,
            relevant: true,
            fixes: Vec::new(),
            facts: Vec::new(),
            checked_at_ms: None,
        }
    }

    #[test]
    fn only_the_forge_of_the_project_and_its_host_earn_a_sign_in_notice() {
        let checks = [
            failed(CheckId::GhSignedIn, CheckProblem::GhSignedOut),
            failed(
                CheckId::GlabSignedIn,
                CheckProblem::GlabSignedOut {
                    hosts: vec!["gitlab.example.com".to_owned()],
                },
            ),
        ];
        assert_eq!(
            missing_sign_in(Forge::Github, "github.com", &checks),
            Some(SourceProblem::GhNotAuthenticated)
        );
        assert_eq!(missing_sign_in(Forge::Gitlab, "gitlab.com", &checks), None);
        assert_eq!(
            missing_sign_in(Forge::Gitlab, "gitlab.example.com", &checks),
            Some(SourceProblem::GlabNotAuthenticated {
                host: "gitlab.example.com".to_owned()
            })
        );
    }
}
