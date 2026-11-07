//! The shortcut reference's words: its scopes and its one line (phase 15,
//! Builder B), the keys that come from no table, and each key's cap as
//! macOS or Linux names it.

use crate::model::shortcuts::Scope;

/// The reference's title.
pub(crate) const TITLE: &str = "Keyboard shortcuts";

/// Its one line.
pub(crate) const READ_ONLY: &str = "Shortcuts can't be changed yet.";

/// Its filter's placeholder.
pub(crate) const FILTER: &str = "Filter shortcuts";

/// When the filter leaves nothing.
pub(crate) const NOTHING: &str = "No shortcut matches.";

/// A scope's heading.
pub(crate) const fn scope(scope: Scope) -> &'static str {
    match scope {
        Scope::Global => "Global",
        Scope::Menus => "Menus",
        Scope::Workspace => "Workspace",
        Scope::Composer => "Composer",
        Scope::Board => "Board",
        Scope::Dialogs => "Dialogs",
        Scope::Autocomplete => "Autocomplete",
        Scope::Pickers => "Pickers",
    }
}

/// The keys no command table holds, as `(scope, what it does, chord)`:
/// what menus, dialogs, autocomplete and pickers answer themselves.
pub(crate) const BUILT_IN: [(Scope, &str, &str); 14] = [
    (Scope::Menus, "Move through the items", "up"),
    (Scope::Menus, "Open a submenu", "right"),
    (Scope::Menus, "Pick the item", "enter"),
    (Scope::Menus, "Close the menu", "escape"),
    (Scope::Dialogs, "Confirm", "enter"),
    (Scope::Dialogs, "Cancel", "escape"),
    (Scope::Dialogs, "Next field", "tab"),
    (Scope::Autocomplete, "Move through the suggestions", "up"),
    (Scope::Autocomplete, "Take the suggestion", "tab"),
    (Scope::Autocomplete, "Close the suggestions", "escape"),
    (Scope::Pickers, "Move through the list", "down"),
    (Scope::Pickers, "Open what is selected", "enter"),
    (Scope::Pickers, "Pick an Open in target by its number", "1"),
    (Scope::Pickers, "Close the picker", "escape"),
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
