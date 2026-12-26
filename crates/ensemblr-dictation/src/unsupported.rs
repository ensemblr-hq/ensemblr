//! Everywhere but Linux and macOS: the same API, and every call that would
//! record, download or transcribe reports [`DictationError::Unsupported`].

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::{DictationError, Model};

pub(crate) fn check_support() -> Result<(), DictationError> {
    Err(DictationError::Unsupported)
}

pub(crate) fn download(
    _model: &Model,
    _path: &Path,
    _progress: &mut dyn FnMut(u64, u64) -> ControlFlow<()>,
) -> Result<(), DictationError> {
    Err(DictationError::Unsupported)
}

#[derive(Debug)]
pub(crate) struct Transcriber;

impl Transcriber {
    pub(crate) fn new(_path: PathBuf, _sha256: &'static str) -> Self {
        Self
    }

    #[expect(clippy::unused_self, reason = "the same API as on Linux")]
    pub(crate) fn load(&self) -> Result<(), DictationError> {
        Err(DictationError::Unsupported)
    }

    #[expect(clippy::unused_self, reason = "the same API as on Linux")]
    pub(crate) fn unload(&self) {}

    #[expect(clippy::unused_self, reason = "the same API as on Linux")]
    pub(crate) fn transcribe(&self, _audio: &[f32]) -> Result<String, DictationError> {
        Err(DictationError::Unsupported)
    }
}

/// A capture can't exist here: [`Capture::start`] always refuses.
#[derive(Debug)]
pub(crate) enum Capture {}

impl Capture {
    pub(crate) fn start(_app: &'static str, _limit: Duration) -> Result<Self, DictationError> {
        Err(DictationError::Unsupported)
    }

    pub(crate) fn level(&self) -> f32 {
        match *self {}
    }

    pub(crate) fn elapsed(&self) -> Duration {
        match *self {}
    }

    pub(crate) fn reached_limit(&self) -> bool {
        match *self {}
    }

    pub(crate) fn finish(self) -> Result<Vec<f32>, DictationError> {
        match self {}
    }
}
