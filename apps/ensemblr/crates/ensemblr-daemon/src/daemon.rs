//! The daemon as a whole: its state, and the socket its clients connect
//! to (phase 4, Builder B).

use std::path::Path;
use std::sync::Arc;

use crate::config::Config;
use crate::shared::{Shared, StartError};

/// A running daemon.
#[derive(Debug)]
pub struct Daemon {
    shared: Arc<Shared>,
}

impl Daemon {
    /// Starts the daemon on `config`: refuses a place that is Ensemblr
    /// 0.2's or Concierge's, opens its state, and listens on its socket.
    ///
    /// # Errors
    ///
    /// [`StartError`].
    #[expect(
        clippy::unused_async,
        clippy::unused_async_trait_impl,
        reason = "step 0 stub; Builder B listens here"
    )]
    pub async fn start(config: Config) -> Result<Self, StartError> {
        Ok(Self {
            shared: Shared::open(config)?,
        })
    }

    /// The socket it listens on.
    #[must_use]
    pub fn socket(&self) -> &Path {
        &self.shared.config.places.socket
    }

    /// Resolves once a client has asked it to stop.
    pub async fn stopped(&self) {
        std::future::pending::<()>().await;
    }

    /// Stops listening, ends every connection, stops what it started, and
    /// removes the socket.
    #[expect(clippy::unused_async, reason = "step 0 stub; Builder B implements it")]
    pub async fn shutdown(self) {
        self.shared.close();
    }
}
