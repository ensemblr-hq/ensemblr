//! Linear's view, account and failure words.

use crate::strings::{msg, tr, tr_with};
use ensemblr_client::integrations::{
    AccountFailure, IntegrationsFailure, IntegrationsNotice, TrackerProblem,
};
use ensemblr_core::integrations::TrackerAccountRef;
use ensemblr_lang::Msg;

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::LinearClientIdMissing => {
            tr("integrations-linear-failure-linear-client-id-missing").to_owned()
        }
        F::LinearNotConnected => tr("integrations-linear-failure-linear-not-connected").to_owned(),
        F::LinearReconnectRequired { .. } => {
            tr("integrations-linear-failure-linear-reconnect-required").to_owned()
        }
        F::LinearAmbiguousAccount { .. } => {
            tr("integrations-linear-failure-linear-ambiguous-account").to_owned()
        }
        F::LinearNotFound { issue } => tr_with(
            "integrations-linear-failure-linear-not-found",
            &[("issue", issue.into())],
        ),
        F::LinearRateLimited { .. } => {
            tr("integrations-linear-failure-linear-rate-limited").to_owned()
        }
        F::LinearPermissionDenied => {
            tr("integrations-linear-failure-linear-permission-denied").to_owned()
        }
        F::LinearUnreachable => tr("integrations-linear-failure-linear-unreachable").to_owned(),
        F::LinearSignInTimedOut => {
            tr("integrations-linear-failure-linear-sign-in-timed-out").to_owned()
        }
        F::LinearSignInDenied => tr("integrations-linear-failure-linear-sign-in-denied").to_owned(),
        F::LinearSignInCanceled => {
            tr("integrations-linear-failure-linear-sign-in-canceled").to_owned()
        }
        F::LinearSignInPortsBusy => {
            tr("integrations-linear-failure-linear-sign-in-ports-busy").to_owned()
        }
        F::LinearAssetHostRefused => {
            tr("integrations-linear-failure-linear-asset-host-refused").to_owned()
        }
        _ => failure.to_string(),
    }
}

/// Why an organization's issues didn't load, as the clause after its
/// name. `failure` names the account and what went wrong; a Kaneo account is
/// worded by Kaneo's strings, which don't name Linear. Returns the clause.
fn why(failure: &AccountFailure) -> &'static str {
    let problem = failure.problem;
    if matches!(failure.account, TrackerAccountRef::Kaneo(_)) {
        return crate::strings::integrations::kaneo::problem(problem);
    }
    match problem {
        TrackerProblem::SpecRefused
        | TrackerProblem::AddressInvalid
        | TrackerProblem::AssetHostRefused
        | TrackerProblem::SyncPaused
        | TrackerProblem::NotFound
        | TrackerProblem::InvalidRequest => crate::strings::integrations::kaneo::problem(problem),
        TrackerProblem::ReconnectRequired => tr("integrations-linear-why-reconnect-required"),
        TrackerProblem::RateLimited { .. } => tr("integrations-linear-why-rate-limited"),
        TrackerProblem::PermissionDenied => tr("integrations-linear-why-permission-denied"),
        TrackerProblem::WaitingForFleet => tr("integrations-linear-why-waiting"),
        TrackerProblem::Unreachable => tr("integrations-linear-why-unreachable"),
    }
}

/// The strip over the list when some organizations' issues didn't load:
/// what failed, for whom and why, and that the list is the last one read.
pub(crate) fn narrowed(failures: &[AccountFailure]) -> String {
    let who = failures
        .iter()
        .map(|failure| {
            tr_with(
                "integrations-linear-narrowed-account",
                &[
                    ("organization", failure.organization_name.as_str().into()),
                    ("why", why(failure).into()),
                ],
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    tr_with("integrations-linear-narrowed", &[("who", who.into())])
}

/// Loads the list again after some organizations failed.
pub(crate) const RETRY: Msg = msg("integrations-linear-retry");

/// Opens Settings at Integrations so the user can reconnect a Linear account.
pub(crate) const OPEN_INTEGRATIONS: Msg = msg("integrations-linear-open-integrations");
/// Opens a Workspace for the issue in the Issues view.
pub(crate) const NEW_WORKSPACE: Msg = msg("integrations-linear-new-workspace");

/// The Issues view's button when a live Workspace already holds the issue.
pub(crate) const OPEN_WORKSPACE: Msg = msg("integrations-linear-open-workspace");
/// Explains when the editor writes changes to issue properties.
pub(crate) const APPLY_IMMEDIATELY: Msg = msg("integrations-linear-apply-immediately");
/// Tooltip action for a linked issue that opens inside Ensemblr.
pub(crate) const OPEN_IN_ISSUES_VIEW: Msg = msg("integrations-linear-open-in-view");
/// Tooltip action for a linked issue that opens a website.
pub(crate) const OPEN_IN_BROWSER: Msg = msg("integrations-linear-open-in-browser");
/// The connect row's name, Linear's and Kaneo's alike, when an account is
/// already connected.
pub(crate) const ANOTHER_ORGANIZATION: Msg = msg("integrations-linear-another-organization");

/// Returns instructions for the browser sign-in targeting `organization`.
pub(crate) fn waiting_for_organization(organization: &str) -> String {
    tr_with(
        "integrations-linear-waiting-for-organization",
        &[("organization", organization.into())],
    )
}

/// Returns the Issues view's routing instructions for `identifier`, naming
/// the candidate `projects` when the app knows them.
pub(crate) fn workspace_project_refusal(identifier: &str, projects: Option<&str>) -> String {
    match projects {
        Some(names) => tr_with(
            "integrations-issues-view-refused-several-projects",
            &[
                ("identifier", identifier.into()),
                ("projects", names.into()),
            ],
        ),
        None => tr_with(
            "integrations-issues-view-refused-project",
            &[("identifier", identifier.into())],
        ),
    }
}

/// What `notice` says.
pub(crate) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::LinearNarrowed { .. } => tr("integrations-linear-notice-linear-narrowed").to_owned(),
        N::LinearRevokeFailed => tr("integrations-linear-notice-linear-revoke-failed").to_owned(),
        N::LinearCloseOutSkipped { .. } => {
            tr("integrations-linear-notice-linear-close-out-skipped").to_owned()
        }
        _ => notice.to_string(),
    }
}

pub(crate) const ISSUES: Msg = msg("integrations-linear-issues");
pub(crate) const RESET_FILTERS: Msg = msg("integrations-linear-reset-filters");
/// Refresh's tooltip: what it reloads.
pub(crate) const REFRESH: Msg = msg("integrations-linear-refresh");
/// The search box's placeholder: what it searches.
pub(crate) const SEARCH: Msg = msg("integrations-linear-search");
/// While Linear's search answers and the loaded issues hold no match.
pub(crate) const SEARCHING: Msg = msg("integrations-linear-searching");
/// The empty search's way out.
pub(crate) const CLEAR_SEARCH: Msg = msg("integrations-linear-clear-search");

/// The list's words when `query` matches no issue.
pub(crate) fn no_match(query: &str) -> String {
    tr_with("integrations-linear-no-match", &[("query", query.into())])
}
pub(crate) const CONNECT: Msg = msg("integrations-linear-connect");
pub(crate) const DISCONNECT: Msg = msg("integrations-linear-disconnect");
/// The question before a Linear organization is disconnected.
pub(crate) const DISCONNECT_TITLE: Msg = msg("integrations-linear-disconnect-title");
/// What disconnecting removes.
pub(crate) const DISCONNECT_BODY: Msg = msg("integrations-linear-disconnect-body");

/// What disconnecting removes, inside a Fleet.
pub(crate) const DISCONNECT_BODY_FLEET: Msg = msg("integrations-linear-disconnect-body-fleet");

/// A waiting account's state.
pub(crate) const WAITING: Msg = msg("integrations-linear-waiting");

/// Why an account waits, under its row.
pub(crate) const WAITING_LINE: Msg = msg("integrations-linear-waiting-line");

/// A waiting account's button.
pub(crate) const CONNECT_AGAIN: Msg = msg("integrations-linear-connect-again");
pub(crate) const RECONNECT: Msg = msg("integrations-linear-reconnect");
/// The open issue's Edit, beside its title.
pub(crate) const EDIT_ISSUE: Msg = msg("integrations-linear-edit-issue");
/// The open issue's way to its page on Linear, beside Edit.
pub(crate) const OPEN_IN_LINEAR: Msg = msg("integrations-linear-open-in-linear");
pub(crate) const LOADING: Msg = msg("integrations-linear-loading");
pub(crate) const EMPTY: Msg = msg("integrations-linear-empty");
/// Above the open issue when it replaces the list in a narrow window.
pub(crate) const BACK: Msg = msg("integrations-linear-back");
pub(crate) const PICK: Msg = msg("integrations-linear-pick");
pub(crate) const COMMENTS: Msg = msg("integrations-linear-comments");
pub(crate) const DESCRIPTION: Msg = msg("integrations-linear-description");
pub(crate) const PRIORITY: Msg = msg("integrations-linear-priority");
pub(crate) const ACCOUNTS: Msg = msg("integrations-linear-accounts");
pub(crate) const ACCOUNTS_LINE: Msg = msg("integrations-linear-accounts-line");
pub(crate) const NOT_CONNECTED: Msg = msg("integrations-linear-not-connected");

pub(crate) const ALL_ORGANIZATIONS: Msg = msg("integrations-linear-all-organizations");
pub(crate) const ALL_TEAMS: Msg = msg("integrations-linear-all-teams");
pub(crate) const TEAM: Msg = msg("integrations-linear-team");
pub(crate) const ANY_ASSIGNEE: Msg = msg("integrations-linear-any-assignee");
pub(crate) const ASSIGNED_TO_ME: Msg = msg("integrations-linear-assigned-to-me");
pub(crate) const UNASSIGNED: Msg = msg("integrations-linear-unassigned");
pub(crate) const STATE: Msg = msg("integrations-linear-state");
/// The state filter with none chosen.
pub(crate) const ALL_STATES: Msg = msg("integrations-linear-all-states");

/// A workflow type's name, where Linear's own state name isn't known.
pub(crate) fn state(state: ensemblr_core::integrations::IssueState) -> &'static str {
    use ensemblr_core::integrations::IssueState as S;
    match state {
        S::Triage => tr("integrations-linear-state-triage"),
        S::Backlog => tr("integrations-linear-state-backlog"),
        S::Unstarted => tr("integrations-linear-state-unstarted"),
        S::Started => tr("integrations-linear-state-started"),
        S::Completed => tr("integrations-linear-state-completed"),
        S::Canceled => tr("integrations-linear-state-canceled"),
        S::Open => tr("integrations-linear-state-open"),
    }
}

/// A workflow type's name in English, which a layout file saved before the
/// language was a setting holds for a state Linear gave no name.
pub(crate) fn state_in_english(
    state: ensemblr_core::integrations::IssueState,
) -> Option<&'static str> {
    use ensemblr_core::integrations::IssueState as S;
    let id = match state {
        S::Triage => "integrations-linear-state-triage",
        S::Backlog => "integrations-linear-state-backlog",
        S::Unstarted => "integrations-linear-state-unstarted",
        S::Started => "integrations-linear-state-started",
        S::Completed => "integrations-linear-state-completed",
        S::Canceled => "integrations-linear-state-canceled",
        S::Open => "integrations-linear-state-open",
    };
    crate::strings::catalogue().text_in(ensemblr_lang::Language::English, id)
}
pub(crate) const ASSIGNEE: Msg = msg("integrations-linear-assignee");
pub(crate) const NO_STATES: Msg = msg("integrations-linear-no-states");
pub(crate) const TITLE: Msg = msg("integrations-linear-title");
/// Writes the title and the description, then leaves editing.
pub(crate) const SAVE: Msg = msg("integrations-linear-save");
/// Leaves editing, dropping what wasn't saved.
pub(crate) const CANCEL: Msg = msg("integrations-linear-cancel");

/// The issue window's label.
pub(crate) fn scope(scope: ensemblr_client::integrations::IssueScope) -> &'static str {
    use ensemblr_client::integrations::IssueScope as S;
    match scope {
        S::Window => tr("integrations-linear-scope-window"),
        S::Started => tr("integrations-linear-scope-started"),
        S::Unstarted => tr("integrations-linear-scope-unstarted"),
    }
}

/// Linear's name for priority `level`, 0 to 4.
pub(crate) fn priority(level: u8) -> &'static str {
    match level {
        1 => tr("integrations-linear-priority-urgent"),
        2 => tr("integrations-linear-priority-high"),
        3 => tr("integrations-linear-priority-medium"),
        4 => tr("integrations-linear-priority-low"),
        _ => tr("integrations-linear-priority-no-priority"),
    }
}

/// An issue with no description.
pub(crate) const NO_DESCRIPTION: Msg = msg("integrations-linear-no-description");
pub(crate) const NO_COMMENTS: Msg = msg("integrations-linear-no-comments");

/// An issue in no Linear project.
pub(crate) const NO_PROJECT: Msg = msg("integrations-linear-no-project");

/// Why Connect Linear is off with no OAuth app.
pub(crate) const NO_CLIENT_ID: Msg = msg("integrations-linear-no-client-id");

/// The Connect button while the sign-in starts.
pub(crate) const STARTING: Msg = msg("integrations-linear-starting");

/// Why Connect Linear is off with no secret store.
pub(crate) const STORE_FIRST: Msg = msg("integrations-linear-store-first");

/// An organization whose token lapsed.
pub(crate) const RECONNECT_REQUIRED: Msg = msg("integrations-linear-reconnect-required");
/// An account that signs in fine.
pub(crate) const CONNECTED: Msg = msg("integrations-linear-connected");

/// Stops a sign-in under way.
pub(crate) const CANCEL_SIGN_IN: Msg = msg("integrations-linear-cancel-sign-in");

/// An organization's line: who is signed in, and its state.
pub(crate) fn signed_in_as(viewer: &str, state: &str) -> String {
    tr_with(
        "integrations-linear-signed-in-as",
        &[("viewer", viewer.into()), ("state", state.into())],
    )
}

/// An account row's line: who signed in, its state, and why Reconnect is
/// off when it is.
pub(crate) fn account_line(viewer: &str, state: &str, blocked: Option<&str>) -> String {
    match blocked {
        Some(why) => tr_with(
            "integrations-linear-account-line-blocked",
            &[
                ("viewer", viewer.into()),
                ("state", state.into()),
                ("why", why.into()),
            ],
        ),
        None => signed_in_as(viewer, state),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{AccountFailure, TrackerProblem};

    use super::{RECONNECT_REQUIRED, STORE_FIRST, account_line, narrowed};

    #[test]
    fn a_reconnect_that_cant_run_says_why_on_its_row() {
        assert_eq!(
            account_line(
                "Alex Chen",
                RECONNECT_REQUIRED.get(),
                Some(STORE_FIRST.get())
            ),
            "Signed in as Alex Chen · Reconnect required. Choose a secret store above first."
        );
        assert_eq!(
            account_line("Alex Chen", RECONNECT_REQUIRED.get(), None),
            "Signed in as Alex Chen · Reconnect required"
        );
    }

    #[test]
    fn an_organization_that_didnt_load_is_named_with_why() {
        let failure = AccountFailure {
            account: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
            organization_name: "Northstar".to_owned(),
            problem: TrackerProblem::Unreachable,
        };
        assert_eq!(
            narrowed(&[failure]),
            "Couldn't load new issues from Northstar (Linear couldn't be reached). \
             Showing the issues loaded before."
        );
    }

    #[test]
    fn a_kaneo_account_that_didnt_load_is_not_blamed_on_linear() {
        let failure = AccountFailure {
            account: ensemblr_core::integrations::TrackerAccountRef::Kaneo(
                ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(1)),
            ),
            organization_name: "Board".to_owned(),
            problem: TrackerProblem::Unreachable,
        };
        assert!(!narrowed(&[failure]).contains("Linear"));
    }
}
