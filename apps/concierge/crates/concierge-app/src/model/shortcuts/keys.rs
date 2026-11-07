//! One keystroke, as a shortcut is written in `shortcuts.json` and shown in
//! Settings.
//!
//! The text form is GPUI's, so it goes to the keymap as it is:
//! `ctrl-shift-n`, `alt-up`, `f5`, `ctrl-,`. Modifiers come in a fixed
//! order, so one keystroke has one text and two shortcuts on the same keys
//! compare equal. Only single keystrokes: no sequences, no `fn`.
//!
//! A shortcut's main modifier is the *secondary* one, as GPUI calls it: Ctrl
//! on Linux, ⌘ on macOS. It is stored as the key it is on the machine that
//! made it (`ctrl-n`, `super-n`), and the `secondary-` of a hand-written
//! `shortcuts.json` means the one of the machine reading it. What a keystroke
//! looks like on screen follows the platform's [`KeyStyle`]: `Ctrl+Shift+N`
//! on Linux, `⇧⌘N` on macOS. Every function whose answer differs between the
//! two has an `_in` form that takes the style, so tests check both anywhere.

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

/// How the platform writes a keystroke for a person to read, and which key is
/// its secondary modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyStyle {
    /// `Ctrl+Shift+N`; the secondary modifier is Ctrl.
    Linux,
    /// `⇧⌘N`, as the menu bar writes it; the secondary modifier is ⌘.
    Mac,
}

impl KeyStyle {
    /// The style of the platform this runs on.
    pub(crate) const HERE: Self = if cfg!(target_os = "macos") {
        Self::Mac
    } else {
        Self::Linux
    };

    /// The style `mac` names: the Mac's, or Linux's.
    pub(crate) const fn mac(mac: bool) -> Self {
        if mac { Self::Mac } else { Self::Linux }
    }

    /// `key` with the secondary modifier, as this style writes it for a
    /// person to read: "⌘Enter", "Ctrl+Enter".
    pub(crate) fn secondary(self, key: &str) -> String {
        ensemblr_ui::keys::secondary(key, matches!(self, Self::Mac))
    }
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
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn ctrl(key: &str) -> Self {
        Self::with(true, false, false, key)
    }

    /// `key` with the secondary modifier: Ctrl on Linux, ⌘ on macOS.
    pub(crate) fn secondary(key: &str) -> Self {
        Self::secondary_in(KeyStyle::HERE, key)
    }

    /// [`Keys::secondary`] as `style` has it.
    pub(crate) fn secondary_in(style: KeyStyle, key: &str) -> Self {
        Self::with_secondary(style, false, key)
    }

    /// `key` with the secondary modifier and Alt, as `style` has it.
    pub(crate) fn secondary_alt_in(style: KeyStyle, key: &str) -> Self {
        Self::with_secondary(style, true, key)
    }

    fn with_secondary(style: KeyStyle, alt: bool, key: &str) -> Self {
        let mut keys = Self::with(false, alt, false, key);
        match style {
            KeyStyle::Linux => keys.held.ctrl = true,
            KeyStyle::Mac => keys.held.super_key = true,
        }
        keys
    }

    /// `key` with Ctrl and Shift on Linux, Ctrl and ⌘ on macOS: the
    /// timeline's jumps between prompts.
    pub(crate) fn prompt_jump_in(style: KeyStyle, key: &str) -> Self {
        let mut keys = Self::with(true, false, false, key);
        match style {
            KeyStyle::Linux => keys.held.shift = true,
            KeyStyle::Mac => keys.held.super_key = true,
        }
        keys
    }

    /// `key` with Alt.
    pub(crate) fn alt(key: &str) -> Self {
        Self::with(false, true, false, key)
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

    /// Reads GPUI's text for one keystroke, as this platform reads it: see
    /// [`Keys::parse_in`].
    pub(crate) fn parse(text: &str) -> Result<Self, KeysError> {
        Self::parse_in(text, KeyStyle::HERE)
    }

    /// Reads GPUI's text for one keystroke. Modifiers may come in any
    /// order and any case; `super`, `cmd`, `win` and `platform` are all
    /// Super, and `secondary` is Ctrl in the Linux style and ⌘ in the Mac
    /// one, as GPUI reads it. A single capital letter means Shift and that
    /// letter, as GPUI reads it.
    pub(crate) fn parse_in(text: &str, style: KeyStyle) -> Result<Self, KeysError> {
        let trimmed = text.trim();
        if trimmed.contains(char::is_whitespace) {
            return Err(KeysError::Sequence(text.to_owned()));
        }
        let (modifiers, key) = split(trimmed);
        let mut keys = Self::with(false, false, false, "");
        for modifier in modifiers.split('-').filter(|part| !part.is_empty()) {
            match modifier.to_lowercase().as_str() {
                "ctrl" | "control" => keys.held.ctrl = true,
                "alt" => keys.held.alt = true,
                "shift" => keys.held.shift = true,
                "super" | "cmd" | "win" | "platform" => keys.held.super_key = true,
                "secondary" => match style {
                    KeyStyle::Linux => keys.held.ctrl = true,
                    KeyStyle::Mac => keys.held.super_key = true,
                },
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

    /// The key caps a person presses, in order, as this platform writes them:
    /// `["Ctrl", "Shift", "N"]` on Linux, `["⇧", "⌘", "N"]` on macOS.
    pub(crate) fn caps(&self) -> Vec<String> {
        self.caps_in(KeyStyle::HERE)
    }

    /// [`Keys::caps`] in `style`. On macOS the modifiers come in the order
    /// the menu bar writes them: ⌃ ⌥ ⇧ ⌘.
    pub(crate) fn caps_in(&self, style: KeyStyle) -> Vec<String> {
        let names = match style {
            KeyStyle::Linux => ["Ctrl", "Alt", "Shift", "Super"],
            KeyStyle::Mac => ["⌃", "⌥", "⇧", "⌘"],
        };
        [
            self.held.ctrl,
            self.held.alt,
            self.held.shift,
            self.held.super_key,
        ]
        .into_iter()
        .zip(names)
        .filter(|(held, _)| *held)
        .map(|(_, name)| name.to_owned())
        .chain([key_name(&self.key, style)])
        .collect()
    }

    /// The keystroke as a person reads it in `style`: `Ctrl+Shift+N` on
    /// Linux, `⇧⌘N` on macOS.
    pub(crate) fn display_in(&self, style: KeyStyle) -> String {
        let separator = match style {
            KeyStyle::Linux => "+",
            KeyStyle::Mac => "",
        };
        self.caps_in(style).join(separator)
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

/// Shows the keystroke as a person reads it on this platform:
/// `Ctrl+Shift+N`, `⇧⌘N`.
impl fmt::Display for Keys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_in(KeyStyle::HERE))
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

/// What a key cap says for GPUI's key name: as gpui-component's `Kbd` writes
/// it on Linux, and with the symbols of the Mac keyboard on macOS (⌦ for the
/// forward delete, which `Kbd` writes as ⌫ too).
fn key_name(key: &str, style: KeyStyle) -> String {
    let named = match (style, key) {
        (KeyStyle::Linux, "escape") => "Esc",
        (KeyStyle::Mac, "escape") => "⎋",
        (KeyStyle::Mac, "enter") => "⏎",
        (KeyStyle::Mac, "backspace") => "⌫",
        (KeyStyle::Mac, "delete") => "⌦",
        (KeyStyle::Mac, "tab") => "⇥",
        (KeyStyle::Mac, "left") => "←",
        (KeyStyle::Mac, "right") => "→",
        (KeyStyle::Mac, "up") => "↑",
        (KeyStyle::Mac, "down") => "↓",
        (_, "pageup") => "Page Up",
        (_, "pagedown") => "Page Down",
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
    use super::{KeyStyle, Keys, KeysError, Modifiers};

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
            "super-n",
            "alt-super-b",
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
        assert_eq!(
            Keys::parse("cmd-k").unwrap(),
            Keys::parse("super-k").unwrap()
        );
        assert_eq!(
            Keys::parse("platform-k").unwrap(),
            Keys::parse("win-k").unwrap()
        );
    }

    #[test]
    fn secondary_is_ctrl_on_linux_and_command_on_a_mac() {
        let linux = Keys::parse_in("secondary-k", KeyStyle::Linux).unwrap();
        assert_eq!(linux, Keys::parse("ctrl-k").unwrap());
        assert_eq!(linux, Keys::secondary_in(KeyStyle::Linux, "k"));
        assert_eq!(linux.to_gpui(), "ctrl-k");

        let mac = Keys::parse_in("secondary-k", KeyStyle::Mac).unwrap();
        assert_eq!(mac, Keys::parse("super-k").unwrap());
        assert_eq!(mac, Keys::secondary_in(KeyStyle::Mac, "k"));
        assert_eq!(mac.to_gpui(), "super-k");

        assert_eq!(
            Keys::parse_in("secondary-alt-b", KeyStyle::Mac).unwrap(),
            Keys::secondary_alt_in(KeyStyle::Mac, "b")
        );
        assert_eq!(
            Keys::parse_in("secondary-alt-b", KeyStyle::Linux).unwrap(),
            Keys::secondary_alt_in(KeyStyle::Linux, "b")
        );
    }

    #[test]
    fn secondary_here_is_what_the_platform_calls_secondary() {
        assert_eq!(Keys::parse("secondary-k").unwrap(), Keys::secondary("k"));
        let platform = if cfg!(target_os = "macos") {
            "super-k"
        } else {
            "ctrl-k"
        };
        assert_eq!(Keys::secondary("k").to_gpui(), platform);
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
        assert_eq!(keys.display_in(KeyStyle::Linux), "Ctrl+-");
        assert_eq!(keys.display_in(KeyStyle::Mac), "⌃-");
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
    fn a_linux_keystroke_shows_as_its_key_caps_joined_with_plus() {
        let show = |text: &str| Keys::parse(text).unwrap().display_in(KeyStyle::Linux);
        assert_eq!(show("ctrl-shift-n"), "Ctrl+Shift+N");
        assert_eq!(show("alt-up"), "Alt+Up");
        assert_eq!(show("super-escape"), "Super+Esc");
        assert_eq!(
            show("ctrl-alt-super-shift-enter"),
            "Ctrl+Alt+Shift+Super+Enter"
        );
        assert_eq!(
            Keys::parse("ctrl-pagedown")
                .unwrap()
                .caps_in(KeyStyle::Linux),
            ["Ctrl", "Page Down"]
        );
        assert_eq!(
            Keys::parse("f12").unwrap().caps_in(KeyStyle::Linux),
            ["F12"]
        );
    }

    #[test]
    fn a_mac_keystroke_shows_as_the_menu_bar_writes_it() {
        let show = |text: &str| Keys::parse(text).unwrap().display_in(KeyStyle::Mac);
        assert_eq!(show("super-n"), "⌘N");
        assert_eq!(show("ctrl-shift-n"), "⌃⇧N");
        assert_eq!(show("super-alt-b"), "⌥⌘B");
        // Control, Option, Shift, Command, in that order, whatever the text's.
        assert_eq!(show("super-shift-alt-ctrl-k"), "⌃⌥⇧⌘K");
        assert_eq!(show("super-,"), "⌘,");
        assert_eq!(show("f5"), "F5");
        assert_eq!(
            Keys::parse("super-alt-up").unwrap().caps_in(KeyStyle::Mac),
            ["⌥", "⌘", "↑"]
        );
    }

    #[test]
    fn mac_keys_that_have_a_symbol_use_it() {
        for (key, symbol) in [
            ("enter", "⏎"),
            ("backspace", "⌫"),
            ("delete", "⌦"),
            ("escape", "⎋"),
            ("tab", "⇥"),
            ("left", "←"),
            ("right", "→"),
            ("up", "↑"),
            ("down", "↓"),
            ("space", "Space"),
            ("pageup", "Page Up"),
            ("pagedown", "Page Down"),
            ("home", "Home"),
            ("a", "A"),
        ] {
            assert_eq!(
                Keys::parse(&format!("super-{key}"))
                    .unwrap()
                    .caps_in(KeyStyle::Mac)
                    .last()
                    .map(String::as_str),
                Some(symbol),
                "{key}"
            );
        }
    }

    #[test]
    fn display_is_the_platforms_own_style() {
        let keys = Keys::secondary("n");
        assert_eq!(keys.to_string(), keys.display_in(KeyStyle::HERE));
        assert_eq!(keys.caps(), keys.caps_in(KeyStyle::HERE));
        let shown = if cfg!(target_os = "macos") {
            "⌘N"
        } else {
            "Ctrl+N"
        };
        assert_eq!(keys.to_string(), shown);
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
            ("cmd-k", true),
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
