//! Phase 14's words (ADR 0115): the commands' labels and why one can't
//! run (the lead's), and each code's words, in the file of the part that
//! sends it: `secrets` (A), `linear` (B), `trackers` (C). Every code is
//! routed here once, so a new one has to be given an owner.

pub(crate) mod linear;
pub(crate) mod secrets;
pub(crate) mod trackers;

use ensemblr_client::integrations::{IntegrationsFailure, IntegrationsNotice};

use crate::command::integrations::{IntegrationsCommand, IntegrationsReason};

/// What a phase 14 command is called in every menu.
pub(crate) const fn label(id: IntegrationsCommand) -> &'static str {
    match id {
        IntegrationsCommand::ShowLinear => "Go to Linear",
        IntegrationsCommand::ConnectLinear => "Connect Linear…",
        IntegrationsCommand::AddInfisicalAccount => "Add Infisical Machine Identity…",
        IntegrationsCommand::ShowRepoSecrets => "Repository Secrets…",
        IntegrationsCommand::RefreshIssues => "Refresh Issues",
        IntegrationsCommand::OpenLinkedIssue => "Open Linked Issue",
        IntegrationsCommand::NewWorkspaceFromIssue => "New Workspace from Issue…",
        IntegrationsCommand::OpenIssue => "Open Issue",
        IntegrationsCommand::FindIssues => "Find Issues",
        IntegrationsCommand::CreateWorkspaceFromIssue => "Create Workspace from Issue…",
        IntegrationsCommand::DismissIssue => "Dismiss Issue",
    }
}

/// Why a phase 14 command can't run, as a menu's tooltip says it.
pub(crate) const fn reason(why: IntegrationsReason) -> &'static str {
    match why {
        IntegrationsReason::ClientIdMissing => {
            "This build has no Linear app to sign in through. Set app.linear.clientId in config.json."
        }
        IntegrationsReason::NoLinkedIssue => "This Workspace wasn't created from an issue.",
        IntegrationsReason::NoIssueSelected => "Select an issue on the Board first.",
    }
}

/// What a phase 14 request's failure says, in a toast.
pub(crate) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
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

/// What a phase 14 notice says, in a toast or a banner.
pub(crate) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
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
