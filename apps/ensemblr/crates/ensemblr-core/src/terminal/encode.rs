//! Input as the bytes a program reads from its terminal, by the public
//! xterm control-sequence rules (plan §3.2), against the modes the grid
//! has when the input arrives. Phase 9, Builder B.

use super::frame::Modes;
use super::input::{Key, Mods, MouseInput};

/// Appends what `key` with the modifiers `held` sends: `Ctrl+<letter>` its control
/// byte, `Alt+x` `ESC x`, the arrows `ESC [ A` or, in `app_cursor` mode
/// with no modifier, `ESC O A`, and with modifiers `ESC [ 1 ; m A`.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn key(key: Key, held: Mods, modes: Modes, out: &mut Vec<u8>) {
    let _ = (key, held, modes, out);
    unimplemented!("phase 9, Builder B")
}

/// Appends a paste of `text`: bracketed with every `ESC` taken out when
/// the program asked for `bracketed_paste`, so a paste can't end the
/// bracket early; otherwise with `\r\n` and `\n` as `\r`.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn paste(text: &str, modes: Modes, out: &mut Vec<u8>) {
    let _ = (text, modes, out);
    unimplemented!("phase 9, Builder B")
}

/// Appends `input` in the program's mouse format. `false`, with nothing
/// appended, when the program doesn't report that event.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn mouse(input: &MouseInput, modes: Modes, out: &mut Vec<u8>) -> bool {
    let _ = (input, modes, out);
    unimplemented!("phase 9, Builder B")
}

/// Appends `ESC [ I` or `ESC [ O` when the program asked for focus
/// reports.
#[expect(clippy::unimplemented, reason = "phase 9 step 0: Builder B implements")]
pub fn focus(focused: bool, modes: Modes, out: &mut Vec<u8>) {
    let _ = (focused, modes, out);
    unimplemented!("phase 9, Builder B")
}
