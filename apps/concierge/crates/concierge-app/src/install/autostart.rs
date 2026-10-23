//! The AppImage's login autostart entry, which Settings' General pane turns
//! on and off (ADR 0081). The entry is the choice: with it the app opens at
//! login, without it it doesn't, and nothing else remembers which.
//!
//! Once the AppImage's daemon unit is installed, a missing entry means the
//! user turned it off, in Settings or the way their desktop removes a
//! program from those it starts, so installing doesn't write it back. An
//! entry a desktop switched off in place, with `Hidden=true` or GNOME's
//! `X-GNOME-Autostart-enabled=false`, is off too, and left as it is.

use std::fs;

use super::render::{self, APP};
use super::{AppImage, Dirs, Existing, InstallError, read, write};

/// Whether the AppImage's autostart entry opens the app at login.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Autostart {
    On,
    Off,
    /// Concierge is installed another way, or the autostart folder is
    /// linked from elsewhere, and the AppImage leaves that alone. `on` when
    /// an entry is there and not switched off.
    Elsewhere {
        on: bool,
    },
}

/// Whether the user turned the entry off, so installing leaves it out:
/// the AppImage's unit is `unit_installed` and the entry is gone, or a
/// desktop switched the AppImage's entry off in place.
pub(super) fn kept_off(unit_installed: bool, entry: &Existing) -> bool {
    match entry {
        Existing::Missing => unit_installed,
        Existing::Ours(text) => switched_off(text),
        Existing::Foreign => false,
    }
}

/// Whether the AppImage's entry opens the app at login now.
pub(crate) fn state(dirs: &Dirs) -> Result<Autostart, InstallError> {
    let entry = dirs.autostart(APP.name);
    for path in dirs.paths() {
        if dirs.linked_ancestor(&path).is_some() || read(&path)? == Existing::Foreign {
            let on = fs::read_to_string(&entry).is_ok_and(|text| !switched_off(&text));
            return Ok(Autostart::Elsewhere { on });
        }
    }
    Ok(match read(&entry)? {
        Existing::Ours(text) if !switched_off(&text) => Autostart::On,
        Existing::Ours(_) | Existing::Missing | Existing::Foreign => Autostart::Off,
    })
}

/// Writes the entry for `appimage`, or removes it, and says where that left
/// it. An installation the AppImage leaves alone stays as it is.
pub(crate) fn set(appimage: &AppImage, dirs: &Dirs, on: bool) -> Result<Autostart, InstallError> {
    let path = dirs.autostart(APP.name);
    match (state(dirs)?, on) {
        (Autostart::Off, true) => write(&path, &render::autostart(APP, appimage.target())?)?,
        (Autostart::On, false) => {
            fs::remove_file(&path).map_err(|source| InstallError::File {
                path: path.clone(),
                source,
            })?;
        }
        (Autostart::On, true) | (Autostart::Off, false) | (Autostart::Elsewhere { .. }, _) => {}
    }
    state(dirs)
}

/// Whether a desktop switched the entry off in place: `Hidden=true`, which
/// the autostart specification says makes it ignored, or GNOME's
/// `X-GNOME-Autostart-enabled=false`. Only the `[Desktop Entry]` group
/// counts.
fn switched_off(text: &str) -> bool {
    let mut in_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        if matches!(
            (key.trim(), value.trim()),
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false")
        ) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::switched_off;

    #[test]
    fn a_desktop_switches_an_entry_off_with_hidden_or_gnomes_key() {
        let entry = "[Desktop Entry]\nType=Application\nExec=concierge-app --hidden\n";

        assert!(!switched_off(entry));
        assert!(switched_off(&format!("{entry}Hidden=true\n")));
        assert!(switched_off(&format!(
            "{entry}X-GNOME-Autostart-enabled=false\n"
        )));
        assert!(!switched_off(&format!("{entry}Hidden=false\n")));
        assert!(!switched_off(&format!(
            "{entry}X-GNOME-Autostart-enabled=true\n"
        )));
    }

    #[test]
    fn only_the_desktop_entry_group_switches_it_off() {
        let entry = "[Desktop Entry]\nExec=concierge-app --hidden\n\n\
                     [Desktop Action quick-panel]\nHidden=true\n";

        assert!(!switched_off(entry));
    }
}
