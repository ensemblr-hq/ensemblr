//! Keys as X keysyms, which the `RemoteDesktop` portal and libei both take.

/// A key chord Claude asked for, such as `ctrl+shift+t` or `Return`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chord {
    /// The keysyms to press in order, then release in reverse.
    pub keysyms: Vec<u32>,
}

/// Why a chord didn't parse. The message is for Claude.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ChordError(String);

const CONTROL: u32 = 0xffe3;
const SHIFT: u32 = 0xffe1;
const ALT: u32 = 0xffe9;
const SUPER: u32 = 0xffeb;
const RETURN: u32 = 0xff0d;
const TAB: u32 = 0xff09;
const F1: u32 = 0xffbe;

/// Named keys, lowercase, and their keysyms.
const NAMED: [(&str, u32); 31] = [
    ("ctrl", CONTROL),
    ("control", CONTROL),
    ("shift", SHIFT),
    ("alt", ALT),
    ("super", SUPER),
    ("meta", SUPER),
    ("win", SUPER),
    ("cmd", SUPER),
    ("return", RETURN),
    ("enter", RETURN),
    ("tab", TAB),
    ("escape", 0xff1b),
    ("esc", 0xff1b),
    ("backspace", 0xff08),
    ("delete", 0xffff),
    ("del", 0xffff),
    ("insert", 0xff63),
    ("home", 0xff50),
    ("end", 0xff57),
    ("page_up", 0xff55),
    ("pageup", 0xff55),
    ("page_down", 0xff56),
    ("pagedown", 0xff56),
    ("left", 0xff51),
    ("up", 0xff52),
    ("right", 0xff53),
    ("down", 0xff54),
    ("space", 0x20),
    ("plus", 0x2b),
    ("menu", 0xff67),
    ("print", 0xff61),
];

/// The most keys one chord may hold.
const MAX_CHORD: usize = 6;

/// Parses a chord: key names or single characters joined by `+`, matched
/// without regard to case, such as `ctrl+c`, `alt+Tab` or `F5`.
///
/// # Errors
///
/// A [`ChordError`] naming the part that isn't a key.
pub fn parse_chord(chord: &str) -> Result<Chord, ChordError> {
    let parts: Vec<&str> = chord.split('+').map(str::trim).collect();
    if parts.iter().any(|part| part.is_empty()) {
        return Err(ChordError(format!(
            "{chord:?} isn't a key chord. Join key names with +, such as ctrl+c; write plus for the + key."
        )));
    }
    if parts.len() > MAX_CHORD {
        return Err(ChordError(format!(
            "A chord can hold at most {MAX_CHORD} keys."
        )));
    }
    let keysyms = parts
        .iter()
        .map(|part| {
            key(part).ok_or_else(|| {
                ChordError(format!(
                    "{part:?} isn't a key. Use a single character, F1 to F12, or a name such as \
                     ctrl, shift, alt, super, Return, Tab, Escape, BackSpace, Delete, Home, End, \
                     Page_Up, Page_Down, Left, Up, Right, Down or space."
                ))
            })
        })
        .collect::<Result<_, _>>()?;
    Ok(Chord { keysyms })
}

/// The keysym of one part of a chord.
fn key(part: &str) -> Option<u32> {
    let mut characters = part.chars();
    if let (Some(character), None) = (characters.next(), characters.next()) {
        return for_char(character);
    }
    let name = part.to_ascii_lowercase();
    if let Some(number) = name.strip_prefix('f')
        && let Ok(number) = number.parse::<u32>()
        && (1..=12).contains(&number)
    {
        return Some(F1 + number - 1);
    }
    NAMED
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, keysym)| *keysym)
}

/// The keysym that types `character`, or `None` for a control character
/// with no key of its own.
#[must_use]
pub fn for_char(character: char) -> Option<u32> {
    let code = u32::from(character);
    match character {
        '\n' => Some(RETURN),
        '\t' => Some(TAB),
        // Latin-1's printable characters are their own keysyms.
        ' '..='~' | '\u{a0}'..='\u{ff}' => Some(code),
        _ if character.is_control() => None,
        // Every other character has the Unicode keysym 0x0100_0000 + code.
        _ => Some(0x0100_0000 + code),
    }
}

#[cfg(test)]
mod tests {
    use super::{for_char, parse_chord};

    #[test]
    fn a_chord_presses_its_modifiers_then_its_key() {
        assert_eq!(
            parse_chord("ctrl+shift+t").unwrap().keysyms,
            [0xffe3, 0xffe1, u32::from('t')]
        );
        assert_eq!(parse_chord("Return").unwrap().keysyms, [0xff0d]);
        assert_eq!(parse_chord("alt+Tab").unwrap().keysyms, [0xffe9, 0xff09]);
        assert_eq!(parse_chord("F5").unwrap().keysyms, [0xffc2]);
        assert_eq!(parse_chord("ctrl+plus").unwrap().keysyms, [0xffe3, 0x2b]);
    }

    #[test]
    fn a_chord_that_names_no_key_is_refused() {
        for chord in ["", "ctrl+", "hyper+x", "F13", "ctrl++"] {
            assert!(parse_chord(chord).is_err(), "{chord:?}");
        }
    }

    #[test]
    fn text_maps_to_latin_1_or_unicode_keysyms() {
        assert_eq!(for_char('a'), Some(0x61));
        assert_eq!(for_char('é'), Some(0xe9));
        assert_eq!(for_char('€'), Some(0x0100_20ac));
        assert_eq!(for_char('\n'), Some(0xff0d));
        assert_eq!(for_char('\u{7}'), None);
    }
}
