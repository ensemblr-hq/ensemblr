//! The update operations both apps' clients offer (ADR 0220), written once
//! over each app's own protocol.

/// Writes the calling module's update operations: the protocol's update
/// types re-exported, the `UpdateFeed` and the methods of the crate's
/// `Client`.
///
/// `$protocol` is the app's protocol crate. The calling module has the app's
/// `Client` and `ClientError` in scope, and the client's connection sends a
/// restart through `request_restart`.
#[macro_export]
macro_rules! update_operations {
    ($protocol:ident) => {
        use $protocol::{Request, Response, UpdateRequest};

        pub use $protocol::{
            PackageManager, UpdateBlocked, UpdatePolicy, UpdateProgress, UpdateRestart,
            UpdateSnapshot, UpdateState,
        };

        /// A local update feed that reconnects after an unpinned daemon restart.
        pub type UpdateFeed = $crate::WatchFeed<Client>;

        impl $crate::Watch for Client {
            type Snapshot = UpdateSnapshot;
            type Error = ClientError;

            /// Reads the snapshot after `after`, returning connection or response failures.
            async fn watch(
                &self,
                after: Option<&UpdateSnapshot>,
            ) -> Result<UpdateSnapshot, ClientError> {
                self.watch_update(after).await
            }

            /// Retries transient `error` only when this client is not pinned.
            fn retry(&self, error: &ClientError) -> bool {
                !self.updates_pinned() && error.is_transient()
            }
        }

        impl Client {
            /// Opens the update feed and returns the daemon's current snapshot.
            ///
            /// # Errors
            ///
            /// The daemon could not be reached or refused the request.
            pub async fn subscribe_updates(&self) -> Result<UpdateFeed, ClientError> {
                UpdateFeed::open(self.clone()).await
            }

            /// Installs `version` when at most `approved` work items would be interrupted.
            ///
            /// # Errors
            ///
            /// The daemon could not be reached, the request could not be queued,
            /// or the reply was lost or contained a refusal.
            pub async fn restart_update(
                &self,
                version: String,
                approved: u32,
            ) -> Result<UpdateRestart, ClientError> {
                let request = Request::Updates(UpdateRequest::Restart { version, approved });
                match self.connection().await?.request_restart(request).await? {
                    Response::UpdateRestart(disposition) => Ok(disposition),
                    _ => Err(ClientError::Unexpected),
                }
            }

            /// Records `version` for installation at the next daemon start, if idle.
            ///
            /// # Errors
            ///
            /// The daemon could not be reached or refused the request.
            pub async fn defer_update(
                &self,
                version: String,
            ) -> Result<UpdateRestart, ClientError> {
                self.update_disposition(UpdateRequest::Defer { version })
                    .await
            }

            /// Saves `enabled`, the local preference, and applies it
            /// immediately.
            ///
            /// # Errors
            ///
            /// The daemon refused the request or could not save the
            /// preference.
            pub async fn set_automatic_updates(&self, enabled: bool) -> Result<(), ClientError> {
                match self
                    .request(Request::Updates(UpdateRequest::SetAutomatic { enabled }))
                    .await?
                {
                    Response::Done => Ok(()),
                    _ => Err(ClientError::Unexpected),
                }
            }

            /// Asks the daemon to check for updates now and returns the snapshot the
            /// check left.
            ///
            /// # Errors
            ///
            /// The daemon could not be reached or refused the request.
            pub async fn check_updates(&self) -> Result<UpdateSnapshot, ClientError> {
                match self.request(Request::Updates(UpdateRequest::Check)).await? {
                    Response::UpdateSnapshot(snapshot) => Ok(snapshot),
                    _ => Err(ClientError::Unexpected),
                }
            }

            /// Returns the current snapshot or waits for it to differ from `after`.
            async fn watch_update(
                &self,
                after: Option<&UpdateSnapshot>,
            ) -> Result<UpdateSnapshot, ClientError> {
                let request = UpdateRequest::Watch {
                    after: after.cloned().map(Box::new),
                };
                match self.request(Request::Updates(request)).await? {
                    Response::UpdateSnapshot(snapshot) => Ok(snapshot),
                    _ => Err(ClientError::Unexpected),
                }
            }

            /// Sends `request`, an install operation, and returns its
            /// disposition.
            ///
            /// # Errors
            ///
            /// The daemon can't be reached, refuses or answers something else.
            async fn update_disposition(
                &self,
                request: UpdateRequest,
            ) -> Result<UpdateRestart, ClientError> {
                match self.request(Request::Updates(request)).await? {
                    Response::UpdateRestart(disposition) => Ok(disposition),
                    _ => Err(ClientError::Unexpected),
                }
            }
        }
    };
}
