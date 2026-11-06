//! The pictures in Tasks' answers (ADR 0132): what a reference shows as,
//! *Load image*, and *Load images from the web*. The client fetches
//! nothing itself; the daemon hands it files.

use concierge_core::TaskId;
use concierge_protocol::{Media, MediaRequest, MediaSettings, Request, Response};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// What `reference`, as an answer of `task` wrote it, shows as: a path
    /// or a web address in an image, or, with `link`, a link alone on its
    /// line. A remote picture is fetched first, so this can take seconds.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or doesn't know
    /// the Task. A reference that can't show is a [`Media::Blocked`].
    pub async fn resolve_media(
        &self,
        task: TaskId,
        reference: String,
        link: bool,
    ) -> Result<Media, ClientError> {
        self.media(MediaRequest::Resolve {
            task,
            reference,
            link,
        })
        .await
    }

    /// What the picture the tool call `call` of `task` read shows as: the
    /// image its result returned, or the file at `path` it read.
    ///
    /// # Errors
    ///
    /// As [`Client::resolve_media`].
    pub async fn read_image(
        &self,
        task: TaskId,
        call: String,
        path: String,
    ) -> Result<Media, ClientError> {
        self.media(MediaRequest::ReadImage { task, call, path })
            .await
    }

    /// Fetches the picture at `url` once, whatever *Load images from the
    /// web* says: the user pressed *Load image*.
    ///
    /// # Errors
    ///
    /// As [`Client::resolve_media`], and refused while Computer use runs.
    pub async fn load_media_once(&self, task: TaskId, url: String) -> Result<Media, ClientError> {
        self.media(MediaRequest::LoadOnce { task, url }).await
    }

    /// Whether the daemon loads pictures from the web.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn media_settings(&self) -> Result<MediaSettings, ClientError> {
        self.media_settings_request(MediaRequest::Settings).await
    }

    /// Changes whether the daemon loads pictures from the web, and answers
    /// with the settings now.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: it
    /// won't turn loading on while Computer use runs.
    pub async fn set_media_settings(
        &self,
        settings: MediaSettings,
    ) -> Result<MediaSettings, ClientError> {
        self.media_settings_request(MediaRequest::SetSettings(settings))
            .await
    }

    async fn media(&self, request: MediaRequest) -> Result<Media, ClientError> {
        match self.request(Request::Media(request)).await? {
            Response::Media { media } => Ok(media),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn media_settings_request(
        &self,
        request: MediaRequest,
    ) -> Result<MediaSettings, ClientError> {
        match self.request(Request::Media(request)).await? {
            Response::MediaSettings { settings } => Ok(settings),
            _ => Err(ClientError::Unexpected),
        }
    }
}
