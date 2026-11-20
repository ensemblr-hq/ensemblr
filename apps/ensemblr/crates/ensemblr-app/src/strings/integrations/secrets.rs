//! The keyring's, Machine Identities' and Secret rows' words.

use ensemblr_client::integrations::{
    InfisicalNarrowed, InfisicalProblem, IntegrationsFailure, IntegrationsNotice,
};

/// The Secrets pane's line while the computer that holds its Project isn't
/// connected, so nothing it asks can be read or saved.
pub(crate) const NOT_CONNECTED: &str =
    "The computer that holds this Project isn't connected, so its secrets can't be read or saved.";

/// Why one Machine Identity's projects are missing from a merged picker.
pub(crate) fn narrowed(narrowed: &InfisicalNarrowed) -> String {
    let reason = match narrowed.problem {
        InfisicalProblem::AuthFailed => "its client credentials were refused",
        InfisicalProblem::Unreachable => "its instance could not be reached",
        InfisicalProblem::KeyringUnavailable => "the keyring could not give its client secret",
        InfisicalProblem::SecretMissing => "its client secret is missing from the keyring",
    };
    format!(
        "Couldn't list Infisical projects for {}: {reason}.",
        narrowed.label
    )
}

/// What `failure` says.
pub(super) fn failure(failure: &IntegrationsFailure) -> String {
    use IntegrationsFailure as F;
    match failure {
        F::KeyringUnavailable { .. } => {
            "No keyring is available. Choose the encrypted file store before saving a secret."
                .to_owned()
        }
        F::InfisicalInsecureUrl => {
            "Use HTTPS for Infisical, except for an instance on this computer.".to_owned()
        }
        F::InfisicalAuthFailed => "Infisical refused that client ID and client secret.".to_owned(),
        F::InfisicalUnreachable => "Infisical could not be reached.".to_owned(),
        F::UnknownInfisicalAccount { .. } => {
            "That Machine Identity is no longer on this computer.".to_owned()
        }
        F::InfisicalNoAccount => {
            "No Machine Identity reaches the linked Infisical instance.".to_owned()
        }
        F::InfisicalAmbiguousAccount { .. } => {
            "Choose which Machine Identity should resolve this Secrets link.".to_owned()
        }
        F::InvalidEnvName { .. } => {
            "Use an environment variable name such as API_KEY. ENSEMBLR_ names are reserved."
                .to_owned()
        }
        _ => failure.to_string(),
    }
}

/// What `notice` says.
pub(super) fn notice(notice: &IntegrationsNotice) -> String {
    use IntegrationsNotice as N;
    match notice {
        N::InfisicalFallbackUsed { .. } => {
            "Infisical did not answer, so this launch used the last values it returned.".to_owned()
        }
        N::InfisicalUnavailable => {
            "Infisical did not answer. The process started without its variables.".to_owned()
        }
        N::InfisicalNoAccountForLink => {
            "This Secrets link has no matching Machine Identity on this computer.".to_owned()
        }
        N::WeakSecretStoreInUse => {
            "Secrets are in an encrypted file whose key is beside it. This is weaker than the system keyring."
                .to_owned()
        }
        _ => notice.to_string(),
    }
}

/// A Secrets notice's fix, where a Workspace shows it.
pub(crate) const OPEN_SECRETS: &str = "Open Secrets settings";
/// The tooltip of a Workspace's Secrets notice's ×.
pub(crate) const HIDE_NOTICE: &str = "Hide in this Workspace until Ensemblr restarts";
/// The Project's link that no Machine Identity here can read.
pub(crate) const NO_IDENTITY: &str =
    "No Machine Identity on this computer can read this link, so launches get none of its secrets.";
pub(crate) const KEYRING: &str = "Secret storage";
pub(crate) const KEYRING_LINE: &str = "Credentials and Secret rows stay on this computer.";
/// The store's row in its card: where they are kept now.
pub(crate) const STORED_IN: &str = "Stored in";
pub(crate) const SYSTEM_KEYRING: &str = "System keyring";
pub(crate) const WEAK_FILE: &str = "Encrypted file (weaker)";
pub(crate) const MEMORY: &str = "Memory only";
pub(crate) const UNAVAILABLE: &str = "Unavailable";
pub(crate) const ACCEPT_WEAK: &str = "Use encrypted file";
pub(crate) const CONFIRM_WEAK: &str = "Use encrypted file";
pub(crate) const WEAK_QUESTION: &str = "Keep secrets in an encrypted file?";
pub(crate) const WEAK_WARNING: &str = "The file is encrypted, but its key is stored beside it. Anyone who can read both files can recover the secrets.";
pub(crate) const IDENTITIES: &str = "Infisical machine identities";
pub(crate) const IDENTITIES_LINE: &str = "Each identity is local to this computer and can read only the Infisical projects it was granted.";
pub(crate) const ADD_IDENTITY: &str = "Add machine identity";
pub(crate) const RECHECK: &str = "Check again";
pub(crate) const REMOVE: &str = "Remove";
pub(crate) const REMOVE_LINE: &str =
    "Projects linked through it stop getting their secrets until you add it again.";

/// The question before removing a Machine Identity.
pub(crate) fn remove_question(label: &str) -> String {
    format!("Remove {label}?")
}
pub(crate) const CONNECTED: &str = "Connected";
pub(crate) const AUTH_FAILED: &str = "Client credentials refused";
pub(crate) const UNREACHABLE: &str = "Instance unreachable";
pub(crate) const KEYRING_UNAVAILABLE: &str =
    "Keyring unavailable, so its client secret couldn't be read";
pub(crate) const SECRET_MISSING: &str = "Client secret missing: add the Machine Identity again";
pub(crate) const LABEL: &str = "Name";
pub(crate) const SITE: &str = "Instance";
pub(crate) const US_CLOUD: &str = "https://app.infisical.com";
pub(crate) const EU_CLOUD: &str = "https://eu.infisical.com";
pub(crate) const CLIENT_ID: &str = "Client ID";
pub(crate) const CLIENT_SECRET: &str = "Client secret";
/// The fields' placeholders: an example where a label would only repeat.
pub(crate) const LABEL_PLACEHOLDER: &str = "Such as production";
pub(crate) const CLIENT_ID_PLACEHOLDER: &str = "From the identity's Universal Auth";
pub(crate) const ADD: &str = "Add";
pub(crate) const CANCEL: &str = "Cancel";
pub(crate) const REPO_LINK: &str = "Secrets link";
pub(crate) const REPO_LINK_LINE: &str = "A link names an Infisical project, environment and path. Values are resolved only when a terminal or script starts.";
pub(crate) const SECRET_ROWS: &str = "Secret rows";
pub(crate) const SECRET_ROWS_LINE: &str =
    "Values are write-only. Ensemblr shows names and replacement fields, never stored values.";
pub(crate) const NAME: &str = "VARIABLE_NAME";
pub(crate) const VALUE: &str = "New value";
pub(crate) const DELETE: &str = "Delete";
pub(crate) const DELETE_LINE: &str = "Its value goes from this computer and can't be brought back.";

/// The question before deleting a secret.
pub(crate) fn delete_question(name: &str) -> String {
    format!("Delete {name}?")
}
pub(crate) const NO_LINK: &str = "No Infisical link is set for this repository.";
pub(crate) const LOADING: &str = "Reading secrets…";
pub(crate) const APP_SCOPE: &str = "App";
pub(crate) const REPOSITORY_SCOPE: &str = "Repository";
pub(crate) const WORKSPACE_SCOPE: &str = "Workspace";
pub(crate) const LINK_PROJECT: &str = "Project";
pub(crate) const LINK_ENVIRONMENT: &str = "Environment";
pub(crate) const LINK_PATH: &str = "Path";
pub(crate) const SAVE_LINK: &str = "Save link";
pub(crate) const SAVE_DETECTED_LINE: &str =
    "Save writes this selection to .ensemblr/settings.toml.";
pub(crate) const DETECTED: &str = "Detected from .infisical.json";
pub(crate) const COMMITTED: &str = "Saved in .ensemblr/settings.toml";
pub(crate) const DISMISS: &str = "Dismiss";
pub(crate) const CHOOSE_IDENTITY: &str = "Choose identity";
pub(crate) const WORKSPACE: &str = "Write through Workspace";

pub(crate) const SITE_NEEDS_HTTPS: &str = "The address starts with https://.";
pub(crate) const NEEDS_CLIENT_ID: &str = "Enter the identity's client ID.";
pub(crate) const NEEDS_SECRET: &str = "Enter the identity's client secret.";

/// More than one Machine Identity matches the instance.
pub(crate) const AMBIGUOUS_IDENTITY: &str = "More than one identity matches this instance.";

/// The heading over the names a Secret resolves to.
pub(crate) const RESOLVED_NAMES: &str = "Resolved names";

/// A stored Secret's line.
pub(crate) const STORED_HERE: &str = "Stored on this computer. The value stays hidden.";

/// Under the new Secret's name.
pub(crate) const NAME_REPLACES: &str = "Using an existing name replaces its value.";

/// Secrets with no Project chosen.
pub(crate) const CHOOSE_PROJECT: &str = "Choose a Project to edit its secrets.";

/// A link whose Machine Identity is gone.
pub(crate) const UNKNOWN_IDENTITY: &str = "Unknown identity";

/// What a computer-wide Secret reaches.
pub(crate) const SCOPE_EVERYWHERE: &str = "Every Project and Workspace on this computer.";

/// What a Project's Secret reaches.
pub(crate) const SCOPE_PROJECT: &str = "Every Workspace in this Project.";

/// What a Workspace's Secret reaches.
pub(crate) const SCOPE_WORKSPACE: &str = "Only the selected Workspace.";

/// The empty list of machine identities.
pub(crate) const NO_IDENTITIES: &str = "No machine identities yet";

/// The add dialog's line: what a machine identity is for.
pub(crate) const ADD_IDENTITY_LINE: &str = "A machine identity lets Ensemblr read your \
     Projects' secrets from Infisical on this computer, when a terminal or script starts.";

/// Under the client secret field.
pub(crate) const SECRET_ONCE: &str = "It is sent once and never shown again.";
