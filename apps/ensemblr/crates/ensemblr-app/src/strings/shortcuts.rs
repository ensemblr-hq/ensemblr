//! The shortcut reference's words: its scopes and its one line (phase 15,
//! Builder B), the keys that come from no table, and each key's cap as
//! macOS or Linux names it. The words are in the catalogue's `shortcuts.ftl`;
//! the keycaps (`Ctrl`, `Esc`, `⌘`) stay as the keys carry them.

use ensemblr_lang::Msg;

use crate::model::shortcuts::Scope;
use crate::strings::{msg, tr};

/// The reference's title.
pub(crate) const TITLE: Msg = msg("shortcuts-title");

/// Its one line.
pub(crate) const READ_ONLY: Msg = msg("shortcuts-read-only");

/// Its filter's placeholder.
pub(crate) const FILTER: Msg = msg("shortcuts-filter");

/// When the filter leaves nothing.
pub(crate) const NOTHING: Msg = msg("shortcuts-nothing");

/// A scope's heading.
pub(crate) fn scope(scope: Scope) -> &'static str {
    match scope {
        Scope::Global => tr("shortcuts-scope-global"),
        Scope::Menus => tr("shortcuts-scope-menus"),
        Scope::Workspace => tr("shortcuts-scope-workspace"),
        Scope::Composer => tr("shortcuts-scope-composer"),
        Scope::Board => tr("shortcuts-scope-board"),
        Scope::Dialogs => tr("shortcuts-scope-dialogs"),
        Scope::Autocomplete => tr("shortcuts-scope-autocomplete"),
        Scope::Pickers => tr("shortcuts-scope-pickers"),
    }
}

/// The keys no command table holds, as `(scope, what it does, chord)`:
/// what menus, dialogs, autocomplete and pickers answer themselves.
pub(crate) const BUILT_IN: [(Scope, Msg, &str); 14] = [
    (
        Scope::Menus,
        msg("shortcuts-built-in-menus-move-through-the-items"),
        "up",
    ),
    (
        Scope::Menus,
        msg("shortcuts-built-in-menus-open-a-submenu"),
        "right",
    ),
    (
        Scope::Menus,
        msg("shortcuts-built-in-menus-pick-the-item"),
        "enter",
    ),
    (
        Scope::Menus,
        msg("shortcuts-built-in-menus-close-the-menu"),
        "escape",
    ),
    (
        Scope::Dialogs,
        msg("shortcuts-built-in-dialogs-confirm"),
        "enter",
    ),
    (
        Scope::Dialogs,
        msg("shortcuts-built-in-dialogs-cancel"),
        "escape",
    ),
    (
        Scope::Dialogs,
        msg("shortcuts-built-in-dialogs-next-field"),
        "tab",
    ),
    (
        Scope::Autocomplete,
        msg("shortcuts-built-in-autocomplete-move-through-the-suggestions"),
        "up",
    ),
    (
        Scope::Autocomplete,
        msg("shortcuts-built-in-autocomplete-take-the-suggestion"),
        "tab",
    ),
    (
        Scope::Autocomplete,
        msg("shortcuts-built-in-autocomplete-close-the-suggestions"),
        "escape",
    ),
    (
        Scope::Pickers,
        msg("shortcuts-built-in-pickers-move-through-the-list"),
        "down",
    ),
    (
        Scope::Pickers,
        msg("shortcuts-built-in-pickers-open-what-is-selected"),
        "enter",
    ),
    (
        Scope::Pickers,
        msg("shortcuts-built-in-pickers-pick-an-open-in-target-by-its-number"),
        "1",
    ),
    (
        Scope::Pickers,
        msg("shortcuts-built-in-pickers-close-the-picker"),
        "escape",
    ),
];

/// `chord`, a GPUI keystroke such as `alt-secondary-down`, as keycaps:
/// `⌥ ⌘ ↓` on macOS, `Ctrl Alt Down` on Linux, the modifiers in the order
/// each platform writes them.
pub(crate) fn caps(chord: &str, mac: bool) -> Vec<String> {
    let mut parts: Vec<&str> = chord.split('-').collect();
    let key = parts.pop().unwrap_or_default();
    // `secondary` is ⌘ on macOS and Ctrl on Linux, in that key's place.
    let held: Vec<&str> = parts
        .into_iter()
        .map(|modifier| match modifier {
            "secondary" if mac => "cmd",
            "secondary" => "ctrl",
            modifier => modifier,
        })
        .collect();
    ["ctrl", "alt", "shift", "cmd"]
        .iter()
        .filter(|modifier| held.contains(modifier))
        .map(|modifier| modifier_cap(modifier, mac).to_owned())
        .chain(std::iter::once(key_cap(key, mac)))
        .collect()
}

const fn modifier_cap(modifier: &str, mac: bool) -> &'static str {
    match (modifier.as_bytes(), mac) {
        (b"ctrl", true) => "\u{2303}",
        (b"alt", true) => "\u{2325}",
        (b"shift", true) => "\u{21e7}",
        (b"cmd", true) => "\u{2318}",
        (b"ctrl", false) => "Ctrl",
        (b"alt", false) => "Alt",
        (b"shift", false) => "Shift",
        _ => "Super",
    }
}

/// The keys with a name of their own: the key, its cap on the Mac, its
/// cap on Linux.
const NAMED: [(&str, &str, &str); 13] = [
    ("up", "\u{2191}", "Up"),
    ("down", "\u{2193}", "Down"),
    ("left", "\u{2190}", "Left"),
    ("right", "\u{2192}", "Right"),
    ("enter", "\u{21a9}", "Enter"),
    // The Mac's ⎋ reads as a rotate arrow on a cap: Esc, as on the key.
    ("escape", "Esc", "Esc"),
    ("tab", "\u{21e5}", "Tab"),
    ("backspace", "\u{232b}", "Backspace"),
    ("pageup", "PgUp", "PgUp"),
    ("pagedown", "PgDn", "PgDn"),
    ("space", "Space", "Space"),
    ("end", "End", "End"),
    ("home", "Home", "Home"),
];

fn key_cap(key: &str, mac: bool) -> String {
    NAMED.iter().find(|(name, ..)| *name == key).map_or_else(
        || key.to_uppercase(),
        |(_, on_mac, on_linux)| (if mac { *on_mac } else { *on_linux }).to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::caps;

    #[test]
    fn a_chord_is_its_platforms_caps() {
        assert_eq!(caps("alt-secondary-down", true), ["⌥", "⌘", "↓"]);
        assert_eq!(caps("alt-secondary-down", false), ["Ctrl", "Alt", "Down"]);
        assert_eq!(caps("secondary-shift-w", false), ["Ctrl", "Shift", "W"]);
        assert_eq!(caps("f6", true), ["F6"]);
        assert_eq!(caps("secondary-/", true), ["⌘", "/"]);
        assert_eq!(caps("escape", true), ["Esc"]);
    }
}
