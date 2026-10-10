//! One keystroke, as a shortcut is written in `shortcuts.json` and shown in
//! Settings.
//!
//! The text form is GPUI's, so it goes to the keymap as it is:
//! `ctrl-shift-n`, `alt-up`, `f5`, `ctrl-,`. Modifiers come in a fixed
//! order, so one keystroke has one text and two shortcuts on the same keys
//! compare equal. Only single keystrokes: no sequences, no `fn`.

use std::fmt;

/// What can be wrong with a keystroke's text.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum KeysError {
    /// Nothing, or only modifiers.
    #[error("\"{0}\" names no key")]
    NoKey(String),
    /// A modifier GPUI doesn't know, or `fn`, which shortcuts don't take.
    #[error("\"{modifier}\" in \"{text}\" isn't a modifier a shortcut takes")]
    Modifier { text: String, modifier: String },
    /// A space, which would make it a sequence of keystrokes.
    #[error("\"{0}\" is more than one keystroke")]
    Sequence(String),
}

/// The modifiers held down with a key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per modifier key, each held or not"
)]
pub(crate) struct Modifiers {
    pub(crate) ctrl: bool,
    pub(crate) alt: bool,
    pub(crate) shift: bool,
    /// The Super key: the Windows key on most keyboards.
    pub(crate) super_key: bool,
}

/// A key with the modifiers held down with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Keys {
    held: Modifiers,
    /// GPUI's name for the key, lower case: `n`, `,`, `up`, `f5`.
    key: String,
}

/// The modifiers' names, as GPUI writes them.
const MODIFIER_NAMES: [&str; 5] = ["shift", "control", "alt", "platform", "function"];

impl Keys {
    /// `key` with Ctrl.
    pub(crate) fn ctrl(key: &str) -> Self {
        Self::with(true, false, false, key)
    }

    /// `key` with Alt.
    pub(crate) fn alt(key: &str) -> Self {
        Self::with(false, true, false, key)
    }

    /// `key` with Ctrl and Alt.
    pub(crate) fn ctrl_alt(key: &str) -> Self {
        Self::with(true, true, false, key)
    }

    /// `key` with no modifier.
    #[cfg(test)]
    pub(crate) fn plain(key: &str) -> Self {
        Self::with(false, false, false, key)
    }

    fn with(ctrl: bool, alt: bool, shift: bool, key: &str) -> Self {
        Self {
            held: Modifiers {
                ctrl,
                alt,
                shift,
                super_key: false,
            },
            key: key.to_lowercase(),
        }
    }

    /// The keystroke a key press made, from the modifiers held and GPUI's
    /// key name. `None` for a press of a modifier alone, or of no key.
    pub(crate) fn pressed(held: Modifiers, key: &str) -> Option<Self> {
        let key = key.to_lowercase();
        if key.is_empty() || key.contains(char::is_whitespace) || MODIFIER_NAMES.contains(&&*key) {
            return None;
        }
        Some(Self { held, key })
    }

    /// Reads GPUI's text for one keystroke. Modifiers may come in any
    /// order and any case; `super`, `cmd` and `win` are all Super, and
    /// `secondary` is Ctrl, as it is on Linux. A single capital letter means
    /// Shift and that letter, as GPUI reads it.
    pub(crate) fn parse(text: &str) -> Result<Self, KeysError> {
        let trimmed = text.trim();
        if trimmed.contains(char::is_whitespace) {
            return Err(KeysError::Sequence(text.to_owned()));
        }
        let (modifiers, key) = split(trimmed);
        let mut keys = Self::with(false, false, false, "");
        for modifier in modifiers.split('-').filter(|part| !part.is_empty()) {
            match modifier.to_lowercase().as_str() {
                "ctrl" | "control" | "secondary" => keys.held.ctrl = true,
                "alt" => keys.held.alt = true,
                "shift" => keys.held.shift = true,
                "super" | "cmd" | "win" | "platform" => keys.held.super_key = true,
                _ => {
                    return Err(KeysError::Modifier {
                        text: text.to_owned(),
                        modifier: modifier.to_owned(),
                    });
                }
            }
        }
        if key.is_empty() || MODIFIER_NAMES.contains(&key.to_lowercase().as_str()) {
            return Err(KeysError::NoKey(text.to_owned()));
        }
        if matches!(key.as_bytes(), [byte] if byte.is_ascii_uppercase()) {
            keys.held.shift = true;
        }
        keys.key = key.to_lowercase();
        Ok(keys)
    }

    /// GPUI's text for the keystroke, modifiers in a fixed order.
    pub(crate) fn to_gpui(&self) -> String {
        let mut text = String::new();
        for (held, name) in [
            (self.held.ctrl, "ctrl-"),
            (self.held.alt, "alt-"),
            (self.held.shift, "shift-"),
            (self.held.super_key, "super-"),
        ] {
            if held {
                text.push_str(name);
            }
        }
        text.push_str(&self.key);
        text
    }

    /// The key caps a person presses, in order: `["Ctrl", "Shift", "N"]`.
    pub(crate) fn caps(&self) -> Vec<String> {
        [
            (self.held.ctrl, "Ctrl"),
            (self.held.alt, "Alt"),
            (self.held.shift, "Shift"),
            (self.held.super_key, "Super"),
        ]
        .into_iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| name.to_owned())
        .chain([key_name(&self.key)])
        .collect()
    }

    /// Ctrl, Alt or Super is held: the keystroke can't be typing.
    pub(crate) const fn has_command_modifier(&self) -> bool {
        self.held.ctrl || self.held.alt || self.held.super_key
    }

    /// An F key, F1 to F35.
    pub(crate) fn is_function_key(&self) -> bool {
        self.key
            .strip_prefix('f')
            .and_then(|number| number.parse::<u8>().ok())
            .is_some_and(|number| (1..=35).contains(&number))
    }

    /// The recorder takes it as a shortcut: it holds Ctrl, Alt or Super, or
    /// it is an F key. Anything else is typing, or a key a text field needs.
    pub(crate) fn recordable(&self) -> bool {
        self.has_command_modifier() || self.is_function_key()
    }
}

/// Shows the keystroke as a person reads it: `Ctrl+Shift+N`.
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.caps().join("+"))
    }
}

/// Splits a keystroke's text into its modifiers and its key. The key may
/// itself be `-`, as in `ctrl--`.
fn split(text: &str) -> (&str, &str) {
    if let Some(rest) = text.strip_suffix('-')
        && (rest.is_empty() || rest.ends_with('-'))
    {
        return (rest, "-");
    }
    text.rsplit_once('-').unwrap_or(("", text))
}

/// What a key cap says for GPUI's key name, as gpui-component's `Kbd`
/// writes it on Linux.
fn key_name(key: &str) -> String {
    let named = match key {
        "escape" => "Esc",
        "pageup" => "Page Up",
        "pagedown" => "Page Down",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_owned();
    }
    let mut chars = key.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::{Keys, KeysError, Modifiers};

    fn held(ctrl: bool, shift: bool) -> Modifiers {
        Modifiers {
            ctrl,
            shift,
            ..Modifiers::default()
        }
    }

    #[test]
    fn a_keystroke_reads_back_as_gpui_writes_it() {
        for text in [
            "ctrl-n",
            "ctrl-alt-b",
            "ctrl-shift-tab",
            "alt-up",
            "f5",
            "ctrl-,",
        ] {
            assert_eq!(Keys::parse(text).unwrap().to_gpui(), text);
        }
    }

    #[test]
    fn modifiers_in_any_order_and_case_are_the_same_keystroke() {
        assert_eq!(
            Keys::parse("Shift-CTRL-n").unwrap(),
            Keys::parse("ctrl-shift-n").unwrap()
        );
        assert_eq!(Keys::parse("secondary-k").unwrap(), Keys::ctrl("k"));
        assert_eq!(
            Keys::parse("cmd-k").unwrap(),
            Keys::parse("super-k").unwrap()
        );
    }

    #[test]
    fn a_capital_letter_means_shift() {
        assert_eq!(
            Keys::parse("ctrl-N").unwrap(),
            Keys::parse("ctrl-shift-n").unwrap()
        );
    }

    #[test]
    fn the_minus_key_is_a_key() {
        let keys = Keys::parse("ctrl--").unwrap();
        assert_eq!(keys.to_gpui(), "ctrl--");
        assert_eq!(keys.to_string(), "Ctrl+-");
        assert_eq!(Keys::parse("-").unwrap(), Keys::plain("-"));
    }

    #[test]
    fn text_that_isnt_one_keystroke_is_refused() {
        assert!(matches!(Keys::parse(""), Err(KeysError::NoKey(_))));
        assert!(matches!(Keys::parse("ctrl-"), Err(KeysError::NoKey(_))));
        assert!(matches!(
            Keys::parse("ctrl-shift"),
            Err(KeysError::NoKey(_))
        ));
        assert!(matches!(
            Keys::parse("hyper-n"),
            Err(KeysError::Modifier { .. })
        ));
        assert!(matches!(
            Keys::parse("fn-f1"),
            Err(KeysError::Modifier { .. })
        ));
        assert!(matches!(
            Keys::parse("ctrl-k ctrl-s"),
            Err(KeysError::Sequence(_))
        ));
    }

    #[test]
    fn a_keystroke_shows_as_its_key_caps() {
        assert_eq!(
            Keys::parse("ctrl-shift-n").unwrap().to_string(),
            "Ctrl+Shift+N"
        );
        assert_eq!(Keys::parse("alt-up").unwrap().to_string(), "Alt+Up");
        assert_eq!(
            Keys::parse("super-escape").unwrap().to_string(),
            "Super+Esc"
        );
        assert_eq!(
            Keys::parse("ctrl-pagedown").unwrap().caps(),
            ["Ctrl", "Page Down"]
        );
        assert_eq!(Keys::parse("f12").unwrap().caps(), ["F12"]);
    }

    #[test]
    fn a_press_of_a_modifier_alone_is_no_keystroke() {
        assert_eq!(Keys::pressed(held(true, false), "control"), None);
        assert_eq!(Keys::pressed(held(false, true), "shift"), None);
        assert_eq!(Keys::pressed(Modifiers::default(), ""), None);
        assert_eq!(
            Keys::pressed(held(true, true), "N"),
            Keys::parse("ctrl-shift-n").ok()
        );
    }

    #[test]
    fn only_command_modifiers_or_f_keys_can_be_recorded() {
        for (text, recordable) in [
            ("ctrl-j", true),
            ("alt-1", true),
            ("super-k", true),
            ("f7", true),
            ("j", false),
            ("shift-j", false),
            ("enter", false),
            ("f", false),
            ("f36", false),
        ] {
            assert_eq!(
                Keys::parse(text).unwrap().recordable(),
                recordable,
                "{text}"
            );
        }
    }
}
