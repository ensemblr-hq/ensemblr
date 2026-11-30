//! [`Client`]: every request the daemon answers, as an async method.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use concierge_core::{AccessLevel, ApprovalMode, ProjectId, TaskId};
use concierge_protocol::{OutputInfo, Request, Response, TaskInfo, default_socket_path};

use crate::connection::Connection;
use crate::error::ClientError;

mod access;
mod account;
mod automations;
mod connectors;
mod daemon;
mod filing;
mod history;
mod keys;
mod media;
mod memory;
mod messages;
mod network;
mod placement;
mod projects;
mod published;
mod sharing;
mod storage;

pub use access::DefaultsWithModels;
pub use automations::RunNow;
pub use messages::SendOutcome;

/// How many entries each history request asks for.
const HISTORY_PAGE: u32 = 500;

/// A client of the daemon. Cheap to clone; clones share one connection.
#[derive(Clone)]
pub struct Client {
    inner: Arc<Inner>,
    pinned: Option<Arc<Connection>>,
}

struct Inner {
    socket: PathBuf,
    name: String,
    connection: tokio::sync::Mutex<Option<Arc<Connection>>>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("socket", &self.inner.socket)
            .field("name", &self.inner.name)
            .finish_non_exhaustive()
    }
}

impl Client {
    /// Connects to the daemon at `socket`, introducing this client as
    /// `name` (`concierge-cli 0.1.0`, say) for the daemon's log.
    ///
    /// # Errors
    ///
    /// [`ClientError::Unreachable`] when the daemon isn't running,
    /// [`ClientError::Incompatible`] when it speaks another protocol
    /// version, and [`ClientError::Handshake`] when whatever answers isn't
    /// a Concierge daemon.
    pub async fn connect(
        socket: impl Into<PathBuf>,
        name: impl Into<String>,
    ) -> Result<Self, ClientError> {
        let client = Self {
            pinned: None,
            inner: Arc::new(Inner {
                socket: socket.into(),
                name: name.into(),
                connection: tokio::sync::Mutex::default(),
            }),
        };
        client.connection().await?;
        Ok(client)
    }

    /// Connects to the daemon at its usual socket; see
    /// [`default_socket_path`].
    ///
    /// # Errors
    ///
    /// [`ClientError::NoSocket`] when there's no socket path, and the
    /// errors of [`Client::connect`].
    pub async fn connect_default(name: impl Into<String>) -> Result<Self, ClientError> {
        Self::connect(default_socket_path()?, name).await
    }

    /// The socket this client connects to.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.inner.socket
    }

    /// Every Task, the most recently active first.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_tasks(&self, archived: bool) -> Result<Vec<TaskInfo>, ClientError> {
        match self.request(Request::ListTasks { archived }).await? {
            Response::Tasks { tasks } => Ok(tasks),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Starts a new Task at Full access, in no Project and with no
    /// Folders. Its `claude` starts with the first message.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn create_task(&self, approval_mode: ApprovalMode) -> Result<TaskInfo, ClientError> {
        self.create_task_with(approval_mode, None, Vec::new()).await
    }

    /// Starts a new Task at Full access, in `project` if one is given, with
    /// `folders` attached. [`Client::create_task_at`] picks the Access
    /// level.
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`].
    pub async fn create_task_with(
        &self,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_at(AccessLevel::FullAccess, approval_mode, project, folders)
            .await
    }

    /// The files `task` created or changed, by path: its file list.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn outputs(&self, task: TaskId) -> Result<Vec<OutputInfo>, ClientError> {
        match self.request(Request::Outputs { task }).await? {
            Response::Outputs { outputs } => Ok(outputs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Pins update requests to the same daemon connection as their first snapshot.
    ///
    /// # Errors
    ///
    /// The current connection could not be opened.
    pub async fn pin_update_connection(&self) -> Result<Self, ClientError> {
        Ok(Self {
            inner: self.inner.clone(),
            pinned: Some(self.connection().await?),
        })
    }

    /// Whether closing this connection also ends its update subscription.
    pub(crate) const fn updates_pinned(&self) -> bool {
        self.pinned.is_some()
    }

    /// The open connection, or a new one if it dropped.
    pub(crate) async fn connection(&self) -> Result<Arc<Connection>, ClientError> {
        if let Some(connection) = &self.pinned {
            return Ok(connection.clone());
        }
        let mut slot = self.inner.connection.lock().await;
        if let Some(connection) = slot.as_ref()
            && !connection.is_closed()
        {
            return Ok(Arc::clone(connection));
        }
        let connection = Arc::new(Connection::open(&self.inner.socket, &self.inner.name).await?);
        *slot = Some(Arc::clone(&connection));
        Ok(connection)
    }

    pub(crate) async fn request(&self, request: Request) -> Result<Response, ClientError> {
        self.connection().await?.request(request).await
    }

    pub(crate) async fn done(&self, request: Request) -> Result<(), ClientError> {
        match self.request(request).await? {
            Response::Done => Ok(()),
            _ => Err(ClientError::Unexpected),
        }
    }
}
