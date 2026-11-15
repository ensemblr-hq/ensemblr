//! The Fleet through a [`Client`] (ADR 0190, 0195): one method for each
//! [`FleetRequest`], and the steps that span two Environments. Daemons never
//! talk to each other for the user (ADR 0189), so "Add to my Fleet" is the
//! app's, with a client for each side.

use ensemblr_protocol::{
    FleetList, FleetMember, FleetRequest, FleetResponse, FleetView, ListenSetting, MachineKey,
    Request, Response,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    async fn fleet_answer(&self, request: FleetRequest) -> Result<FleetResponse, ClientError> {
        match self.request(Request::Fleet(request)).await? {
            Response::Fleet(answer) => Ok(answer),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn fleet_view_of(&self, request: FleetRequest) -> Result<FleetView, ClientError> {
        match self.fleet_answer(request).await? {
            FleetResponse::View(view) => Ok(view),
            FleetResponse::Joined(_) => Err(ClientError::Unexpected),
        }
    }

    /// This Environment's view of its Fleet: its own entry, the list, where
    /// it listens and the setting.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn fleet_view(&self) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::View).await
    }

    /// Makes this Machine's key if it has none, adds its entry and starts
    /// listening; answers its own entry. Joining twice changes nothing.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `keyring`, for one).
    pub async fn fleet_join(&self) -> Result<FleetMember, ClientError> {
        match self.fleet_answer(FleetRequest::Join).await? {
            FleetResponse::Joined(member) => Ok(member),
            FleetResponse::View(_) => Err(ClientError::Unexpected),
        }
    }

    /// Merges `list` into this Environment's; the daemon passes the result
    /// on when it changed and answers it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `not_joined`, for one).
    pub async fn fleet_merge(&self, list: FleetList) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::Merge { list }).await
    }

    /// Removes `key` from this Environment's Fleet. Removing its own key is
    /// leaving.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `unknown_member`, for one).
    pub async fn fleet_remove(&self, key: MachineKey) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::Remove { key }).await
    }

    /// Sets where this Environment listens.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn fleet_set_listen(&self, setting: ListenSetting) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::SetListen { setting })
            .await
    }

    /// Sets this Environment's own hand-added hostnames.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses
    /// (`fleet` with `bad_hostname`, for one).
    pub async fn fleet_set_hostnames(
        &self,
        hostnames: Vec<String>,
    ) -> Result<FleetView, ClientError> {
        self.fleet_view_of(FleetRequest::SetHostnames { hostnames })
            .await
    }
}

/// "Add to my Fleet": both Environments join, and each merges the other's
/// list. Answers `other`'s entry.
///
/// Stub until part D4.
///
/// # Errors
///
/// A [`ClientError`] when either Environment can't be reached or refuses.
#[expect(
    clippy::unused_async,
    reason = "part D4 writes the body, which awaits both clients"
)]
pub async fn join(_own: &Client, _other: &Client) -> Result<FleetMember, ClientError> {
    Err(ClientError::Unexpected)
}

/// What an app does on each connection to a joined Environment: merge both
/// ways. Answers the merged list.
///
/// Stub until part D4.
///
/// # Errors
///
/// A [`ClientError`] when either Environment can't be reached or refuses.
#[expect(
    clippy::unused_async,
    reason = "part D4 writes the body, which awaits both clients"
)]
pub async fn compare(_own: &Client, _other: &Client) -> Result<FleetList, ClientError> {
    Err(ClientError::Unexpected)
}

/// Removes `key` on every client given: the first success is enough, the
/// rest hurry it along. Answers the list after the removal.
///
/// Stub until part D4.
///
/// # Errors
///
/// The last [`ClientError`] when every client fails.
#[expect(
    clippy::unused_async,
    reason = "part D4 writes the body, which awaits the clients"
)]
pub async fn remove(_clients: &[&Client], _key: MachineKey) -> Result<FleetList, ClientError> {
    Err(ClientError::Unexpected)
}
