//! The language the UI is in (ADR 0212): the user's choice among "Match
//! system" and every language the UI ships in, kept in
//! `$XDG_CONFIG_HOME/concierge/language.json`, or under `~/.config`. It is
//! the UI's own setting: no Task depends on it and the daemon never reads
//! it. A missing or unreadable file is "Match system".
//!
//! The choice is put on screen before the first window, menu bar or tray
//! icon, and picking another in Settings applies at once: the words
//! outside windows (the menu bar, the tray's menu) are built again and the
//! windows redraw.

use std::env;
use std::ffi::OsString;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_lang::{Choice, Language};
use gpui::{App, Global};
use serde_json::{Map, Value};
use tokio::sync::Notify;

use crate::saved_file::SavedFile;

/// The file, under the XDG config directory.
const FILE: &str = "concierge/language.json";

/// The key the choice is kept under.
const KEY: &str = "language";

/// Wakes the tray's task when the language on screen changed, so it builds
/// the icon's menu again.
static CHANGED: Notify = Notify::const_new();

/// The file the choice is kept in.
#[derive(Debug)]
pub(crate) struct LanguageFile(SavedFile);

impl LanguageFile {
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

    /// Where the file is.
    #[cfg(test)]
    pub(crate) fn path(&self) -> &std::path::Path {
        self.0.path()
    }

    /// The choice the file holds. A file that is missing, can't be read or
    /// holds anything else is [`Choice::System`].
    pub(crate) fn load(&self) -> Choice {
        let text = match self.0.read() {
            Ok(Some(text)) => text,
            Ok(None) => return Choice::System,
            Err(error) => {
                tracing::warn!(path = %self.0.path().display(), %error, "can't read the language setting");
                return Choice::System;
            }
        };
        choice_from_json(&text)
    }

    /// Writes `choice`, the user's `change`th change, unless a later one is
    /// already written. The new file replaces the old one whole, so a crash
    /// leaves one or the other.
    pub(crate) fn save(&self, change: u64, choice: Choice) -> io::Result<()> {
        self.0.write(change, &choice_to_json(choice))
    }
}

/// The JSON a file keeps `choice` as.
fn choice_to_json(choice: Choice) -> String {
    let mut saved = Map::new();
    saved.insert(KEY.to_owned(), Value::from(choice.setting()));
    Value::Object(saved).to_string()
}

/// The choice `text` holds; [`Choice::System`] for anything that isn't a
/// JSON object with a language or `system` under the key.
fn choice_from_json(text: &str) -> Choice {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|saved| {
            saved
                .get(KEY)
                .and_then(Value::as_str)
                .map(Choice::from_setting)
        })
        .unwrap_or_default()
}

/// The user's choice while the app runs, and the file it is kept in.
struct Setting {
    file: Option<LanguageFile>,
    choice: Choice,
    change: AtomicU64,
}

impl Global for Setting {}

/// Puts the saved choice on screen. Call it before the first window, the
/// menu bar and the tray icon.
pub(crate) fn start(cx: &mut App) {
    let file = LanguageFile::from_env();
    let choice = if let Some(file) = &file {
        file.load()
    } else {
        tracing::warn!(
            "neither XDG_CONFIG_HOME nor HOME is set; the language choice won't be kept"
        );
        Choice::System
    };
    ensemblr_lang::set(choice.resolve(ensemblr_lang::system()));
    cx.set_global(Setting {
        file,
        choice,
        change: AtomicU64::new(0),
    });
}

/// The user's choice now; "Match system" before [`start`] ran.
pub(crate) fn choice(cx: &App) -> Choice {
    cx.try_global::<Setting>()
        .map_or(Choice::System, |setting| setting.choice)
}

/// Saves `choice` and puts it on screen: the words outside windows are
/// built again, then every window redraws.
pub(crate) fn pick(choice: Choice, cx: &mut App) {
    let Some(setting) = cx.try_global::<Setting>() else {
        return;
    };
    if setting.choice == choice {
        return;
    }
    let change = setting.change.fetch_add(1, Ordering::Relaxed) + 1;
    if let Some(file) = &setting.file
        && let Err(error) = file.save(change, choice)
    {
        tracing::warn!(%error, "can't keep the language choice");
    }
    cx.global_mut::<Setting>().choice = choice;
    show(choice, cx);
}

/// Puts the language `choice` names on screen.
fn show(choice: Choice, cx: &mut App) {
    let language = choice.resolve(ensemblr_lang::system());
    if ensemblr_lang::set(language) {
        ensemblr_ui::language::changed(cx);
        rebuild_outside_windows(cx);
    }
    cx.refresh_windows();
}

/// Builds again what Concierge made with words outside its windows: the
/// menu bar on macOS and the tray icon's menu.
fn rebuild_outside_windows(cx: &App) {
    #[cfg(target_os = "macos")]
    crate::menus::set(cx);
    #[cfg(not(target_os = "macos"))]
    let _ = cx;
    CHANGED.notify_one();
}

/// Resolves once the language on screen changed since the last time it was
/// asked, so the tray's task builds the icon's menu again.
pub(crate) async fn changed() {
    CHANGED.notified().await;
}

/// What a picker for the language offers, in order: "Match system", then
/// every language by its own name.
pub(crate) fn offers() -> Vec<(Choice, String)> {
    Choice::all()
        .into_iter()
        .map(|choice| (choice, offer_name(choice)))
        .collect()
}

/// What the picker calls `choice`: a language's endonym, never translated,
/// or the words "Match system".
fn offer_name(choice: Choice) -> String {
    match choice {
        Choice::System => crate::words::tr("settings-language-system").to_owned(),
        Choice::Fixed(language) => Language::endonym(language).to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;
    use std::path::PathBuf;

    use ensemblr_lang::{Choice, Language};

    use super::{LanguageFile, choice_from_json, choice_to_json, offers};

    fn scratch(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("concierge-language-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory.join("language.json")
    }

    #[test]
    fn the_file_lives_with_the_users_config() {
        let file = LanguageFile::from_vars(Some(OsString::from("/home/ada")), None).unwrap();
        assert_eq!(
            file.path(),
            PathBuf::from("/home/ada/.config/concierge/language.json")
        );
        assert!(LanguageFile::from_vars(None, None).is_none());
    }

    #[test]
    fn every_choice_survives_a_save_and_a_load() {
        let file = LanguageFile::at(scratch("round-trip"));
        for (change, choice) in (1..).zip(Choice::all()) {
            file.save(change, choice).unwrap();
            assert_eq!(file.load(), choice);
        }
    }

    #[test]
    fn a_missing_file_matches_the_system() {
        let file = LanguageFile::at(scratch("missing"));
        assert_eq!(file.load(), Choice::System);
    }

    #[test]
    fn a_file_with_garbage_matches_the_system() {
        let path = scratch("garbage");
        let file = LanguageFile::at(path.clone());
        for text in [
            "",
            "not json",
            "[]",
            "{}",
            "{\"language\": 7}",
            "{\"language\": \"klingon\"}",
        ] {
            fs::write(&path, text).unwrap();
            assert_eq!(file.load(), Choice::System, "{text:?}");
        }
    }

    #[test]
    fn a_file_that_cant_be_read_matches_the_system() {
        let path = scratch("directory");
        fs::create_dir_all(&path).unwrap();
        assert_eq!(LanguageFile::at(path).load(), Choice::System);
    }

    #[test]
    fn the_file_holds_the_setting_value() {
        assert_eq!(
            choice_to_json(Choice::Fixed(Language::German)),
            r#"{"language":"de"}"#
        );
        assert_eq!(choice_from_json(r#"{"language":"system"}"#), Choice::System);
    }

    #[test]
    fn the_picker_offers_match_system_then_each_language_by_its_own_name() {
        let offered = offers();
        assert_eq!(offered.len(), Language::ALL.len() + 1);
        assert_eq!(offered[0], (Choice::System, "Match system".to_owned()));
        for (offer, language) in offered[1..].iter().zip(Language::ALL) {
            assert_eq!(offer.0, Choice::Fixed(language));
            assert_eq!(offer.1, language.endonym());
        }
    }
}
