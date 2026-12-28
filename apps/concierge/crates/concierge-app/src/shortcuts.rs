//! Where the in-app shortcuts and the send key are kept between runs:
//! `$XDG_CONFIG_HOME/concierge/shortcuts.json`, or under `~/.config`
//! (ADR 0040). They are the user's settings, not state, so they live with
//! the config, and the daemon never reads them. A missing file is the
//! defaults.

use std::env;
use std::ffi::OsString;
use std::io;
use std::path::Path;

use crate::model::shortcuts::Shortcuts;
use crate::saved_file::SavedFile;

/// The file, under the XDG config directory.
const FILE: &str = "concierge/shortcuts.json";

/// The file the shortcuts are kept in.
#[derive(Debug)]
pub(crate) struct ShortcutsFile(SavedFile);

impl ShortcutsFile {
    /// The file this process's environment names, or `None` when neither
    /// `XDG_CONFIG_HOME` nor `HOME` holds an absolute path.
    pub(crate) fn from_env() -> Option<Self> {
        Self::from_vars(env::var_os("HOME"), env::var_os("XDG_CONFIG_HOME"))
    }

    /// `XDG_CONFIG_HOME` wins when it holds an absolute path, as the
    /// specification says; otherwise `~/.config`.
    fn from_vars(home: Option<OsString>, config: Option<OsString>) -> Option<Self> {
        SavedFile::under_xdg(home, config, ".config", FILE).map(Self)
    }

    /// The file at `path`.
    #[cfg(test)]
    pub(crate) fn at(path: std::path::PathBuf) -> Self {
        Self(SavedFile::at(path))
    }

    pub(crate) fn path(&self) -> &Path {
        self.0.path()
    }

    /// The shortcuts the file holds, or the defaults while there is no
    /// file, with a warning for each part of it that was left out.
    pub(crate) fn load(&self) -> io::Result<(Shortcuts, Vec<String>)> {
        self.0.read()?.map_or_else(
            || Ok((Shortcuts::default(), Vec::new())),
            |text| Shortcuts::from_json(&text).map_err(io::Error::from),
        )
    }

    /// Writes `shortcuts`, the user's `change`th change, unless a later one
    /// is already written. The new file replaces the old one whole, so a
    /// crash leaves one or the other.
    pub(crate) fn save(&self, change: u64, shortcuts: &Shortcuts) -> io::Result<()> {
        self.0.write(change, &shortcuts.to_json())
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;

    use super::ShortcutsFile;
    use crate::model::shortcuts::{Command, Keys, SendKey, Shortcuts};

    #[test]
    fn the_file_lives_with_the_users_config() {
        let file = ShortcutsFile::from_vars(Some(OsString::from("/home/ada")), None).unwrap();
        assert_eq!(
            file.path(),
            PathBuf::from("/home/ada/.config/concierge/shortcuts.json")
        );
        let file = ShortcutsFile::from_vars(
            Some(OsString::from("/home/ada")),
            Some(OsString::from("/etc/ada")),
        )
        .unwrap();
        assert_eq!(
            file.path(),
            PathBuf::from("/etc/ada/concierge/shortcuts.json")
        );
    }

    #[test]
    fn a_missing_file_is_the_defaults() {
        let directory = tempfile::tempdir().unwrap();
        let file = ShortcutsFile::at(directory.path().join("shortcuts.json"));
        let (shortcuts, warnings) = file.load().unwrap();
        assert_eq!(shortcuts, Shortcuts::default());
        assert_eq!(warnings, Vec::<String>::new());
    }

    #[test]
    fn saved_shortcuts_load_in_the_next_run() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("concierge/shortcuts.json");
        let shortcuts = Shortcuts::default()
            .rebind(Command::NewChat, Keys::ctrl("j"))
            .with_send_key(SendKey::CtrlEnter);
        ShortcutsFile::at(path.clone()).save(1, &shortcuts).unwrap();

        assert_eq!(ShortcutsFile::at(path.clone()).load().unwrap().0, shortcuts);
        let beside = std::fs::read_dir(path.parent().unwrap()).unwrap();
        assert_eq!(beside.count(), 1, "no staged file is left");
    }
}
