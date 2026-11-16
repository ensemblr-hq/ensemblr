//! Linear's view, account and failure words.

use ensemblr_client::integrations::{
    AccountFailure, IntegrationsFailure, IntegrationsNotice, LinearProblem,
};

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::LinearClientIdMissing => "This build has no Linear app configured.".to_owned(),
        F::LinearNotConnected => "Connect Linear to see its issues.".to_owned(),
        F::LinearReconnectRequired { .. } => "Sign in to this Linear account again.".to_owned(),
        F::LinearAmbiguousAccount { .. } => {
            "More than one organization has that issue. Choose an organization.".to_owned()
        }
        F::LinearNotFound { issue } => format!("Linear has no issue {issue}."),
        F::LinearRateLimited { .. } => "Linear is limiting requests. Try again shortly.".to_owned(),
        F::LinearPermissionDenied => "Linear did not allow that change.".to_owned(),
        F::LinearUnreachable => "Linear could not be reached.".to_owned(),
        F::LinearSignInTimedOut => "Linear sign-in timed out.".to_owned(),
        F::LinearSignInDenied => "Linear sign-in was denied.".to_owned(),
        F::LinearSignInCanceled => "Linear sign-in was canceled.".to_owned(),
        F::LinearSignInPortsBusy => "No local callback port is free for Linear sign-in.".to_owned(),
        F::LinearAssetHostRefused => {
            "That image did not come from Linear's upload host.".to_owned()
        }
        _ => failure.to_string(),
    }
}

/// Why an organization's issues didn't load, as the clause after its
/// name.
const fn why(problem: LinearProblem) -> &'static str {
    match problem {
        LinearProblem::ReconnectRequired => "sign in again in Settings",
        LinearProblem::RateLimited { .. } => "Linear is limiting requests",
        LinearProblem::PermissionDenied => "Linear refused access",
        LinearProblem::Unreachable => "Linear couldn't be reached",
    }
}

/// The strip over the list when some organizations' issues didn't load:
/// what failed, for whom and why, and that the list is the last one read.
pub(crate) fn narrowed(failures: &[AccountFailure]) -> String {
    let who = failures
        .iter()
        .map(|failure| format!("{} ({})", failure.organization_name, why(failure.problem)))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Couldn't load new issues from {who}. Showing the issues loaded before.")
}

/// Loads the list again after some organizations failed.
pub(crate) const RETRY: &str = "Retry";

/// What `notice` says.
pub(crate) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::LinearNarrowed { .. } => {
            "Couldn't load new issues from every organization. Showing the issues loaded before."
                .to_owned()
        }
        N::LinearRevokeFailed => {
            "The account was removed here, but Linear did not confirm revocation.".to_owned()
        }
        N::LinearCloseOutSkipped { .. } => {
            "The linked issue was not moved because its organization is not connected here."
                .to_owned()
        }
        _ => notice.to_string(),
    }
}

pub(crate) const ISSUES: &str = "Issues";
pub(crate) const RESET_FILTERS: &str = "Reset filters";
/// Refresh's tooltip: what it reloads.
pub(crate) const REFRESH: &str = "Reload issues from Linear";
/// The search box's placeholder: what it searches.
pub(crate) const SEARCH: &str = "Search title or number";
/// While Linear's search answers and the loaded issues hold no match.
pub(crate) const SEARCHING: &str = "Searching Linear…";
/// The empty search's way out.
pub(crate) const CLEAR_SEARCH: &str = "Clear search";

/// The list's words when `query` matches no issue.
pub(crate) fn no_match(query: &str) -> String {
    format!("No issues match “{query}”.")
}
pub(crate) const CONNECT: &str = "Connect Linear";
pub(crate) const DISCONNECT: &str = "Disconnect";
/// The question before a Linear organization is disconnected.
pub(crate) const DISCONNECT_TITLE: &str = "Disconnect this Linear organization?";
/// What disconnecting removes.
pub(crate) const DISCONNECT_BODY: &str =
    "Its token and cached issues are removed from this machine.";
pub(crate) const CONFIRM_DISCONNECT: &str = "Confirm disconnect";
pub(crate) const RECONNECT: &str = "Reconnect";
/// The open issue's Edit, beside its title.
pub(crate) const EDIT_ISSUE: &str = "Edit issue";
/// The open issue's way to its page on Linear, beside Edit.
pub(crate) const OPEN_IN_LINEAR: &str = "Open in Linear";
pub(crate) const LOADING: &str = "Loading Linear issues…";
pub(crate) const EMPTY: &str = "No Linear issues match these filters.";
/// Above the open issue when it replaces the list in a narrow window.
pub(crate) const BACK: &str = "Back to issues";
pub(crate) const PICK: &str = "Choose an issue to read its details.";
pub(crate) const COMMENTS: &str = "Comments";
pub(crate) const DESCRIPTION: &str = "Description";
pub(crate) const PRIORITY: &str = "Priority";
pub(crate) const ACCOUNTS: &str = "Linear";
pub(crate) const ACCOUNTS_LINE: &str = "Organizations connected on this machine.";
pub(crate) const NOT_CONNECTED: &str = "No Linear account is connected.";

pub(crate) const ALL_ORGANIZATIONS: &str = "All organizations";
pub(crate) const ORGANIZATION: &str = "Organization";
pub(crate) const ALL_TEAMS: &str = "All teams";
pub(crate) const TEAM: &str = "Team";
pub(crate) const ANY_ASSIGNEE: &str = "Any assignee";
pub(crate) const ASSIGNED_TO_ME: &str = "Assigned to me";
pub(crate) const UNASSIGNED: &str = "Unassigned";
pub(crate) const STATE: &str = "State";
/// The state filter with none chosen.
pub(crate) const ALL_STATES: &str = "All states";

/// A workflow type's name, where Linear's own state name isn't known.
pub(crate) const fn state(state: ensemblr_core::integrations::IssueState) -> &'static str {
    use ensemblr_core::integrations::IssueState as S;
    match state {
        S::Triage => "Triage",
        S::Backlog => "Backlog",
        S::Unstarted => "Unstarted",
        S::Started => "Started",
        S::Completed => "Completed",
        S::Canceled => "Canceled",
        S::Open => "Open",
    }
}
pub(crate) const ASSIGNEE: &str = "Assignee";
pub(crate) const NO_STATES: &str = "No states known";
pub(crate) const TITLE: &str = "Title";
/// Writes the title and the description, then leaves editing.
pub(crate) const SAVE: &str = "Save";
/// Leaves editing, dropping what wasn't saved.
pub(crate) const CANCEL: &str = "Cancel";

/// The issue window's label.
pub(crate) const fn scope(scope: ensemblr_client::integrations::LinearScope) -> &'static str {
    use ensemblr_client::integrations::LinearScope as S;
    match scope {
        S::Window => "Recent",
        S::Started => "Started",
        S::Unstarted => "Unstarted",
    }
}

/// Linear's name for priority `level`, 0 to 4.
pub(crate) const fn priority(level: u8) -> &'static str {
    match level {
        1 => "Urgent",
        2 => "High",
        3 => "Medium",
        4 => "Low",
        _ => "No priority",
    }
}

/// An issue with no description.
pub(crate) const NO_DESCRIPTION: &str = "No description.";
pub(crate) const NO_COMMENTS: &str = "No comments yet.";

/// An issue in no Linear project.
pub(crate) const NO_PROJECT: &str = "No Linear project";

/// Why Connect Linear is off with no OAuth app.
pub(crate) const NO_CLIENT_ID: &str = "This build has no Linear app to sign in with. Add your Linear OAuth app's client ID as app.linear.clientId in config.json.";

/// The Connect button while the sign-in starts.
pub(crate) const STARTING: &str = "Starting…";

/// Why Connect Linear is off with no secret store.
pub(crate) const STORE_FIRST: &str = "Choose a secret store above first.";

/// An organization whose token lapsed.
pub(crate) const RECONNECT_REQUIRED: &str = "Reconnect required";
/// An account that signs in fine.
pub(crate) const CONNECTED: &str = "Connected";

/// The sign-in row's name.
pub(crate) const SIGN_IN: &str = "Linear sign-in";

/// Stops a sign-in under way.
pub(crate) const CANCEL_SIGN_IN: &str = "Cancel sign-in";

/// An organization's line: who is signed in, and its state.
pub(crate) fn signed_in_as(viewer: &str, state: &str) -> String {
    format!("Signed in as {viewer} · {state}")
}

/// An account row's line: who signed in, its state, and why Reconnect is
/// off when it is.
pub(crate) fn account_line(viewer: &str, state: &str, blocked: Option<&str>) -> String {
    match blocked {
        Some(why) => format!("{}. {why}", signed_in_as(viewer, state)),
        None => signed_in_as(viewer, state),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{AccountFailure, LinearProblem};

    use super::{RECONNECT_REQUIRED, STORE_FIRST, account_line, narrowed};

    #[test]
    fn a_reconnect_that_cant_run_says_why_on_its_row() {
        assert_eq!(
            account_line("Alex Chen", RECONNECT_REQUIRED, Some(STORE_FIRST)),
            "Signed in as Alex Chen · Reconnect required. Choose a secret store above first."
        );
        assert_eq!(
            account_line("Alex Chen", RECONNECT_REQUIRED, None),
            "Signed in as Alex Chen · Reconnect required"
        );
    }

    #[test]
    fn an_organization_that_didnt_load_is_named_with_why() {
        let failure = AccountFailure {
            account: "00000000-0000-0000-0000-000000000001".parse().unwrap(),
            organization_name: "Northstar".to_owned(),
            problem: LinearProblem::Unreachable,
        };
        assert_eq!(
            narrowed(&[failure]),
            "Couldn't load new issues from Northstar (Linear couldn't be reached). \
             Showing the issues loaded before."
        );
    }
}
