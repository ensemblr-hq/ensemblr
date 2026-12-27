//! Which speech model the user picked for dictation (ADR 0288), kept in
//! `$XDG_CONFIG_HOME/concierge/dictation.json`, or under `~/.config`. It is
//! the UI's own setting: dictation runs in the app and the daemon never
//! reads it. A missing or unreadable file is the default model.

use std::env;
use std::ffi::OsString;
use std::io;

use ensemblr_base::SpeechModelId;
use serde_json::{Map, Value};

use crate::saved_file::SavedFile;

/// The file, under the XDG config directory.
const FILE: &str = "concierge/dictation.json";

/// The key the choice is kept under.
const KEY: &str = "model";

/// The file the choice is kept in.
#[derive(Debug)]
pub(crate) struct ChoiceFile(SavedFile);

impl ChoiceFile {
    /// Returns the file this process's environment names, or `None` when
    /// neither `XDG_CONFIG_HOME` nor `HOME` holds an absolute path.
    pub(crate) fn from_env() -> Option<Self> {
        Self::from_vars(env::var_os("HOME"), env::var_os("XDG_CONFIG_HOME"))
    }

    /// Returns the file under `config` when it holds an absolute path,
    /// otherwise under `.config` in `home`; `None` when neither does.
    fn from_vars(home: Option<OsString>, config: Option<OsString>) -> Option<Self> {
        SavedFile::under_xdg(home, config, ".config", FILE).map(Self)
    }

    /// Returns the file at `path`.
    #[cfg(test)]
    pub(crate) fn at(path: std::path::PathBuf) -> Self {
        Self(SavedFile::at(path))
    }

    /// Returns the model the file names. A file that is missing, can't be
    /// read or names no model this build knows gives the default.
    pub(crate) fn load(&self) -> SpeechModelId {
        match self.0.read() {
            Ok(text) => text
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .and_then(|saved| {
                    saved
                        .get(KEY)
                        .and_then(Value::as_str)
                        .and_then(SpeechModelId::from_word)
                })
                .unwrap_or_default(),
            Err(error) => {
                tracing::warn!(path = %self.0.path().display(), %error, "can't read the speech model setting");
                SpeechModelId::default()
            }
        }
    }

    /// Writes `model`, the user's `change`th change, unless a later one is
    /// already written.
    ///
    /// # Errors
    ///
    /// When the file can't be written.
    pub(crate) fn save(&self, change: u64, model: SpeechModelId) -> io::Result<()> {
        let mut saved = Map::new();
        saved.insert(KEY.to_owned(), Value::from(model.word()));
        self.0.write(change, &Value::Object(saved).to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;

    use ensemblr_base::SpeechModelId;

    use super::ChoiceFile;

    #[test]
    fn the_file_lives_with_the_users_config() {
        let file = ChoiceFile::from_vars(Some(OsString::from("/home/ada")), None).unwrap();
        assert_eq!(
            file.0.path(),
            std::path::Path::new("/home/ada/.config/concierge/dictation.json")
        );
        assert!(ChoiceFile::from_vars(None, None).is_none());
    }

    #[test]
    fn every_model_survives_a_save_and_a_load() {
        let directory = tempfile::tempdir().unwrap();
        let file = ChoiceFile::at(directory.path().join("dictation.json"));
        for (change, model) in (1..).zip(SpeechModelId::ALL) {
            file.save(change, model).unwrap();
            assert_eq!(file.load(), model);
        }
    }

    #[test]
    fn a_missing_or_unknown_choice_is_the_default_model() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("dictation.json");
        let file = ChoiceFile::at(path.clone());
        assert_eq!(file.load(), SpeechModelId::default());
        for text in [
            "",
            "not json",
            "[]",
            "{\"model\": 7}",
            "{\"model\": \"base.en\"}",
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(file.load(), SpeechModelId::default(), "{text:?}");
        }
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(file.load(), SpeechModelId::default());
    }
}
