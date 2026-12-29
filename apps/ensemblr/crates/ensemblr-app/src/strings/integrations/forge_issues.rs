//! The Issues view's words for GitHub and GitLab issues (ADR 0314).

use ensemblr_client::integrations::{
    ForgeIssueField, ForgeIssueRefusal, IntegrationsFailure, SourceProblem,
};
use ensemblr_core::forge::Forge;
use ensemblr_lang::Msg;

use crate::strings::forge::forge_arg;
use crate::strings::{msg, tr, tr_with};

/// GitHub's name, for its mark's tooltip.
pub(crate) const GITHUB: Msg = msg("integrations-trackers-source-github");
/// GitLab's name, for its mark's tooltip.
pub(crate) const GITLAB: Msg = msg("integrations-trackers-source-gitlab");
/// A closed GitHub or GitLab issue's state.
pub(crate) const CLOSED: Msg = msg("integrations-linear-state-closed");
/// The second filter with no repository picked.
pub(crate) const ALL_REPOSITORIES: Msg = msg("integrations-issues-all-repositories");
/// The second filter with neither a team nor a repository picked.
pub(crate) const ALL_CONTAINERS: Msg = msg("integrations-issues-all-containers");
/// Under an issue the signed-in user may not change.
pub(crate) const READ_ONLY: Msg = msg("integrations-issues-read-only");
/// While an edit is on its way.
pub(crate) const SAVING: Msg = msg("integrations-issues-saving");
/// Over an issue that can't be written until it is read again.
pub(crate) const STALE: Msg = msg("integrations-issues-stale");
/// Over an issue whose address another one answers at, and in place of one
/// that could not be opened for that.
pub(crate) const REPLACED: Msg = msg("integrations-issues-replaced");
/// Over an issue after a switch of sign-in.
pub(crate) const SWITCHED: Msg = msg("integrations-issues-switched");
/// [`SWITCHED`] while the issue is edited.
pub(crate) const SWITCHED_EDITING: Msg = msg("integrations-issues-switched-editing");
/// The card of a picture that can't be fetched and has no name.
pub(crate) const PICTURE: Msg = msg("integrations-issues-picture");

/// Returns "2 repositories" for `count` of them.
pub(crate) fn repositories(count: usize) -> String {
    tr_with(
        "integrations-issues-repositories",
        &[("count", count.into())],
    )
}

/// Returns the line under the list when the repositories named `capped` have
/// more open issues than are listed, `None` when none has.
pub(crate) fn capped(capped: &[String]) -> Option<String> {
    match capped {
        [] => None,
        [one] => Some(tr_with(
            "integrations-issues-capped-one",
            &[("repository", one.as_str().into())],
        )),
        many => Some(tr_with(
            "integrations-issues-capped-many",
            &[("count", many.len().into())],
        )),
    }
}

/// Returns what says that the search found more in the repositories `capped`
/// than the list shows, or `None` when it did not.
pub(crate) fn search_capped(capped: &[String]) -> Option<String> {
    match capped {
        [] => None,
        [one] => Some(tr_with(
            "integrations-issues-search-capped-one",
            &[("repository", one.as_str().into())],
        )),
        many => Some(tr_with(
            "integrations-issues-search-capped-many",
            &[("count", many.len().into())],
        )),
    }
}

/// Returns what says that somebody else changed `changed` since the edit
/// began, and that saving again replaces it.
pub(crate) fn conflict(changed: &[ForgeIssueField]) -> &'static str {
    let title = changed.contains(&ForgeIssueField::Title);
    let description = changed.contains(&ForgeIssueField::Description);
    match (title, description) {
        (true, false) => tr("integrations-issues-conflict-title"),
        (false, true) => tr("integrations-issues-conflict-description"),
        _ => tr("integrations-issues-conflict-both"),
    }
}

/// Returns the heading over the title `forge` holds now.
pub(crate) fn current_title(forge: Forge) -> String {
    tr_with(
        "integrations-issues-current-title",
        &[forge_arg(Some(forge))],
    )
}

/// Returns the heading over the description `forge` holds now.
pub(crate) fn current_description(forge: Forge) -> String {
    tr_with(
        "integrations-issues-current-description",
        &[forge_arg(Some(forge))],
    )
}

/// Returns the line saying the forge left the change of `field` out.
pub(crate) fn dropped(field: ForgeIssueField) -> String {
    let field = match field {
        ForgeIssueField::Title => "title",
        ForgeIssueField::Description => "description",
        ForgeIssueField::State => "state",
        ForgeIssueField::Assignee => "assignee",
    };
    tr_with("integrations-issues-dropped", &[("field", field.into())])
}

/// Returns what stopped `gh` or `glab` from asking.
fn unread(problem: &SourceProblem) -> String {
    use SourceProblem as P;
    let github = [forge_arg(Some(Forge::Github))];
    let gitlab = [forge_arg(Some(Forge::Gitlab))];
    match problem {
        P::GhMissing => tr_with("integrations-issues-failure-unread-missing", &github),
        P::GlabMissing => tr_with("integrations-issues-failure-unread-missing", &gitlab),
        P::GhNotAuthenticated => tr_with("integrations-issues-failure-unread-signed-out", &github),
        P::GlabNotAuthenticated { .. } => {
            tr_with("integrations-issues-failure-unread-signed-out", &gitlab)
        }
        P::GhRateLimited => tr_with("integrations-issues-failure-unread-limited", &github),
        P::GlabRateLimited => tr_with("integrations-issues-failure-unread-limited", &gitlab),
        P::GhFailed => tr_with("integrations-issues-failure-unread-failed", &github),
        P::GlabFailed => tr_with("integrations-issues-failure-unread-failed", &gitlab),
        P::Kaneo { kaneo } => super::kaneo::problem(*kaneo).to_owned(),
        P::Linear { linear } => super::kaneo::problem(*linear).to_owned(),
    }
}

/// Returns what `failure` says when a GitHub or GitLab issue request was
/// refused, `None` for another failure.
pub(crate) fn failure(failure: &IntegrationsFailure) -> Option<String> {
    use ForgeIssueRefusal as R;

    let IntegrationsFailure::ForgeIssue { refusal } = failure else {
        return None;
    };
    Some(match refusal {
        R::UnknownRepository => tr("integrations-issues-failure-unknown-repository").to_owned(),
        R::NotFound => tr("integrations-issues-failure-not-found").to_owned(),
        R::NotAnIssue => tr("integrations-issues-failure-not-an-issue").to_owned(),
        R::Denied => tr("integrations-issues-failure-denied").to_owned(),
        R::SignInChanged => tr("integrations-issues-failure-sign-in-changed").to_owned(),
        R::Unread { problem } => unread(problem),
    })
}

/// The name `forge` signs a comment with no author as.
pub(crate) fn source_name(forge: Forge) -> &'static str {
    match forge {
        Forge::Github => GITHUB.get(),
        Forge::Gitlab => GITLAB.get(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::integrations::{ForgeIssueRefusal, IntegrationsFailure, SourceProblem};

    use super::{capped, failure};

    #[test]
    fn a_refusal_says_why_in_words_of_its_forge() {
        let refused = |refusal| failure(&IntegrationsFailure::ForgeIssue { refusal });
        assert_eq!(
            refused(ForgeIssueRefusal::Unread {
                problem: SourceProblem::GlabMissing
            })
            .as_deref(),
            Some("glab isn’t installed.")
        );
        assert_eq!(
            refused(ForgeIssueRefusal::Denied).as_deref(),
            Some("You aren’t allowed to change that issue.")
        );
        assert_eq!(failure(&IntegrationsFailure::NoLinkedIssue), None);
    }

    #[test]
    fn only_a_capped_repository_says_so_and_one_is_named() {
        assert_eq!(capped(&[]), None);
        assert!(capped(&["acme/api".to_owned()]).is_some_and(|line| line.contains("acme/api")));
        assert!(
            capped(&["a/b".to_owned(), "c/d".to_owned()]).is_some_and(|line| line.contains('2'))
        );
    }
}
