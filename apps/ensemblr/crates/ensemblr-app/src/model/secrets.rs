//! Secrets as plain UI data: masking and the editor's scopes.

use ensemblr_core::integrations::SecretScope;
use ensemblr_core::{ProjectId, WorkspaceId};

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

#[cfg(test)]
mod tests {
    use super::{RowScope, SecretScope, masked};

    #[test]
    fn values_are_never_part_of_a_secret_rows_text() {
        assert_eq!(masked("API_KEY"), "API_KEY  ••••••••");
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
}
