//! Connectors, as Settings, the Project and Automation editors, a Task's
//! header and `concierge connectors` show and change them (ADR 0056).

use concierge_core::TaskId;
use concierge_protocol::{
    ConnectorChangeSpec, ConnectorChanges, ConnectorScope, ConnectorsReport, Request, Response,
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
}
