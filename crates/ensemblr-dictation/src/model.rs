//! The speech model: which one, where it comes from, where it's kept and
//! whether it's there yet.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// A whisper.cpp model in GGML format, pinned by URL, size and checksum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    /// The file name it's kept under.
    pub file_name: &'static str,
    /// Where it downloads from: a fixed revision, so the bytes never change
    /// under the checksum.
    pub url: &'static str,
    /// Its size in bytes.
    pub size: u64,
    /// Its SHA-256, lowercase hex.
    pub sha256: &'static str,
}

/// The model dictation uses: Whisper base, English only, quantised to 8
/// bits. 78 MiB, within a word error rate or so of the full-precision
/// model at half the size, and fast enough on a laptop CPU to transcribe
/// a minute of speech in a few seconds.
///
/// To change it, take the file's size and its `lfs.oid` (the SHA-256) from
/// <https://huggingface.co/api/models/ggerganov/whisper.cpp/tree/main>, and
/// the repository's current commit from
/// <https://huggingface.co/api/models/ggerganov/whisper.cpp> for the URL.
pub const BASE_EN: Model = Model {
    file_name: "ggml-base.en-q8_0.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/\
          5359861c739e955e79d9a303bcbc70fb988958b1/ggml-base.en-q8_0.bin",
    size: 81_781_811,
    sha256: "a4d4a0768075e13cfd7e19df3ae2dbc4a68d37d36a7dad45e8410c9a34f8c87e",
};

/// Whether the model is on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelState {
    /// Nothing downloaded yet.
    Missing,
    /// A download stopped part way; the next one resumes from here.
    Partial {
        /// Bytes kept so far.
        downloaded: u64,
        /// The model's whole size.
        total: u64,
    },
    /// Downloaded and checked; dictation can start.
    Ready,
}

/// The directory under the user's data directory that holds models.
const MODELS: &str = "concierge/models";

/// `$XDG_DATA_HOME/concierge/models`, or `~/.local/share/concierge/models`,
/// the way the daemon finds its own data directory. `None` when neither
/// variable holds an absolute path.
pub(crate) fn models_directory(
    home: Option<OsString>,
    data_home: Option<OsString>,
) -> Option<PathBuf> {
    let absolute =
        |value: Option<OsString>| value.map(PathBuf::from).filter(|path| path.is_absolute());
    let data =
        absolute(data_home).or_else(|| absolute(home).map(|home| home.join(".local/share")))?;
    Some(data.join(MODELS))
}

/// The file a download of the model at `path` writes to while in progress,
/// beside it.
#[must_use]
pub fn partial_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().map(OsString::from).unwrap_or_default();
    name.push(".part");
    path.with_file_name(name)
}

/// What is on disk at `path` for a model of `size` bytes. A file of the
/// wrong size counts as missing; the download replaces it.
pub(crate) fn state(path: &Path, size: u64) -> ModelState {
    if fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.len() == size) {
        return ModelState::Ready;
    }
    match fs::metadata(partial_path(path)) {
        Ok(meta) if meta.is_file() && meta.len() > 0 => ModelState::Partial {
            downloaded: meta.len().min(size),
            total: size,
        },
        _ => ModelState::Missing,
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{BASE_EN, ModelState, models_directory, partial_path, state};

    #[test]
    fn models_live_under_xdg_data_home_when_it_is_absolute() {
        let directory = models_directory(
            Some(OsString::from("/home/user")),
            Some(OsString::from("/data")),
        );
        assert_eq!(directory, Some(PathBuf::from("/data/concierge/models")));
    }

    #[test]
    fn a_relative_xdg_data_home_falls_back_to_the_home_directory() {
        let directory = models_directory(
            Some(OsString::from("/home/user")),
            Some(OsString::from("relative")),
        );
        assert_eq!(
            directory,
            Some(PathBuf::from("/home/user/.local/share/concierge/models"))
        );
    }

    #[test]
    fn without_any_absolute_directory_there_is_nowhere_to_keep_models() {
        assert_eq!(models_directory(Some(OsString::from("home")), None), None);
        assert_eq!(models_directory(None, None), None);
    }

    #[test]
    fn a_partial_download_sits_beside_the_model() {
        assert_eq!(
            partial_path(Path::new("/m/ggml.bin")),
            PathBuf::from("/m/ggml.bin.part")
        );
    }

    #[test]
    fn the_state_follows_the_files_on_disk() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("model.bin");
        assert_eq!(state(&path, 4), ModelState::Missing);

        fs::write(partial_path(&path), b"ab").unwrap();
        assert_eq!(
            state(&path, 4),
            ModelState::Partial {
                downloaded: 2,
                total: 4
            }
        );

        fs::write(&path, b"abc").unwrap();
        assert!(
            matches!(state(&path, 4), ModelState::Partial { .. }),
            "a model of the wrong size isn't ready"
        );

        fs::write(&path, b"abcd").unwrap();
        assert_eq!(state(&path, 4), ModelState::Ready);
    }

    #[test]
    fn the_pinned_model_names_a_fixed_revision_and_a_full_checksum() {
        assert!(BASE_EN.url.starts_with("https://huggingface.co/"));
        assert!(BASE_EN.url.ends_with(BASE_EN.file_name));
        assert!(!BASE_EN.url.contains("/resolve/main/"));
        assert_eq!(BASE_EN.sha256.len(), 64);
        assert!(
            BASE_EN
                .sha256
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
    }
}
