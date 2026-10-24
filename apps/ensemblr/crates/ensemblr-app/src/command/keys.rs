//! The key bindings, from the table (phase 7, Builder B): `Keys::Global`
//! with no key context, `Keys::Context` in its own. A binding with no
//! context outranks the same chord in one (`docs/gpui.md` §Shortcuts), so
//! a test holds that no global chord shadows a context chord.

use gpui::App;

/// Binds every command's keys. The start calls it once, after the menu
/// bar's.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn bind(cx: &mut App) {
    let _ = cx;
    unimplemented!("phase 7, Builder B")
}
