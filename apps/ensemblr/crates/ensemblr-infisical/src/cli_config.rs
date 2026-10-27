//! A worktree's `.infisical.json`, which Infisical's CLI writes: only its
//! `workspaceId`, `defaultEnvironment` and `domain` are read, and it is
//! never written. `defaultSecretPath` and `gitBranchToEnvironmentMapping`
//! are left alone (Ensemblr 0.2's integrations guide).

use std::path::Path;

use serde::Deserialize;

/// The file's name, at the worktree's top.
pub const CLI_CONFIG: &str = ".infisical.json";

/// What a worktree's `.infisical.json` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    /// The project's id.
    pub project_id: String,
    /// The environment's slug, if it names one.
    pub environment: Option<String>,
    /// The instance, as written, if it names one.
    pub domain: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct File {
    workspace_id: Option<String>,
    default_environment: Option<String>,
    domain: Option<String>,
}

/// The `.infisical.json` at the top of `worktree`, if there is one that
/// names a project. A file that doesn't parse is none.
#[must_use]
pub fn read_cli_config(worktree: &Path) -> Option<Detected> {
    let text = std::fs::read_to_string(worktree.join(CLI_CONFIG)).ok()?;
    let file: File = serde_json::from_str(&text).ok()?;
    let project_id = file.workspace_id.filter(|id| !id.trim().is_empty())?;
    let present = |value: Option<String>| value.filter(|value| !value.trim().is_empty());
    Some(Detected {
        project_id,
        environment: present(file.default_environment),
        domain: present(file.domain),
    })
}

#[cfg(test)]
mod tests {
    use super::{CLI_CONFIG, Detected, read_cli_config};

    #[test]
    fn only_three_fields_of_the_cli_config_are_read() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::write(
            temp.path().join(CLI_CONFIG),
            r#"{"workspaceId": "proj-1", "defaultEnvironment": "dev",
                "domain": "https://eu.infisical.com/api", "defaultSecretPath": "/apps/web",
                "gitBranchToEnvironmentMapping": {"main": "prod"}}"#,
        )
        .unwrap();

        assert_eq!(
            read_cli_config(temp.path()),
            Some(Detected {
                project_id: "proj-1".to_owned(),
                environment: Some("dev".to_owned()),
                domain: Some("https://eu.infisical.com/api".to_owned()),
            })
        );
    }

    #[test]
    fn a_cli_config_without_a_project_or_unreadable_is_none() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(read_cli_config(temp.path()), None);
        std::fs::write(
            temp.path().join(CLI_CONFIG),
            r#"{"defaultEnvironment": "dev"}"#,
        )
        .unwrap();
        assert_eq!(read_cli_config(temp.path()), None);
        std::fs::write(temp.path().join(CLI_CONFIG), "not json").unwrap();
        assert_eq!(read_cli_config(temp.path()), None);
    }
}
