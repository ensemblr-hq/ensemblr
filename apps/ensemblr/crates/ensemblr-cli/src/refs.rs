//! Naming a Project or a Workspace on the command line: its name, its id,
//! or the start of its id, as `concierge`'s `ProjectRef` does. A name that
//! matches, ignoring case, wins over an id that starts with what was typed.

use std::convert::Infallible;
use std::fmt::Display;
use std::str::FromStr;

use ensemblr_base::same_name;
use ensemblr_client::{Client, ProjectInfo, SessionSummary, WorkspaceSummary};
use ensemblr_core::{ProjectId, SessionId, WorkspaceId};

use crate::CliError;

/// A Project as the user typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectRef(String);

impl FromStr for ProjectRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl ProjectRef {
    /// The Project this names, among the ones the daemon knows.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<ProjectId, CliError> {
        self.pick(&client.list_projects().await?)
    }

    fn pick(&self, projects: &[ProjectInfo]) -> Result<ProjectId, CliError> {
        let candidates = projects
            .iter()
            .map(|project| (project.id, project.name.as_str()));
        pick(&self.0, candidates, "Project", "ensemblr project list")
    }
}

/// A Workspace as the user typed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkspaceRef(String);

impl FromStr for WorkspaceRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl WorkspaceRef {
    /// The Workspace this names, live or archived, in any Project.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<WorkspaceId, CliError> {
        let mut workspaces = client.list_workspaces(None, false).await?;
        workspaces.extend(client.list_workspaces(None, true).await?);
        self.pick(&workspaces)
    }

    fn pick(&self, workspaces: &[WorkspaceSummary]) -> Result<WorkspaceId, CliError> {
        let candidates = workspaces
            .iter()
            .map(|workspace| (workspace.id, workspace.name.as_str()));
        pick(&self.0, candidates, "Workspace", "ensemblr workspace list")
    }
}

/// A Session as the user typed it: its tab's name, its id, or the start
/// of its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionRef(String);

impl FromStr for SessionRef {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(Self(text.trim().to_owned()))
    }
}

impl SessionRef {
    /// The Session this names, in any Workspace.
    pub(crate) async fn resolve(&self, client: &Client) -> Result<SessionId, CliError> {
        let summaries = client.subscribe_workspaces().await?;
        self.pick(summaries.sessions())
    }

    fn pick(&self, sessions: &[SessionSummary]) -> Result<SessionId, CliError> {
        let candidates = sessions
            .iter()
            .map(|session| (session.id, session.name.as_deref().unwrap_or_default()));
        pick(&self.0, candidates, "Session", "ensemblr session list")
    }
}

/// The one id among `candidates` that is `typed` in full, or else whose name
/// is `typed`, ignoring case, or else whose id starts with it.
pub(crate) fn pick<'a, Id>(
    typed: &str,
    candidates: impl Iterator<Item = (Id, &'a str)> + Clone,
    kind: &str,
    list: &str,
) -> Result<Id, CliError>
where
    Id: Copy + Display,
{
    if typed.is_empty() {
        return Err(CliError::Usage(format!(
            "name a {kind} by its name or its id"
        )));
    }
    let lowered = typed.to_ascii_lowercase();
    if let Some((id, _)) = candidates.clone().find(|(id, _)| id.to_string() == lowered) {
        return Ok(id);
    }
    let named: Vec<Id> = candidates
        .clone()
        .filter(|(_, name)| same_name(name, typed))
        .map(|(id, _)| id)
        .collect();
    let matching = if named.is_empty() {
        candidates
            .map(|(id, _)| id)
            .filter(|id| id.to_string().starts_with(&lowered))
            .collect()
    } else {
        named
    };
    match matching.as_slice() {
        [id] => Ok(*id),
        [] => Err(CliError::Usage(format!(
            "no {kind} is called {typed:?} or has an id that starts with it; `{list}` lists them"
        ))),
        several => Err(CliError::Usage(format!(
            "{} {kind}s match {typed:?}; use the id",
            several.len()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::HarnessId;

    use super::{ProjectRef, SessionRef, WorkspaceRef};
    use crate::CliError;
    use crate::tests::{project, workspace};

    #[test]
    fn a_name_an_id_or_a_unique_start_of_one_names_a_project() {
        let projects = [
            project("0190f0e2-6c1e-7b1a-9f00-000000000001", "concierge"),
            project("0190f0e2-6c1e-7b1a-9f00-000000000002", "ensemblr"),
            project("0290f0e2-6c1e-7b1a-9f00-000000000003", "0190"),
        ];
        let pick = |typed: &str| typed.parse::<ProjectRef>().unwrap().pick(&projects);

        assert_eq!(pick("Concierge").unwrap(), projects[0].id);
        assert_eq!(pick(&projects[1].id.to_string()).unwrap(), projects[1].id);
        assert_eq!(pick("0290").unwrap(), projects[2].id);
        // The name beats the two ids that start with it.
        assert_eq!(pick("0190").unwrap(), projects[2].id);
    }

    #[test]
    fn a_name_in_any_script_matches_whatever_its_case() {
        let workspaces = [
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a1", "Dvořák"),
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a2", "Élan"),
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a3", "ΟΣ"),
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a4", "Straße"),
        ];
        let pick = |typed: &str| typed.parse::<WorkspaceRef>().unwrap().pick(&workspaces);

        assert_eq!(pick("dvořák").unwrap(), workspaces[0].id);
        assert_eq!(pick("élan").unwrap(), workspaces[1].id);
        assert_eq!(pick("οσ").unwrap(), workspaces[2].id);
        assert_eq!(pick("ος").unwrap(), workspaces[2].id);
        assert_eq!(pick("STRAẞE").unwrap(), workspaces[3].id);
    }

    #[test]
    fn a_full_id_beats_another_candidates_name() {
        let projects = [
            project("0190f0e2-6c1e-7b1a-9f00-000000000001", "concierge"),
            project(
                "0190f0e2-6c1e-7b1a-9f00-000000000002",
                "0190f0e2-6c1e-7b1a-9f00-000000000001",
            ),
        ];
        let picked = "0190f0e2-6c1e-7b1a-9f00-000000000001"
            .parse::<ProjectRef>()
            .unwrap()
            .pick(&projects);

        assert_eq!(picked.unwrap(), projects[0].id);
    }

    #[test]
    fn an_ambiguous_unknown_or_empty_reference_is_a_usage_error() {
        let workspaces = [
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a1", "bach"),
            workspace("0190f0e2-6c1e-7b1a-9f00-0000000000a2", "bach"),
        ];

        for typed in ["bach", "0190", "brahms", " "] {
            let picked = typed.parse::<WorkspaceRef>().unwrap().pick(&workspaces);
            assert!(
                matches!(picked, Err(CliError::Usage(_))),
                "{typed}: {picked:?}"
            );
        }
        let picked = "0190f0e2-6c1e-7b1a-9f00-0000000000a2"
            .parse::<WorkspaceRef>()
            .unwrap()
            .pick(&workspaces)
            .unwrap();
        assert_eq!(picked, workspaces[1].id);
    }

    #[test]
    fn a_session_is_named_by_its_tab_or_its_id() {
        let workspace = "0190f0e2-6c1e-7b1a-9f00-0000000000ff".parse().unwrap();
        let session = |id: &str, name: Option<&str>| SessionSummary {
            name: name.map(str::to_owned),
            ..SessionSummary::new(
                id.parse().unwrap(),
                workspace,
                HarnessId::Fake,
                None,
                SessionState::Idle,
            )
        };
        let sessions = [
            session("0190f0e2-6c1e-7b1a-9f00-0000000000b1", Some("Parser")),
            session("0190f0e2-6c1e-7b1a-9f00-0000000000b2", None),
        ];
        let pick = |typed: &str| typed.parse::<SessionRef>().unwrap().pick(&sessions);

        assert_eq!(pick("parser").unwrap(), sessions[0].id);
        assert_eq!(
            pick("0190f0e2-6c1e-7b1a-9f00-0000000000b2").unwrap(),
            sessions[1].id
        );
        assert!(matches!(pick("0190"), Err(CliError::Usage(_))));
    }
}
