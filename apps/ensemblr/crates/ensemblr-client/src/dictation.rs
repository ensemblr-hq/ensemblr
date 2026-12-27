//! [`Client`]'s dictation (ADR 0142, 0288): the app records, the daemon
//! keeps the speech models and transcribes.

use ensemblr_protocol::{
    DictationRequest, DictationStatus, Request, Response, SpeechModelId, encode_audio,
};

use crate::client::Client;
use crate::error::ClientError;

impl Client {
    /// Where dictation stands on this Machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn dictation_status(&self) -> Result<DictationStatus, ClientError> {
        self.dictation(DictationRequest::Status).await
    }

    /// Starts downloading `model`, or resumes it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn download_speech_model(
        &self,
        model: SpeechModelId,
    ) -> Result<DictationStatus, ClientError> {
        self.dictation(DictationRequest::Download { model }).await
    }

    /// Stops `model`'s download, keeping what arrived.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn cancel_speech_model_download(
        &self,
        model: SpeechModelId,
    ) -> Result<DictationStatus, ClientError> {
        self.dictation(DictationRequest::CancelDownload { model })
            .await
    }

    /// Deletes `model` from this Machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn remove_speech_model(
        &self,
        model: SpeechModelId,
    ) -> Result<DictationStatus, ClientError> {
        self.dictation(DictationRequest::Remove { model }).await
    }

    /// Asks the daemon to load the speech model while the user speaks, and
    /// returns once it has taken the request.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached.
    pub async fn prepare_dictation(&self) -> Result<(), ClientError> {
        self.done(Request::Dictation(DictationRequest::Prepare))
            .await
    }

    /// What `samples`, mono at 16 kHz, say.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] carrying `Failure::Dictation` when the recording
    /// held no words or couldn't be transcribed.
    pub async fn transcribe(&self, samples: &[f32]) -> Result<String, ClientError> {
        let audio = encode_audio(samples);
        match self
            .request(Request::Dictation(DictationRequest::Transcribe { audio }))
            .await?
        {
            Response::Transcribed { text } => Ok(text),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sends `request` and returns the status the daemon answers with.
    async fn dictation(&self, request: DictationRequest) -> Result<DictationStatus, ClientError> {
        match self.request(Request::Dictation(request)).await? {
            Response::Dictation { status } => Ok(status),
            _ => Err(ClientError::Unexpected),
        }
    }
}
