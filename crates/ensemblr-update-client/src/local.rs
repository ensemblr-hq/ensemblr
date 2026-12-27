//! The local daemon's end of the update controls, written once for both
//! apps: their client types differ only in the crate they come from.

/// Writes `Local`, the [`UpdateEndpoint`](crate::UpdateEndpoint) over the
/// local daemon's `$client` crate: a tuple of that client and a cell for the
/// one connection the update session keeps. The module that expands it
/// defines `update_error`, which turns the client's error into a
/// [`RequestFailure`](crate::RequestFailure) in the app's words.
#[macro_export]
macro_rules! local_endpoint {
    ($client:ident) => {
        /// A desktop update endpoint always built from this Machine's client.
        #[derive(Clone)]
        pub(crate) struct Local(
            $client::Client,
            ::std::sync::Arc<$crate::__private::OnceCell<$client::Client>>,
        );

        impl Local {
            /// Returns this desktop update session's pinned connection.
            async fn client(&self) -> Result<&$client::Client, $crate::RequestFailure> {
                self.1
                    .get_or_try_init(|| self.0.pin_update_connection())
                    .await
                    .map_err(|error| update_error(&error))
            }
        }

        struct LocalFeed($client::UpdateFeed);

        impl $crate::UpdateSubscription for LocalFeed {
            /// Returns the initial local update snapshot.
            fn snapshot(&self) -> &$client::UpdateSnapshot {
                self.0.snapshot()
            }

            /// Waits for the local daemon's next snapshot.
            async fn next(&mut self) -> Result<$client::UpdateSnapshot, $crate::RequestFailure> {
                self.0.next().await.map_err(|error| update_error(&error))
            }
        }

        impl $crate::UpdateEndpoint for Local {
            /// Opens the local daemon's update feed.
            async fn subscribe(
                &self,
            ) -> Result<impl $crate::UpdateSubscription, $crate::RequestFailure> {
                self.client()
                    .await?
                    .subscribe_updates()
                    .await
                    .map(LocalFeed)
                    .map_err(|error| update_error(&error))
            }

            /// Asks the local daemon to install updates by itself when `enabled`.
            ///
            /// # Errors
            ///
            /// Why the daemon couldn't be reached or refused.
            async fn set_automatic(&self, enabled: bool) -> Result<(), $crate::RequestFailure> {
                self.client()
                    .await?
                    .set_automatic_updates(enabled)
                    .await
                    .map_err(|error| update_error(&error))
            }

            /// Asks the local daemon to check now and returns the snapshot it left.
            async fn check(&self) -> Result<$client::UpdateSnapshot, $crate::RequestFailure> {
                self.client()
                    .await?
                    .check_updates()
                    .await
                    .map_err(|error| update_error(&error))
            }

            /// Asks the local daemon to install `version`, the one shown, if
            /// that interrupts at most `approved` running work items, the
            /// count the user agreed to. Returns what the daemon did with it.
            ///
            /// # Errors
            ///
            /// Why the daemon couldn't be reached or refused.
            async fn restart(
                &self,
                version: String,
                approved: u32,
            ) -> Result<$client::UpdateRestart, $crate::RequestFailure> {
                self.client()
                    .await?
                    .restart_update(version, approved)
                    .await
                    .map_err(|error| update_error(&error))
            }

            /// Asks the local daemon to record the shown version for its next start.
            async fn defer(
                &self,
                version: String,
            ) -> Result<$client::UpdateRestart, $crate::RequestFailure> {
                self.client()
                    .await?
                    .defer_update(version)
                    .await
                    .map_err(|error| update_error(&error))
            }
        }
    };
}
