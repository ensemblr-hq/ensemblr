//! Input as `CGEvent`s, posted where the hardware's own events enter, so
//! they reach whatever app is in front as if the user made them.
//!
//! The tools speak X keysyms (`keys`). A keysym becomes a Mac virtual key
//! code from the ANSI layout's table, or for a character that layout has no
//! key for, a key event that carries the character as text. Text without a
//! modifier held always goes as its characters too, so the keyboard layout
//! can't change what is typed. With a modifier held, as in Command-C, the
//! key code alone decides, the way the app expects a shortcut.
//!
//! Every event carries the modifiers the session holds, and a press or
//! release carries how many clicks it is, as AppKit counts a double click.

use std::time::{Duration, Instant};

use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventTapLocation, CGEventType, CGMouseButton,
};

use crate::backend::BackendError;
use crate::tool::Button;

/// How soon a second press of the same button, in the same place, makes a
/// double click. AppKit's default; the driver's two presses of a double
/// click come microseconds apart, and Claude's separate clicks seconds.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// The modifiers a chord can hold, as `keys` names them, and the flag each
/// holds down.
const MODIFIER_FLAGS: CGEventFlags = CGEventFlags::MaskShift
    .union(CGEventFlags::MaskControl)
    .union(CGEventFlags::MaskAlternate)
    .union(CGEventFlags::MaskCommand);

/// What a keysym is on a Mac keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    /// A modifier: its key code and the flag it holds down.
    Modifier { code: u16, flag: CGEventFlags },
    /// A key with a code of its own, and the character it types, if any.
    Code { code: u16, character: Option<char> },
    /// A character no key on the ANSI layout types, sent as text.
    Text(char),
}

/// Mac virtual key codes (Carbon's `kVK_*`) of the keysyms `keys` names.
const NAMED: [(u32, u16); 28] = [
    (0xff0d, 0x24), // Return
    (0xff09, 0x30), // Tab
    (0xff1b, 0x35), // Escape
    (0xff08, 0x33), // BackSpace: Delete
    (0xffff, 0x75), // Delete: Forward Delete
    (0xff63, 0x72), // Insert: Help, where a Mac keyboard has Insert
    (0xff50, 0x73), // Home
    (0xff57, 0x77), // End
    (0xff55, 0x74), // Page_Up
    (0xff56, 0x79), // Page_Down
    (0xff51, 0x7b), // Left
    (0xff52, 0x7e), // Up
    (0xff53, 0x7c), // Right
    (0xff54, 0x7d), // Down
    (0xff67, 0x6e), // Menu: the context menu key
    (0xff61, 0x69), // Print: F13, where a Mac keyboard has Print Screen
    (0xffbe, 0x7a), // F1
    (0xffbf, 0x78), // F2
    (0xffc0, 0x63), // F3
    (0xffc1, 0x76), // F4
    (0xffc2, 0x60), // F5
    (0xffc3, 0x61), // F6
    (0xffc4, 0x62), // F7
    (0xffc5, 0x64), // F8
    (0xffc6, 0x65), // F9
    (0xffc7, 0x6d), // F10
    (0xffc8, 0x67), // F11
    (0xffc9, 0x6f), // F12
];

/// The ANSI layout's keys, by the character each types without Shift and
/// with it.
const ANSI: [(char, char, u16); 48] = [
    ('a', 'A', 0x00),
    ('s', 'S', 0x01),
    ('d', 'D', 0x02),
    ('f', 'F', 0x03),
    ('h', 'H', 0x04),
    ('g', 'G', 0x05),
    ('z', 'Z', 0x06),
    ('x', 'X', 0x07),
    ('c', 'C', 0x08),
    ('v', 'V', 0x09),
    ('b', 'B', 0x0b),
    ('q', 'Q', 0x0c),
    ('w', 'W', 0x0d),
    ('e', 'E', 0x0e),
    ('r', 'R', 0x0f),
    ('y', 'Y', 0x10),
    ('t', 'T', 0x11),
    ('1', '!', 0x12),
    ('2', '@', 0x13),
    ('3', '#', 0x14),
    ('4', '$', 0x15),
    ('6', '^', 0x16),
    ('5', '%', 0x17),
    ('=', '+', 0x18),
    ('9', '(', 0x19),
    ('7', '&', 0x1a),
    ('-', '_', 0x1b),
    ('8', '*', 0x1c),
    ('0', ')', 0x1d),
    (']', '}', 0x1e),
    ('o', 'O', 0x1f),
    ('u', 'U', 0x20),
    ('[', '{', 0x21),
    ('i', 'I', 0x22),
    ('p', 'P', 0x23),
    ('l', 'L', 0x25),
    ('j', 'J', 0x26),
    ('\'', '"', 0x27),
    ('k', 'K', 0x28),
    (';', ':', 0x29),
    ('\\', '|', 0x2a),
    (',', '<', 0x2b),
    ('/', '?', 0x2c),
    ('n', 'N', 0x2d),
    ('m', 'M', 0x2e),
    ('.', '>', 0x2f),
    ('`', '~', 0x32),
    (' ', ' ', 0x31),
];

/// What `keysym` is on a Mac keyboard, or `None` for a keysym that is
/// neither a key Mac keyboards have nor a character.
pub(crate) fn key_for(keysym: u32) -> Option<Key> {
    let modifier = |code, flag| Some(Key::Modifier { code, flag });
    match keysym {
        // Shift, Control, Alt as Option, Super and Meta as Command; left
        // and right.
        0xffe1 => return modifier(0x38, CGEventFlags::MaskShift),
        0xffe2 => return modifier(0x3c, CGEventFlags::MaskShift),
        0xffe3 => return modifier(0x3b, CGEventFlags::MaskControl),
        0xffe4 => return modifier(0x3e, CGEventFlags::MaskControl),
        0xffe9 => return modifier(0x3a, CGEventFlags::MaskAlternate),
        0xffea => return modifier(0x3d, CGEventFlags::MaskAlternate),
        0xffe7 | 0xffeb => return modifier(0x37, CGEventFlags::MaskCommand),
        0xffe8 | 0xffec => return modifier(0x36, CGEventFlags::MaskCommand),
        _ => {}
    }
    if let Some((_, code)) = NAMED.iter().find(|(known, _)| *known == keysym) {
        return Some(Key::Code {
            code: *code,
            character: None,
        });
    }
    let character = keysym_char(keysym)?;
    Some(
        ANSI.iter()
            .find(|(plain, shifted, _)| *plain == character || *shifted == character)
            .map_or(Key::Text(character), |(_, _, code)| Key::Code {
                code: *code,
                character: Some(character),
            }),
    )
}

/// The character a keysym types: Latin-1's printable ones are their own
/// keysyms, and every other has `0x0100_0000` added to its code point.
fn keysym_char(keysym: u32) -> Option<char> {
    let code = match keysym {
        0x20..=0x7e | 0xa0..=0xff => keysym,
        0x0100_0000.. => keysym - 0x0100_0000,
        _ => return None,
    };
    char::from_u32(code).filter(|character| !character.is_control())
}

/// Counts presses into double and triple clicks, as AppKit does.
#[derive(Debug, Default)]
pub(crate) struct Clicks {
    /// The latest press: its button, where, when, and its count.
    last: Option<(Button, (f64, f64), Instant, i64)>,
}

impl Clicks {
    /// The click count of a press of `button` at `point` at `now`: one more
    /// than the last press's when it was the same button in the same place
    /// within [`DOUBLE_CLICK`], else one.
    pub(crate) fn press(&mut self, button: Button, point: CGPoint, now: Instant) -> i64 {
        let point = (point.x, point.y);
        let count = match self.last {
            Some((last, at, when, count))
                if last == button
                    && at == point
                    && now.saturating_duration_since(when) <= DOUBLE_CLICK =>
            {
                count + 1
            }
            _ => 1,
        };
        self.last = Some((button, point, now, count));
        count
    }

    /// The click count of a release of `button`: its press's.
    pub(crate) fn release(&self, button: Button) -> i64 {
        match self.last {
            Some((last, _, _, count)) if last == button => count,
            _ => 1,
        }
    }
}

/// The event types of `button` going down, coming up, and dragging.
const fn button_events(button: Button) -> (CGEventType, CGEventType, CGEventType, CGMouseButton) {
    match button {
        Button::Left => (
            CGEventType::LeftMouseDown,
            CGEventType::LeftMouseUp,
            CGEventType::LeftMouseDragged,
            CGMouseButton::Left,
        ),
        Button::Right => (
            CGEventType::RightMouseDown,
            CGEventType::RightMouseUp,
            CGEventType::RightMouseDragged,
            CGMouseButton::Right,
        ),
        Button::Middle => (
            CGEventType::OtherMouseDown,
            CGEventType::OtherMouseUp,
            CGEventType::OtherMouseDragged,
            CGMouseButton::Center,
        ),
    }
}

/// Posts `event`, or says it couldn't be made.
fn post(event: Option<objc2_core_foundation::CFRetained<CGEvent>>) -> Result<(), BackendError> {
    let event = event
        .ok_or_else(|| BackendError::Failed("macOS couldn't make the input event.".to_owned()))?;
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    Ok(())
}

/// Where the pointer is now, in global display points.
pub(crate) fn pointer() -> CGPoint {
    let event = CGEvent::new(None);
    CGEvent::location(event.as_deref())
}

/// Moves the pointer to `point`, in global display points, dragging
/// `held` when a button is down.
pub(crate) fn move_to(
    point: CGPoint,
    held: Option<Button>,
    modifiers: CGEventFlags,
) -> Result<(), BackendError> {
    let (kind, button) = match held {
        Some(button) => {
            let (_, _, dragged, which) = button_events(button);
            (dragged, which)
        }
        None => (CGEventType::MouseMoved, CGMouseButton::Left),
    };
    let event = CGEvent::new_mouse_event(None, kind, point, button);
    CGEvent::set_flags(event.as_deref(), modifiers);
    post(event)
}

/// Presses or releases `button` at `point`, as click number `clicks`.
pub(crate) fn click(
    button: Button,
    pressed: bool,
    point: CGPoint,
    clicks: i64,
    modifiers: CGEventFlags,
) -> Result<(), BackendError> {
    let (down, up, _, which) = button_events(button);
    let event = CGEvent::new_mouse_event(None, if pressed { down } else { up }, point, which);
    CGEvent::set_flags(event.as_deref(), modifiers);
    CGEvent::set_integer_value_field(event.as_deref(), CGEventField::MouseEventClickState, clicks);
    if button == Button::Middle {
        CGEvent::set_integer_value_field(event.as_deref(), CGEventField::MouseEventButtonNumber, 2);
    }
    post(event)
}

/// Presses or releases `key`, given the modifiers held before. Returns the
/// modifiers held after.
pub(crate) fn key(
    key: Key,
    pressed: bool,
    modifiers: CGEventFlags,
) -> Result<CGEventFlags, BackendError> {
    match key {
        Key::Modifier { code, flag } => {
            let after = if pressed {
                modifiers | flag
            } else {
                modifiers - flag
            };
            let event = CGEvent::new_keyboard_event(None, code, pressed);
            CGEvent::set_type(event.as_deref(), CGEventType::FlagsChanged);
            CGEvent::set_flags(event.as_deref(), after);
            post(event)?;
            Ok(after)
        }
        Key::Code { code, character } => {
            let text = character.filter(|_| !modifiers.intersects(MODIFIER_FLAGS));
            typed(code, text, pressed, modifiers)?;
            Ok(modifiers)
        }
        Key::Text(character) => {
            typed(0, Some(character), pressed, modifiers)?;
            Ok(modifiers)
        }
    }
}

/// Posts a key event for `code`, carrying `text` as its characters.
#[expect(
    unsafe_code,
    reason = "CGEventKeyboardSetUnicodeString reads the characters from a pointer"
)]
fn typed(
    code: u16,
    text: Option<char>,
    pressed: bool,
    modifiers: CGEventFlags,
) -> Result<(), BackendError> {
    let event = CGEvent::new_keyboard_event(None, code, pressed);
    CGEvent::set_flags(event.as_deref(), modifiers);
    if let Some(character) = text {
        let mut units = [0_u16; 2];
        let units = character.encode_utf16(&mut units);
        // SAFETY: `units` holds `units.len()` UTF-16 code units, which the
        // call copies into the event.
        unsafe {
            CGEvent::keyboard_set_unicode_string(
                event.as_deref(),
                units.len() as _,
                units.as_ptr(),
            );
        }
    }
    post(event)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::CGEventFlags;

    use super::{Clicks, Key, key_for};
    use crate::keys::{for_char, parse_chord};
    use crate::tool::Button;

    #[test]
    fn a_chords_modifiers_are_the_macs() {
        let keys: Vec<Key> = parse_chord("ctrl+alt+shift+cmd")
            .unwrap()
            .keysyms
            .into_iter()
            .map(|keysym| key_for(keysym).unwrap())
            .collect();
        assert_eq!(
            keys,
            [
                Key::Modifier {
                    code: 0x3b,
                    flag: CGEventFlags::MaskControl
                },
                Key::Modifier {
                    code: 0x3a,
                    flag: CGEventFlags::MaskAlternate
                },
                Key::Modifier {
                    code: 0x38,
                    flag: CGEventFlags::MaskShift
                },
                Key::Modifier {
                    code: 0x37,
                    flag: CGEventFlags::MaskCommand
                },
            ]
        );
    }

    #[test]
    fn named_keys_have_their_mac_key_codes() {
        let code = |chord: &str| match key_for(parse_chord(chord).unwrap().keysyms[0]) {
            Some(Key::Code { code, character }) => (code, character),
            other => panic!("{chord}: {other:?}"),
        };
        assert_eq!(code("Return"), (0x24, None));
        assert_eq!(code("BackSpace"), (0x33, None));
        assert_eq!(code("Delete"), (0x75, None));
        assert_eq!(code("Escape"), (0x35, None));
        assert_eq!(code("F5"), (0x60, None));
        assert_eq!(code("F12"), (0x6f, None));
        assert_eq!(code("Left"), (0x7b, None));
        assert_eq!(code("space"), (0x31, Some(' ')));
    }

    #[test]
    fn every_key_a_chord_can_name_has_a_mac_key() {
        let names = [
            "ctrl",
            "shift",
            "alt",
            "super",
            "meta",
            "cmd",
            "Return",
            "Tab",
            "Escape",
            "BackSpace",
            "Delete",
            "Insert",
            "Home",
            "End",
            "Page_Up",
            "Page_Down",
            "Left",
            "Up",
            "Right",
            "Down",
            "space",
            "plus",
            "menu",
            "print",
        ];
        let functions = (1..=12).map(|number| format!("F{number}"));
        for name in names.into_iter().map(str::to_owned).chain(functions) {
            let keysym = parse_chord(&name).unwrap().keysyms[0];
            assert!(key_for(keysym).is_some(), "{name}");
        }
    }

    #[test]
    fn a_character_takes_its_ansi_key_whatever_its_case() {
        for (character, code) in [
            ('c', 0x08),
            ('C', 0x08),
            ('1', 0x12),
            ('!', 0x12),
            ('?', 0x2c),
        ] {
            assert_eq!(
                key_for(for_char(character).unwrap()),
                Some(Key::Code {
                    code,
                    character: Some(character)
                }),
                "{character}"
            );
        }
    }

    #[test]
    fn a_character_without_an_ansi_key_goes_as_text() {
        for character in ['é', '€', 'ß', '😀'] {
            assert_eq!(
                key_for(for_char(character).unwrap()),
                Some(Key::Text(character)),
                "{character}"
            );
        }
    }

    #[test]
    fn a_keysym_that_is_no_key_and_no_character_has_none() {
        assert_eq!(key_for(0xfe03), None); // ISO_Level3_Shift
        assert_eq!(key_for(0x0100_0007), None); // a control character
    }

    #[test]
    fn two_quick_presses_in_one_place_make_a_double_click() {
        let mut clicks = Clicks::default();
        let start = Instant::now();
        let here = CGPoint::new(10.0, 20.0);

        assert_eq!(clicks.press(Button::Left, here, start), 1);
        assert_eq!(clicks.release(Button::Left), 1);
        assert_eq!(
            clicks.press(Button::Left, here, start + Duration::from_millis(5)),
            2
        );
        assert_eq!(clicks.release(Button::Left), 2);
    }

    #[test]
    fn a_slow_press_another_place_or_another_button_starts_over() {
        let mut clicks = Clicks::default();
        let start = Instant::now();
        let here = CGPoint::new(10.0, 20.0);
        let there = CGPoint::new(11.0, 20.0);

        clicks.press(Button::Left, here, start);
        assert_eq!(
            clicks.press(Button::Left, here, start + Duration::from_secs(2)),
            1
        );
        assert_eq!(
            clicks.press(Button::Left, there, start + Duration::from_secs(2)),
            1
        );
        assert_eq!(
            clicks.press(Button::Right, there, start + Duration::from_secs(2)),
            1
        );
    }
}
