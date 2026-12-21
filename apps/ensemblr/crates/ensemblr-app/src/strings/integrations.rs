//! Phase 14's words (ADR 0115): the commands' labels and why one can't
//! run (the lead's), and each code's words, in the file of the part that
//! sends it: `secrets` (A), `linear` (B), `trackers` (C). Every code is
//! routed here once, so a new one has to be given an owner.

pub(crate) mod kaneo;
pub(crate) mod linear;
pub(crate) mod linear_script;
pub(crate) mod secrets;
pub(crate) mod trackers;

use ensemblr_client::integrations::{IntegrationsFailure, IntegrationsNotice};

use crate::command::integrations::{IntegrationsCommand, IntegrationsReason};
use crate::strings::{msg, tr};
use ensemblr_lang::Msg;

/// What a phase 14 command is called in every menu.
pub(crate) fn label(id: IntegrationsCommand) -> &'static str {
    match id {
        IntegrationsCommand::ShowLinear => tr("integrations-label-show-linear"),
        IntegrationsCommand::ShowRepoSecrets => tr("integrations-label-show-repo-secrets"),
        IntegrationsCommand::RefreshIssues => tr("integrations-label-refresh-issues"),
        IntegrationsCommand::OpenLinkedIssue => tr("integrations-label-open-linked-issue"),
        IntegrationsCommand::NewWorkspaceFromIssue => {
            tr("integrations-label-new-workspace-from-issue")
        }
        IntegrationsCommand::OpenIssue => tr("integrations-label-open-issue"),
        IntegrationsCommand::FindIssues => tr("integrations-label-find-issues"),
        IntegrationsCommand::CreateWorkspaceFromIssue => {
            tr("integrations-label-create-workspace-from-issue")
        }
        IntegrationsCommand::DismissIssue => tr("integrations-label-dismiss-issue"),
    }
}

/// Why a phase 14 command can't run, as a menu's tooltip says it.
pub(crate) fn reason(why: IntegrationsReason) -> &'static str {
    match why {
        IntegrationsReason::NoLinkedIssue => tr("integrations-reason-no-linked-issue"),
        IntegrationsReason::NoIssueSelected => tr("integrations-reason-no-issue-selected"),
    }
}

/// Returns the toast text for an Integrations request's `failure`.
pub(crate) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::Tracker { tracker } => kaneo::problem(*tracker).to_owned(),
        F::KeyringUnavailable { .. }
        | F::InfisicalInsecureUrl
        | F::InfisicalAuthFailed
        | F::InfisicalUnreachable
        | F::UnknownInfisicalAccount { .. }
        | F::InfisicalNoAccount
        | F::InfisicalAmbiguousAccount { .. }
        | F::InvalidEnvName { .. } => secrets::failure(failure),
        F::LinearClientIdMissing
        | F::LinearNotConnected
        | F::LinearWaitingForFleet { .. }
        | F::LinearReconnectRequired { .. }
        | F::UnknownLinearAccount { .. }
        | F::LinearAmbiguousAccount { .. }
        | F::LinearNotFound { .. }
        | F::LinearRateLimited { .. }
        | F::LinearPermissionDenied
        | F::LinearInvalid { .. }
        | F::LinearUnreachable
        | F::UnknownSignIn { .. }
        | F::LinearSignInTimedOut
        | F::LinearSignInDenied
        | F::LinearSignInCanceled
        | F::LinearSignInPortsBusy
        | F::LinearAssetHostRefused => linear::failure(failure),
        F::NoLinkedIssue | F::IssueNotTaken { .. } => trackers::failure(failure),
        F::LinearIssueNotFound { .. }
        | F::LinearIssueAmbiguous { .. }
        | F::NoProjectForIssue { .. }
        | F::SeveralProjectsForIssue { .. }
        | F::LinearScriptOtherCommand { .. }
        | F::LinearScriptUnreadable { .. } => linear_script::refusal(failure, None),
    }
}

/// Whether `notice` is about Secrets (Infisical or the keyring), which
/// belong with the Workspace and the Project's Secrets, not with Linear.
pub(crate) const fn about_secrets(notice: &IntegrationsNotice) -> bool {
    matches!(
        notice,
        IntegrationsNotice::InfisicalFallbackUsed { .. }
            | IntegrationsNotice::InfisicalUnavailable
            | IntegrationsNotice::InfisicalNoAccountForLink
            | IntegrationsNotice::WeakSecretStoreInUse
    )
}

/// Returns whether `notice` is Kaneo's, shown in Kaneo's section.
pub(crate) const fn about_kaneo(notice: &IntegrationsNotice) -> bool {
    use IntegrationsNotice as N;
    matches!(
        notice,
        N::KaneoAddressInvalid
            | N::KaneoSpecRefused { .. }
            | N::KaneoUnauthorized
            | N::KaneoUnreachable
            | N::KaneoRateLimited
            | N::KaneoSignInTimedOut
            | N::KaneoSignInDenied
            | N::KaneoSignInCanceled
            | N::KaneoPortsBusy
            | N::KaneoAssetHostRefused
            | N::KaneoNarrowed { .. }
            | N::KaneoCloseOutSkipped { .. }
            | N::KaneoProjectKeyAmbiguous { .. }
            | N::KaneoSyncPaused
    )
}

/// Returns whether Kaneo's `notice` says something failed. The others report
/// what was left out or put off, or what the user canceled.
pub(crate) const fn kaneo_failed(notice: &IntegrationsNotice) -> bool {
    use IntegrationsNotice as N;
    about_kaneo(notice)
        && !matches!(
            notice,
            N::KaneoNarrowed { .. }
                | N::KaneoCloseOutSkipped { .. }
                | N::KaneoProjectKeyAmbiguous { .. }
                | N::KaneoRateLimited
                | N::KaneoSyncPaused
                | N::KaneoSignInCanceled
        )
}

/// What a phase 14 notice says, in a toast or a banner.
pub(crate) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::KaneoAddressInvalid
        | N::KaneoSpecRefused { .. }
        | N::KaneoUnauthorized
        | N::KaneoUnreachable
        | N::KaneoRateLimited
        | N::KaneoSignInTimedOut
        | N::KaneoSignInDenied
        | N::KaneoSignInCanceled
        | N::KaneoPortsBusy
        | N::KaneoAssetHostRefused
        | N::KaneoNarrowed { .. }
        | N::KaneoCloseOutSkipped { .. }
        | N::KaneoProjectKeyAmbiguous { .. }
        | N::KaneoSyncPaused => kaneo::notice(notice),
        N::InfisicalFallbackUsed { .. }
        | N::InfisicalUnavailable
        | N::InfisicalNoAccountForLink
        | N::WeakSecretStoreInUse => secrets::notice(notice),
        N::LinearNarrowed { .. } | N::LinearRevokeFailed | N::LinearCloseOutSkipped { .. } => {
            linear::notice(notice)
        }
        N::LinearTeamKeyAmbiguous { .. } => trackers::notice(notice),
    }
}

/// Above each account list, only inside a Fleet.
pub(crate) const FLEET_SHARED: Msg = msg("integrations-fleet-shared");
