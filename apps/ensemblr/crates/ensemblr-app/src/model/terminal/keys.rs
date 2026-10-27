//! A GPUI keystroke as what a terminal is sent (plan §5.3): plain
//! printable keys go through the input handler, so input methods, dead
//! keys and compose work; the app's own chords pass a focused terminal
//! by; every other key becomes a [`Key`] with its modifiers, which the
//! daemon turns into bytes against the program's modes.

use ensemblr_core::terminal::{Key, Mods};
use gpui::Keystroke;

/// `keystroke` as a key and its modifiers, if a terminal takes it. The
/// platform's command key never reaches a terminal.
pub(crate) fn key_from_gpui(keystroke: &Keystroke) -> Option<(Key, Mods)> {
    let held = &keystroke.modifiers;
    if held.platform {
        return None;
    }
    let mods = Mods {
        ctrl: held.control,
        alt: held.alt,
        shift: held.shift,
    };
    let key = match keystroke.key.as_str() {
        "enter" => Key::Enter,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "escape" => Key::Escape,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "insert" => Key::Insert,
        "delete" => Key::Delete,
        "space" => Key::Char(' '),
        name => function_key(name).map_or_else(|| character(keystroke).map(Key::Char), Some)?,
    };
    Some((key, mods))
}

/// F1 to F12 by name.
fn function_key(name: &str) -> Option<Key> {
    let number: u8 = name.strip_prefix('f')?.parse().ok()?;
    (1..=12).contains(&number).then_some(Key::F(number))
}

/// The one character a key with a character stands for: what it typed,
/// unless Control is held, when the key's own (Ctrl+C is `c` whatever the
/// layout typed).
fn character(keystroke: &Keystroke) -> Option<char> {
    let typed = keystroke
        .key_char
        .as_deref()
        .filter(|_| !keystroke.modifiers.control);
    let mut chars = typed.unwrap_or(&keystroke.key).chars();
    let first = chars.next()?;
    chars.next().is_none().then_some(first)
}

/// Whether `keystroke` is plain text, which the input handler takes:
/// it typed something, with neither Control nor the command key held, and
/// on Linux no Alt either (macOS's Option composes characters, as
/// Terminal.app's does by default).
pub(crate) fn is_printable(keystroke: &Keystroke, mac: bool) -> bool {
    let held = &keystroke.modifiers;
    let typed = keystroke
        .key_char
        .as_deref()
        .is_some_and(|typed| !typed.is_empty() && !typed.chars().any(char::is_control));
    let named = matches!(
        key_from_gpui(keystroke),
        Some((key, _)) if !matches!(key, Key::Char(_))
    );
    typed && !named && !held.control && !held.platform && (mac || !held.alt)
}

/// Whether `keystroke` is the app's whatever has focus: anything with the
/// command key on macOS, and on Linux the super key or Control and Shift
/// with a letter, which terminal programs leave alone.
pub(crate) fn is_app_chord(keystroke: &Keystroke, mac: bool) -> bool {
    let held = &keystroke.modifiers;
    if held.platform {
        return true;
    }
    !mac && held.control
        && held.shift
        && keystroke.key.len() == 1
        && keystroke.key.bytes().all(|byte| byte.is_ascii_alphabetic())
}
