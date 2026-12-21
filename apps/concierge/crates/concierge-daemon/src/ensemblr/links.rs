//! The Ensemblr Projects a Concierge Project or Task links, as clients set
//! them, and Ensemblr's Projects, as clients pick from them.

use concierge_core::{EnsemblrProject, MAX_LINKED_ENSEMBLR_PROJECTS, Project, ProjectId, Task};
use concierge_event::ProjectEvent;
use concierge_protocol::{
    EnsemblrLinkOwner, EnsemblrLinks, EnsemblrProjectInfo, EnsemblrState, Failure, FailureKind,
};
use ensemblr_bridge::ops::{LIST_PROJECTS, ListConciergeProjects, Projects};

use super::client;
use crate::registry::{Registry, Shared, internal, unknown_task};

pub(crate) fn validate_scope(task: &Task, project: Option<&Project>) -> Result<(), Failure> {
    let projects = task
        .ensemblr_projects(project)
        .map_err(|error| Failure::new(FailureKind::Internal, error.to_string()))?;
    if projects.len() > MAX_LINKED_ENSEMBLR_PROJECTS {
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            format!(
                "Link at most {MAX_LINKED_ENSEMBLR_PROJECTS} Ensemblr Projects across a Task and its Project."
            ),
        ));
    }
    Ok(())
}

/// `projects` as the wire names them.
pub(crate) fn infos(projects: &[EnsemblrProject]) -> Vec<EnsemblrProjectInfo> {
    projects
        .iter()
        .map(|project| EnsemblrProjectInfo {
            origin: project.origin().map(str::to_owned),
            id: project.id().to_owned(),
            name: project.name().to_owned(),
        })
        .collect()
}

/// The links a client asked for.
///
/// # Errors
///
/// [`FailureKind::InvalidRequest`] for more than
/// [`MAX_LINKED_ENSEMBLR_PROJECTS`], or an id or name that can't be one.
fn parse(infos: Vec<EnsemblrProjectInfo>) -> Result<Vec<EnsemblrProject>, Failure> {
    if infos.len() > MAX_LINKED_ENSEMBLR_PROJECTS {
        return Err(Failure::new(
            FailureKind::InvalidRequest,
            format!("Link at most {MAX_LINKED_ENSEMBLR_PROJECTS} Ensemblr Projects."),
        ));
    }
    infos
        .into_iter()
        .map(|info| {
            EnsemblrProject::new(&info.id, &info.name)
                .and_then(|link| link.with_origin(info.origin))
                .map_err(|error| Failure::new(FailureKind::InvalidRequest, error.to_string()))
        })
        .collect()
}

impl Registry {
    /// Replaces what `links.owner` links with `links.projects`.
    pub(crate) async fn set_ensemblr_projects(&self, links: EnsemblrLinks) -> Result<(), Failure> {
        let projects = parse(links.projects)?;
        match links.owner {
            EnsemblrLinkOwner::Project { id } => self.set_project_links(id, projects).await,
            EnsemblrLinkOwner::Task { id } => {
                let _changing = self.projects.lock().await;
                let task = self
                    .shared
                    .store
                    .read(move |reader| reader.task(id))
                    .await
                    .map_err(|error| internal(&error))?
                    .ok_or_else(|| unknown_task(id))?
                    .task;
                let project = match task.project() {
                    Some(id) => Some(self.project(id).await?),
                    None => None,
                };
                validate_scope(
                    &task.with_ensemblr_projects(projects.clone()),
                    project.as_ref(),
                )?;
                self.task(id)
                    .await?
                    .set_ensemblr_projects(projects)
                    .reply()
                    .await
            }
        }
    }

    /// Links every Task in `project` to `projects`. A running one that
    /// reaches less stops Claude at once; one that reaches more waits for
    /// the turn.
    async fn set_project_links(
        &self,
        project: ProjectId,
        projects: Vec<EnsemblrProject>,
    ) -> Result<(), Failure> {
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        let changed = current.clone().with_ensemblr_projects(projects);
        if changed.ensemblr_projects() == current.ensemblr_projects() {
            return Ok(());
        }
        let tasks = self
            .shared
            .store
            .read(concierge_store::Reader::tasks)
            .await
            .map_err(|error| internal(&error))?;
        for summary in tasks {
            if summary.task.project() == Some(project) {
                validate_scope(&summary.task, Some(&changed))?;
            }
        }
        self.save(ProjectEvent::EnsemblrProjectsSet {
            project,
            projects: changed.ensemblr_projects().to_vec(),
        })
        .await?;
        self.project_ensemblr_projects_changed(
            project,
            current.ensemblr_projects(),
            changed.ensemblr_projects(),
        )
        .await;
        self.shared.publish_projects();
        Ok(())
    }
}

/// The Projects Ensemblr has on this Machine.
///
/// # Errors
///
/// [`FailureKind::EnsemblrUnavailable`] unless the Bridge is running and
/// Ensemblr answers.
pub(crate) async fn list(shared: &Shared) -> Result<Vec<EnsemblrProjectInfo>, Failure> {
    let link = shared.ensemblr.link();
    let endpoint = match (&link.state, link.endpoint) {
        (EnsemblrState::Running, Some(endpoint)) => endpoint,
        (state, _) => return Err(unavailable(why_not(state))),
    };
    let Projects { projects } = client::invoke(
        &endpoint,
        LIST_PROJECTS,
        &ListConciergeProjects {},
        client::CALL_TIMEOUT,
    )
    .await
    .map_err(|error| unavailable(format!("{error}. Check Ensemblr, then try again.")))?;
    Ok(projects
        .into_iter()
        .map(|project| EnsemblrProjectInfo {
            origin: project.origin,
            id: project.project_id,
            name: project.name,
        })
        .collect())
}

fn unavailable(message: impl Into<String>) -> Failure {
    Failure::new(FailureKind::EnsemblrUnavailable, message)
}

/// Why Ensemblr's Projects can't be listed while the Bridge is `state`.
fn why_not(state: &EnsemblrState) -> String {
    match state {
        EnsemblrState::NotRunning | EnsemblrState::Running => {
            "Ensemblr isn't running. Open it, then try again.".to_owned()
        }
        EnsemblrState::NotInstalled => "Ensemblr isn't installed on this computer.".to_owned(),
        EnsemblrState::VersionMismatch {
            ensemblr,
            concierge,
        } => format!(
            "Ensemblr {ensemblr} and Concierge {concierge} don't match. Update both, then try again."
        ),
        EnsemblrState::NotAnswering { reason } | EnsemblrState::Untrusted { reason } => {
            reason.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_protocol::{EnsemblrProjectInfo, EnsemblrState, FailureKind};

    use super::{parse, why_not};
    /// Returns an Ensemblr Project fixture for the supplied identifiers.
    fn info(id: &str, name: &str) -> EnsemblrProjectInfo {
        EnsemblrProjectInfo {
            origin: None,
            id: id.to_owned(),
            name: name.to_owned(),
        }
    }

    #[test]
    fn too_many_links_or_a_blank_id_is_an_invalid_request() {
        let many = (0..=64).map(|n| info(&n.to_string(), "P")).collect();
        for asked in [many, vec![info(" ", "Website")]] {
            assert_eq!(parse(asked).unwrap_err().kind, FailureKind::InvalidRequest);
        }
        assert_eq!(parse(vec![info("web", "Website")]).unwrap().len(), 1);
    }

    #[test]
    fn a_bridge_that_isnt_running_says_why_in_words() {
        assert_eq!(
            why_not(&EnsemblrState::NotRunning),
            "Ensemblr isn't running. Open it, then try again."
        );
        let reason = "It isn't private to you.".to_owned();
        assert_eq!(
            why_not(&EnsemblrState::Untrusted {
                reason: reason.clone()
            }),
            reason
        );
    }
}
