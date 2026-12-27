//! What dictation does the same on Linux and macOS: the model's download
//! over HTTPS, transcribe.cpp on the CPU, and the audio arithmetic and
//! bookkeeping both captures share.

pub(crate) mod audio;
mod download;
mod http;
pub(crate) mod level;
mod transcribe;

use std::ops::ControlFlow;
use std::path::Path;

pub(crate) use transcribe::Transcriber;

use crate::{DictationError, Model};

/// Whether this processor runs the transcribe.cpp this crate was built with.
///
/// On x86-64, `.cargo/config.toml` builds GGML for AVX2, FMA and F16C
/// rather than for the build machine, so a release runs everywhere those
/// exist. A processor without them would crash on the first transcription
/// with an illegal instruction; this catches it first. Keep the two lists
/// in step.
#[cfg_attr(
    not(target_arch = "x86_64"),
    expect(
        clippy::unnecessary_wraps,
        reason = "only x86-64 builds for an instruction set extension"
    )
)]
pub(crate) fn check_support() -> Result<(), DictationError> {
    #[cfg(target_arch = "x86_64")]
    {
        let supported = std::arch::is_x86_feature_detected!("avx")
            && std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("fma")
            && std::arch::is_x86_feature_detected!("f16c");
        if !supported {
            return Err(DictationError::UnsupportedProcessor);
        }
    }
    Ok(())
}

/// Downloads `model` to `path` from its pinned URL.
pub(crate) fn download(
    model: &Model,
    path: &Path,
    progress: &mut dyn FnMut(u64, u64) -> ControlFlow<()>,
) -> Result<(), DictationError> {
    let expected = download::Expected {
        size: model.size,
        sha256: model.sha256,
    };
    let source = http::Http::new(model.url, model.size);
    download::download(&source, expected, path, progress)
}
