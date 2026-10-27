//! Input as the bytes a program reads from its terminal, by the public
//! xterm control-sequence rules (plan §3.2), against the modes the grid
//! has when the input arrives. Phase 9, Builder B.

use super::frame::{Modes, MouseFormat, MouseReport};
use super::input::{Key, Mods, MouseButton, MouseInput, MouseKind};

/// The escape byte.
const ESC: u8 = 0x1b;

/// The highest coordinate X10's single bytes carry: 32 + 223 is 255.
const X10_MAX: u16 = 223;

/// The highest coordinate the UTF-8 format carries.
const UTF8_MAX: u16 = 2015;

/// Appends what `key` with the modifiers `held` sends: `Ctrl+<letter>` its control
/// byte, `Alt+x` `ESC x`, the arrows `ESC [ A` or, in `app_cursor` mode
/// with no modifier, `ESC O A`, and with modifiers `ESC [ 1 ; m A`.
pub fn key(key: Key, held: Mods, modes: Modes, out: &mut Vec<u8>) {
    match key {
        Key::Char(character) => char_key(character, held, out),
        Key::Enter | Key::Tab | Key::Backspace | Key::Escape => editing(key, held, out),
        Key::Up | Key::Down | Key::Right | Key::Left | Key::Home | Key::End => {
            cursor(key, held, modes, out);
        }
        Key::Insert | Key::Delete | Key::PageUp | Key::PageDown => tilde(key, held, out),
        Key::F(number) => function(number, held, out),
    }
}

/// Enter, Tab, Backspace and Escape: their byte after `ESC` with Alt,
/// back-tab with Shift, `^H` for Ctrl+Backspace.
fn editing(key: Key, held: Mods, out: &mut Vec<u8>) {
    if key == Key::Tab && held.shift {
        out.extend_from_slice(b"\x1b[Z");
        return;
    }
    let byte = match key {
        Key::Tab => b'\t',
        Key::Backspace if held.ctrl => 0x08,
        Key::Backspace => 0x7f,
        Key::Escape => ESC,
        _ => b'\r',
    };
    if held.alt {
        out.push(ESC);
    }
    out.push(byte);
}

/// Whether any modifier is held.
const fn any(held: Mods) -> bool {
    held.ctrl || held.alt || held.shift
}

/// An arrow, Home or End: `ESC [ last`, `ESC O last` in `app_cursor` mode
/// with no modifier, `ESC [ 1 ; m last` with one.
fn cursor(key: Key, held: Mods, modes: Modes, out: &mut Vec<u8>) {
    let last = match key {
        Key::Up => b'A',
        Key::Down => b'B',
        Key::Right => b'C',
        Key::Left => b'D',
        Key::Home => b'H',
        _ => b'F',
    };
    if any(held) {
        modified(b"1", held, last, out);
    } else {
        let lead = if modes.app_cursor { b'O' } else { b'[' };
        out.extend_from_slice(&[ESC, lead, last]);
    }
}

/// F1 to F12; nothing for a number a keyboard doesn't have.
fn function(number: u8, held: Mods, out: &mut Vec<u8>) {
    // F1 to F4 are `ESC O P` to `ESC O S`, the rest numbered with gaps.
    let code: &[u8] = match number {
        1..=4 => {
            let last = b'P' + number - 1;
            if any(held) {
                modified(b"1", held, last, out);
            } else {
                out.extend_from_slice(&[ESC, b'O', last]);
            }
            return;
        }
        5 => b"15",
        6 => b"17",
        7 => b"18",
        8 => b"19",
        9 => b"20",
        10 => b"21",
        11 => b"23",
        12 => b"24",
        _ => return,
    };
    numbered(code, held, out);
}

/// A character with modifiers: Ctrl makes a letter and `[ \ ] ^ _ @` and
/// space their control byte; Alt puts `ESC` first.
fn char_key(character: char, held: Mods, out: &mut Vec<u8>) {
    if held.alt {
        out.push(ESC);
    }
    if held.ctrl
        && let Some(byte) = control(character)
    {
        out.push(byte);
        return;
    }
    let mut utf8 = [0; 4];
    out.extend_from_slice(character.encode_utf8(&mut utf8).as_bytes());
}

/// The control byte `Ctrl+character` sends, if it has one.
fn control(character: char) -> Option<u8> {
    let byte = u8::try_from(character).ok()?;
    match byte.to_ascii_lowercase() {
        letter @ b'a'..=b'z' => Some(letter - b'a' + 1),
        b'[' => Some(0x1b),
        b'\\' => Some(0x1c),
        b']' => Some(0x1d),
        b'^' => Some(0x1e),
        b'_' => Some(0x1f),
        b'@' | b' ' => Some(0x00),
        _ => None,
    }
}

/// xterm's modifier parameter: 1 plus 1 for Shift, 2 for Alt, 4 for Ctrl.
fn modifier(held: Mods) -> u8 {
    1 + u8::from(held.shift) + 2 * u8::from(held.alt) + 4 * u8::from(held.ctrl)
}

/// `ESC [ code ; m last`.
fn modified(code: &[u8], held: Mods, last: u8, out: &mut Vec<u8>) {
    out.extend_from_slice(&[ESC, b'[']);
    out.extend_from_slice(code);
    out.extend_from_slice(&[b';', b'0' + modifier(held), last]);
}

/// Insert, Delete, Page Up and Page Down: `ESC [ code ~`, or
/// `ESC [ code ; m ~` with modifiers.
fn tilde(key: Key, held: Mods, out: &mut Vec<u8>) {
    let code: &[u8] = match key {
        Key::Insert => b"2",
        Key::Delete => b"3",
        Key::PageUp => b"5",
        _ => b"6",
    };
    numbered(code, held, out);
}

/// `ESC [ code ~`, or `ESC [ code ; m ~` with modifiers.
fn numbered(code: &[u8], held: Mods, out: &mut Vec<u8>) {
    if any(held) {
        modified(code, held, b'~', out);
    } else {
        out.extend_from_slice(&[ESC, b'[']);
        out.extend_from_slice(code);
        out.push(b'~');
    }
}

/// Appends a paste of `text`: bracketed with every `ESC` taken out when
/// the program asked for `bracketed_paste`, so a paste can't end the
/// bracket early; otherwise with `\r\n` and `\n` as `\r`.
pub fn paste(text: &str, modes: Modes, out: &mut Vec<u8>) {
    if modes.bracketed_paste {
        out.extend_from_slice(b"\x1b[200~");
        out.extend(text.bytes().filter(|byte| *byte != ESC));
        out.extend_from_slice(b"\x1b[201~");
        return;
    }
    let mut after_cr = false;
    for byte in text.bytes() {
        // `\r\n` is already a `\r`; a lone `\n` becomes one.
        if !(byte == b'\n' && after_cr) {
            out.push(if byte == b'\n' { b'\r' } else { byte });
        }
        after_cr = byte == b'\r';
    }
}

/// Appends `input` in the program's mouse format. `false`, with nothing
/// appended, when the program doesn't report that event.
#[must_use]
pub fn mouse(input: &MouseInput, modes: Modes, out: &mut Vec<u8>) -> bool {
    let Some(code) = button_code(input, modes.mouse) else {
        return false;
    };
    let held = input.mods;
    let code =
        code + 4 * u16::from(held.shift) + 8 * u16::from(held.alt) + 16 * u16::from(held.ctrl);
    let (x, y) = (input.col.saturating_add(1), input.line.saturating_add(1));
    let released = input.kind == MouseKind::Release;
    if modes.mouse_format == MouseFormat::Sgr {
        // A release keeps its button and ends in `m`.
        let last = if released { 'm' } else { 'M' };
        out.extend_from_slice(format!("\x1b[<{code};{x};{y}{last}").as_bytes());
        return true;
    }
    // The older formats say only that a button came up: button bits 3.
    let code = if released { (code & !3) | 3 } else { code };
    out.extend_from_slice(b"\x1b[M");
    if modes.mouse_format == MouseFormat::X10 {
        for value in [code, x.min(X10_MAX), y.min(X10_MAX)] {
            out.push(u8::try_from(32 + value).unwrap_or(u8::MAX));
        }
    } else {
        for value in [code, x.min(UTF8_MAX), y.min(UTF8_MAX)] {
            let character = char::from_u32(u32::from(32 + value)).unwrap_or(' ');
            let mut utf8 = [0; 4];
            out.extend_from_slice(character.encode_utf8(&mut utf8).as_bytes());
        }
    }
    true
}

/// The event's button code before modifiers, if `report` reports it: 0, 1
/// and 2 for the buttons, 3 for a move with none held, 32 more for a move,
/// 64 and 65 for the wheel.
fn button_code(input: &MouseInput, report: MouseReport) -> Option<u16> {
    if report == MouseReport::Off {
        return None;
    }
    let button = match input.button {
        Some(MouseButton::Left) => Some(0),
        Some(MouseButton::Middle) => Some(1),
        Some(MouseButton::Right) => Some(2),
        Some(MouseButton::WheelUp) => {
            return (input.kind == MouseKind::Press).then_some(64);
        }
        Some(MouseButton::WheelDown) => {
            return (input.kind == MouseKind::Press).then_some(65);
        }
        None => None,
    };
    match input.kind {
        MouseKind::Press => button,
        MouseKind::Release => Some(button.unwrap_or(3)),
        MouseKind::Move => match (report, button) {
            (MouseReport::Drag | MouseReport::Motion, Some(button)) => Some(32 + button),
            (MouseReport::Motion, None) => Some(32 + 3),
            _ => None,
        },
    }
}

/// Appends `ESC [ I` or `ESC [ O` when the program asked for focus
/// reports.
pub fn focus(focused: bool, modes: Modes, out: &mut Vec<u8>) {
    if modes.focus_in_out {
        out.extend_from_slice(if focused { b"\x1b[I" } else { b"\x1b[O" });
    }
}
