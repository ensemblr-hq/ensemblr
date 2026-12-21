//! The keyring's, Machine Identities' and Secret rows' words.

use crate::strings::{msg, tr, tr_with};
use ensemblr_client::integrations::{
    InfisicalNarrowed, InfisicalProblem, IntegrationsFailure, IntegrationsNotice,
};
use ensemblr_lang::Msg;

/// The Secrets pane's line while the computer that holds its Project isn't
/// connected, so nothing it asks can be read or saved.
pub(crate) const NOT_CONNECTED: Msg = msg("integrations-secrets-not-connected");

/// Why one Machine Identity's projects are missing from a merged picker.
pub(crate) fn narrowed(narrowed: &InfisicalNarrowed) -> String {
    let args = [("label", narrowed.label.as_str().into())];
    match narrowed.problem {
        InfisicalProblem::AuthFailed => tr_with("integrations-secrets-narrowed-auth-failed", &args),
        InfisicalProblem::Unreachable => {
            tr_with("integrations-secrets-narrowed-unreachable", &args)
        }
        InfisicalProblem::KeyringUnavailable => {
            tr_with("integrations-secrets-narrowed-keyring-unavailable", &args)
        }
        InfisicalProblem::SecretMissing => {
            tr_with("integrations-secrets-narrowed-secret-missing", &args)
        }
    }
}

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::KeyringUnavailable { .. } => {
            tr("integrations-secrets-failure-keyring-unavailable").to_owned()
        }
        F::InfisicalInsecureUrl => {
            tr("integrations-secrets-failure-infisical-insecure-url").to_owned()
        }
        F::InfisicalAuthFailed => {
            tr("integrations-secrets-failure-infisical-auth-failed").to_owned()
        }
        F::InfisicalUnreachable => {
            tr("integrations-secrets-failure-infisical-unreachable").to_owned()
        }
        F::UnknownInfisicalAccount { .. } => {
            tr("integrations-secrets-failure-unknown-infisical-account").to_owned()
        }
        F::InfisicalNoAccount => tr("integrations-secrets-failure-infisical-no-account").to_owned(),
        F::InfisicalAmbiguousAccount { .. } => {
            tr("integrations-secrets-failure-infisical-ambiguous-account").to_owned()
        }
        F::InvalidEnvName { .. } => tr("integrations-secrets-failure-invalid-env-name").to_owned(),
        _ => failure.to_string(),
    }
}

/// What `notice` says.
pub(super) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::InfisicalFallbackUsed { .. } => {
            tr("integrations-secrets-notice-infisical-fallback-used").to_owned()
        }
        N::InfisicalUnavailable => {
            tr("integrations-secrets-notice-infisical-unavailable").to_owned()
        }
        N::InfisicalNoAccountForLink => {
            tr("integrations-secrets-notice-infisical-no-account-for-link").to_owned()
        }
        N::WeakSecretStoreInUse => {
            tr("integrations-secrets-notice-weak-secret-store-in-use").to_owned()
        }
        _ => notice.to_string(),
    }
}

/// A Secrets notice's fix, where a Workspace shows it.
pub(crate) const OPEN_SECRETS: Msg = msg("integrations-secrets-open-secrets");
/// The tooltip of a Workspace's Secrets notice's ×.
pub(crate) const HIDE_NOTICE: Msg = msg("integrations-secrets-hide-notice");
/// The Project's link that no Machine Identity here can read.
pub(crate) const NO_IDENTITY: Msg = msg("integrations-secrets-no-identity");
pub(crate) const KEYRING: Msg = msg("integrations-secrets-keyring");
pub(crate) const KEYRING_LINE: Msg = msg("integrations-secrets-keyring-line");
/// [`KEYRING_LINE`] inside a Fleet, which also says the accounts in the
/// sections below are shared.
pub(crate) const KEYRING_LINE_FLEET: Msg = msg("integrations-secrets-keyring-line-fleet");
/// The store's row in its card: where they are kept now.
pub(crate) const STORED_IN: Msg = msg("integrations-secrets-stored-in");
pub(crate) const SYSTEM_KEYRING: Msg = msg("integrations-secrets-system-keyring");
pub(crate) const WEAK_FILE: Msg = msg("integrations-secrets-weak-file");
pub(crate) const MEMORY: Msg = msg("integrations-secrets-memory");
pub(crate) const UNAVAILABLE: Msg = msg("integrations-secrets-unavailable");
pub(crate) const ACCEPT_WEAK: Msg = msg("integrations-secrets-accept-weak");
pub(crate) const CONFIRM_WEAK: Msg = msg("integrations-secrets-confirm-weak");
pub(crate) const WEAK_QUESTION: Msg = msg("integrations-secrets-weak-question");
pub(crate) const WEAK_WARNING: Msg = msg("integrations-secrets-weak-warning");
pub(crate) const IDENTITIES: Msg = msg("integrations-secrets-identities");
pub(crate) const IDENTITIES_LINE: Msg = msg("integrations-secrets-identities-line");
pub(crate) const ADD_IDENTITY: Msg = msg("integrations-secrets-add-identity");
pub(crate) const RECHECK: Msg = msg("integrations-secrets-recheck");
pub(crate) const REMOVE: Msg = msg("integrations-secrets-remove");
pub(crate) const REMOVE_LINE: Msg = msg("integrations-secrets-remove-line");

/// The question before removing a Machine Identity.
pub(crate) fn remove_question(label: &str) -> String {
    tr_with(
        "integrations-secrets-remove-question",
        &[("label", label.into())],
    )
}
pub(crate) const CONNECTED: Msg = msg("integrations-secrets-connected");
pub(crate) const AUTH_FAILED: Msg = msg("integrations-secrets-auth-failed");
pub(crate) const UNREACHABLE: Msg = msg("integrations-secrets-unreachable");
pub(crate) const KEYRING_UNAVAILABLE: Msg = msg("integrations-secrets-keyring-unavailable");
pub(crate) const SECRET_MISSING: Msg = msg("integrations-secrets-secret-missing");
pub(crate) const LABEL: Msg = msg("integrations-secrets-label");
pub(crate) const SITE: Msg = msg("integrations-secrets-site");

/// The hint under the instance field: the two cloud addresses.
pub(crate) fn site_hint() -> String {
    tr_with(
        "integrations-secrets-site-hint",
        &[("us", US_CLOUD.into()), ("eu", EU_CLOUD.into())],
    )
}
pub(crate) const US_CLOUD: &str = "https://app.infisical.com";
pub(crate) const EU_CLOUD: &str = "https://eu.infisical.com";
pub(crate) const CLIENT_ID: Msg = msg("integrations-secrets-client-id");
pub(crate) const CLIENT_SECRET: Msg = msg("integrations-secrets-client-secret");
/// The fields' placeholders: an example where a label would only repeat.
pub(crate) const LABEL_PLACEHOLDER: Msg = msg("integrations-secrets-label-placeholder");
pub(crate) const CLIENT_ID_PLACEHOLDER: Msg = msg("integrations-secrets-client-id-placeholder");
pub(crate) const ADD: Msg = msg("integrations-secrets-add");
pub(crate) const CANCEL: Msg = msg("integrations-secrets-cancel");
pub(crate) const REPO_LINK: Msg = msg("integrations-secrets-repo-link");
pub(crate) const REPO_LINK_LINE: Msg = msg("integrations-secrets-repo-link-line");
pub(crate) const SECRET_ROWS: Msg = msg("integrations-secrets-secret-rows");
pub(crate) const SECRET_ROWS_LINE: Msg = msg("integrations-secrets-secret-rows-line");
pub(crate) const NAME: &str = "VARIABLE_NAME";
pub(crate) const VALUE: Msg = msg("integrations-secrets-value");
pub(crate) const DELETE: Msg = msg("integrations-secrets-delete");
pub(crate) const DELETE_LINE: Msg = msg("integrations-secrets-delete-line");

/// The question before deleting a secret.
pub(crate) fn delete_question(name: &str) -> String {
    tr_with(
        "integrations-secrets-delete-question",
        &[("name", name.into())],
    )
}
pub(crate) const NO_LINK: Msg = msg("integrations-secrets-no-link");
pub(crate) const LOADING: Msg = msg("integrations-secrets-loading");
pub(crate) const APP_SCOPE: Msg = msg("integrations-secrets-app-scope");
pub(crate) const REPOSITORY_SCOPE: Msg = msg("integrations-secrets-repository-scope");
pub(crate) const WORKSPACE_SCOPE: Msg = msg("integrations-secrets-workspace-scope");
pub(crate) const LINK_PROJECT: Msg = msg("integrations-secrets-link-project");
pub(crate) const LINK_ENVIRONMENT: Msg = msg("integrations-secrets-link-environment");
pub(crate) const LINK_PATH: Msg = msg("integrations-secrets-link-path");
pub(crate) const LINK_PATH_LINE: Msg = msg("integrations-secrets-link-path-line");
pub(crate) const SAVE_LINK: Msg = msg("integrations-secrets-save-link");
pub(crate) const SAVE_DETECTED_LINE: Msg = msg("integrations-secrets-save-detected-line");
pub(crate) const DETECTED: Msg = msg("integrations-secrets-detected");
pub(crate) const COMMITTED: Msg = msg("integrations-secrets-committed");
pub(crate) const DISMISS: Msg = msg("integrations-secrets-dismiss");
pub(crate) const CHOOSE_IDENTITY: Msg = msg("integrations-secrets-choose-identity");
pub(crate) const WORKSPACE: Msg = msg("integrations-secrets-workspace");

pub(crate) const SITE_NEEDS_HTTPS: Msg = msg("integrations-secrets-site-needs-https");
pub(crate) const NEEDS_CLIENT_ID: Msg = msg("integrations-secrets-needs-client-id");
pub(crate) const NEEDS_SECRET: Msg = msg("integrations-secrets-needs-secret");

/// More than one Machine Identity matches the instance.
pub(crate) const AMBIGUOUS_IDENTITY: Msg = msg("integrations-secrets-ambiguous-identity");

/// The heading over the names a Secret resolves to.
pub(crate) const RESOLVED_NAMES: Msg = msg("integrations-secrets-resolved-names");

/// A stored Secret's line.
pub(crate) const STORED_HERE: Msg = msg("integrations-secrets-stored-here");

/// Under the new Secret's name.
pub(crate) const NAME_REPLACES: Msg = msg("integrations-secrets-name-replaces");

/// Secrets with no Project chosen.
pub(crate) const CHOOSE_PROJECT: Msg = msg("integrations-secrets-choose-project");

/// A link whose Machine Identity is gone.
pub(crate) const UNKNOWN_IDENTITY: Msg = msg("integrations-secrets-unknown-identity");

/// What a computer-wide Secret reaches.
pub(crate) const SCOPE_EVERYWHERE: Msg = msg("integrations-secrets-scope-everywhere");

/// What a Project's Secret reaches.
pub(crate) const SCOPE_PROJECT: Msg = msg("integrations-secrets-scope-project");

/// What a Workspace's Secret reaches.
pub(crate) const SCOPE_WORKSPACE: Msg = msg("integrations-secrets-scope-workspace");

/// The empty list of machine identities.
pub(crate) const NO_IDENTITIES: Msg = msg("integrations-secrets-no-identities");
/// The add row's name once an identity is listed.
pub(crate) const ANOTHER_IDENTITY: Msg = msg("integrations-secrets-another-identity");

/// The add dialog's line: what a machine identity is for.
pub(crate) const ADD_IDENTITY_LINE: Msg = msg("integrations-secrets-add-identity-line");

/// Under the client secret field.
pub(crate) const SECRET_ONCE: Msg = msg("integrations-secrets-secret-once");

/// What removing a Machine Identity does, inside a Fleet.
pub(crate) const REMOVE_LINE_FLEET: Msg = msg("integrations-secrets-remove-line-fleet");

/// What deleting a shared row does.
pub(crate) const DELETE_LINE_FLEET: Msg = msg("integrations-secrets-delete-line-fleet");

/// Under a row the Fleet has.
pub(crate) const STORED_SHARED: Msg = msg("integrations-secrets-stored-shared");

/// Under a row marked to stay here.
pub(crate) const STORED_ONLY_HERE: Msg = msg("integrations-secrets-stored-only-here");

/// The switch that keeps a row off the Fleet.
pub(crate) const ONLY_HERE: Msg = msg("integrations-secrets-only-here");

/// The body of the question before a row replaces the Fleet's.
pub(crate) const SHARE_LINE: Msg = msg("integrations-secrets-share-line");

/// Confirms sharing the row.
pub(crate) const SHARE_OK: Msg = msg("integrations-secrets-share-ok");

/// The question before a marked row `name` replaces the Fleet's. Returns it.
pub(crate) fn share_question(name: &str) -> String {
    tr_with(
        "integrations-secrets-share-question",
        &[("name", name.into())],
    )
}
