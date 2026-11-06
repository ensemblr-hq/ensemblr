//! [`Client`]'s questions about the pictures in a Session's answers (ADR
//! 0132): the daemon reads and fetches; the app only draws what it hands
//! back.

use ensemblr_core::SessionId;
use ensemblr_protocol::{Media, MediaRequest, Request, Response};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// What `reference`, in an answer of `session`, shows as; `link` when
    /// it is a link alone on its line.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn resolve_media(
        &self,
        session: SessionId,
        reference: String,
        link: bool,
    ) -> Result<Media, ClientError> {
        self.media(MediaRequest::Resolve {
            session,
            reference,
            link,
        })
        .await
    }

    /// Fetches the picture at `url` once: the user pressed *Load image*.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn load_media_once(
        &self,
        session: SessionId,
        url: String,
    ) -> Result<Media, ClientError> {
        self.media(MediaRequest::LoadOnce { session, url }).await
    }

    async fn media(&self, request: MediaRequest) -> Result<Media, ClientError> {
        match self.request(Request::Media(request)).await? {
            Response::Media { media } => Ok(media),
            _ => Err(ClientError::Unexpected),
        }
    }
}
