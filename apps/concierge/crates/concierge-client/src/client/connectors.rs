//! Connectors, as Settings, the Project and Automation editors, a Task's
//! header and `concierge connectors` show and change them (ADR 0056).

use concierge_core::{ProjectId, TaskId};
use concierge_protocol::{
    ConnectorChangeSpec, ConnectorChanges, ConnectorScope, ConnectorsReport, EnsemblrLinkOwner,
    EnsemblrLinks, EnsemblrProjectInfo, Request, Response,
};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Every Connector this Machine knows, each with its default and what a
    /// Task in `scope` gets, and what `scope` itself says about them.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, as it
    /// does a Project, Automation or Task it doesn't know.
    pub async fn connectors(&self, scope: ConnectorScope) -> Result<ConnectorsReport, ClientError> {
        match self.request(Request::Connectors { scope }).await? {
            Response::Connectors { report } => Ok(*report),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes `changes` to what `scope` says about Connectors, in order,
    /// after forgetting what it said before when `replace` is set. A Task's
    /// `claude` starts again with the change at its next message; the
    /// defaults, a Project or an Automation reach each Task the next time
    /// its `claude` starts.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// name that can't be a Connector's fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest),
    /// and a Project, Automation or Task it doesn't know with the kind
    /// that names it.
    pub async fn set_connectors(
        &self,
        scope: ConnectorScope,
        replace: bool,
        changes: Vec<ConnectorChangeSpec>,
    ) -> Result<(), ClientError> {
        match self
            .request(Request::SetConnectors(ConnectorChanges {
                scope,
                replace,
                changes,
            }))
            .await?
        {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes `task` the Bridge Task, which receives the messages
    /// Ensemblr's agents send Concierge, or sets none (ADR 0124). The
    /// defaults' report says which it is.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// Task it doesn't know fails with
    /// [`FailureKind::UnknownTask`](concierge_protocol::FailureKind::UnknownTask),
    /// an archived one with
    /// [`FailureKind::Archived`](concierge_protocol::FailureKind::Archived).
    pub async fn set_ensemblr_task(&self, task: Option<TaskId>) -> Result<(), ClientError> {
        match self.request(Request::SetEnsemblrTask { task }).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Links every Task in `project` to `projects`, instead of what it
    /// linked before; none unlinks them all. See
    /// [`EnsemblrLinks`] for what a link may hold.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// Project it doesn't know fails with
    /// [`FailureKind::UnknownProject`](concierge_protocol::FailureKind::UnknownProject),
    /// a link it can't keep with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn set_project_ensemblr_projects(
        &self,
        project: ProjectId,
        projects: Vec<EnsemblrProjectInfo>,
    ) -> Result<(), ClientError> {
        let owner = EnsemblrLinkOwner::Project { id: project };
        self.set_ensemblr_projects(owner, projects).await
    }

    /// Links `task` itself to `projects`, instead of what it linked before.
    /// Its Project's links stay; it reaches both.
    ///
    /// # Errors
    ///
    /// As [`Client::set_project_ensemblr_projects`], with
    /// [`FailureKind::UnknownTask`](concierge_protocol::FailureKind::UnknownTask)
    /// for a Task the daemon doesn't know.
    pub async fn set_task_ensemblr_projects(
        &self,
        task: TaskId,
        projects: Vec<EnsemblrProjectInfo>,
    ) -> Result<(), ClientError> {
        let owner = EnsemblrLinkOwner::Task { id: task };
        self.set_ensemblr_projects(owner, projects).await
    }

    async fn set_ensemblr_projects(
        &self,
        owner: EnsemblrLinkOwner,
        projects: Vec<EnsemblrProjectInfo>,
    ) -> Result<(), ClientError> {
        let links = EnsemblrLinks { owner, projects };
        match self.request(Request::SetEnsemblrProjects(links)).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The Projects Ensemblr has on this Machine, to link from.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: while
    /// the Bridge isn't running, or Ensemblr refuses, with
    /// [`FailureKind::EnsemblrUnavailable`](concierge_protocol::FailureKind::EnsemblrUnavailable),
    /// whose message says why.
    pub async fn ensemblr_projects(&self) -> Result<Vec<EnsemblrProjectInfo>, ClientError> {
        match self.request(Request::ListEnsemblrProjects).await? {
            Response::EnsemblrProjects { projects } => Ok(projects),
            _ => Err(ClientError::Unexpected),
        }
    }
}
