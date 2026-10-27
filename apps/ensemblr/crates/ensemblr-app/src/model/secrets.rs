//! Secrets as plain UI data: masking and the two-step destructive action.

use ensemblr_core::integrations::{InfisicalAccountId, SecretScope};
use ensemblr_core::{ProjectId, WorkspaceId};

/// A Machine Identity waits for a second Remove click before it is forgotten.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct RemoveIdentity(Option<InfisicalAccountId>);

impl RemoveIdentity {
    /// Arms `account`; `true` when that same account was already armed.
    pub(crate) fn confirm(&mut self, account: InfisicalAccountId) -> bool {
        if self.0 == Some(account) {
            self.0 = None;
            true
        } else {
            self.0 = Some(account);
            false
        }
    }

    /// Whether `account` is waiting for its confirmation.
    pub(crate) fn is_armed(self, account: InfisicalAccountId) -> bool {
        self.0 == Some(account)
    }
}

/// A secret's name, with a fixed mask that says its value exists without
/// revealing its length or any part of it.
pub(crate) fn masked(name: &str) -> String {
    format!("{name}  ••••••••")
}

/// Which secret layer the Repository → Secrets editor is showing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RowScope {
    App,
    #[default]
    Repository,
    Workspace,
}

impl RowScope {
    pub(crate) const ALL: [Self; 3] = [Self::App, Self::Repository, Self::Workspace];

    /// The daemon scope, when this pane has the id that scope needs.
    pub(crate) const fn resolve(
        self,
        project: Option<ProjectId>,
        workspace: Option<WorkspaceId>,
    ) -> Option<SecretScope> {
        match self {
            Self::App => Some(SecretScope::App),
            Self::Repository => match project {
                Some(project) => Some(SecretScope::Repository(project)),
                None => None,
            },
            Self::Workspace => match workspace {
                Some(workspace) => Some(SecretScope::Workspace(workspace)),
                None => None,
            },
        }
    }
}

/// One Secret row waits for a second Delete click in the same scope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RemoveSecretRow(Option<(RowScope, String)>);

impl RemoveSecretRow {
    /// Arms the row; `true` when this same row and scope were already armed.
    pub(crate) fn confirm(&mut self, scope: RowScope, name: String) -> bool {
        let selected = (scope, name);
        if self.0.as_ref() == Some(&selected) {
            self.0 = None;
            true
        } else {
            self.0 = Some(selected);
            false
        }
    }

    /// Whether this row is waiting for its second click.
    pub(crate) fn is_armed(&self, scope: RowScope, name: &str) -> bool {
        self.0
            .as_ref()
            .is_some_and(|(armed_scope, armed_name)| *armed_scope == scope && armed_name == name)
    }

    /// Cancels any pending deletion, such as when the scope changes.
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{RemoveIdentity, RemoveSecretRow, RowScope, SecretScope, masked};

    #[test]
    fn values_are_never_part_of_a_secret_rows_text() {
        assert_eq!(masked("API_KEY"), "API_KEY  ••••••••");
    }

    #[test]
    fn removing_a_machine_identity_takes_two_matching_clicks() {
        let account =
            ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(7));
        let other =
            ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(8));
        let mut remove = RemoveIdentity::default();

        assert!(!remove.confirm(account));
        assert!(remove.is_armed(account));
        assert!(!remove.confirm(other));
        assert!(!remove.is_armed(account));
        assert!(remove.confirm(other));
    }

    #[test]
    fn each_editor_scope_maps_to_the_daemons_scope() {
        let project = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(9));
        let workspace = ensemblr_core::WorkspaceId::from_uuid(uuid::Uuid::from_u128(10));

        assert_eq!(RowScope::App.resolve(None, None), Some(SecretScope::App));
        assert_eq!(
            RowScope::Repository.resolve(Some(project), Some(workspace)),
            Some(SecretScope::Repository(project))
        );
        assert_eq!(
            RowScope::Workspace.resolve(Some(project), Some(workspace)),
            Some(SecretScope::Workspace(workspace))
        );
    }

    #[test]
    fn deleting_a_secret_row_takes_two_clicks_in_the_same_scope() {
        let mut remove = RemoveSecretRow::default();

        assert!(!remove.confirm(RowScope::Repository, "API_KEY".to_owned()));
        assert!(remove.is_armed(RowScope::Repository, "API_KEY"));
        assert!(!remove.confirm(RowScope::Workspace, "API_KEY".to_owned()));
        assert!(!remove.is_armed(RowScope::Repository, "API_KEY"));
        assert!(remove.confirm(RowScope::Workspace, "API_KEY".to_owned()));

        assert!(!remove.confirm(RowScope::App, "TOKEN".to_owned()));
        remove.clear();
        assert!(!remove.is_armed(RowScope::App, "TOKEN"));
    }
}
