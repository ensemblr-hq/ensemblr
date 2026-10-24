//! The key bindings, from the table (phase 7, Builder B): `Keys::Global`
//! with no key context, `Keys::Context` in its own. A binding with no
//! context outranks the same chord in one (`docs/gpui.md` §Shortcuts), so
//! a test holds that no global chord shadows a context chord.

use gpui::{App, DummyKeyboardMapper, KeyBinding, KeyBindingContextPredicate};

use super::{Command, Keys, action, all};

/// Binds every command's keys. The start calls it once, after the menu
/// bar's.
pub(crate) fn bind(cx: &mut App) {
    cx.bind_keys(all().filter_map(binding));
}

/// `command`'s binding, if it has keys. A chord or a context that doesn't
/// parse is a bug in the table, which a test catches; here it binds
/// nothing rather than stop the app.
fn binding(command: &Command) -> Option<KeyBinding> {
    let (chord, context) = match command.keys {
        Keys::None => return None,
        Keys::Global(_) | Keys::Platform { .. } => (command.keys.global()?, None),
        Keys::Context(context, chord) => (chord, Some(context)),
    };
    let predicate = match context {
        Some(context) => Some(
            KeyBindingContextPredicate::parse(context)
                .inspect_err(
                    |error| tracing::error!(%error, context, "a key context doesn't parse"),
                )
                .ok()?
                .into(),
        ),
        None => None,
    };
    KeyBinding::load(
        chord,
        action(command.id),
        predicate,
        false,
        None,
        &DummyKeyboardMapper,
    )
    .inspect_err(|error| tracing::error!(%error, chord, "a chord doesn't parse"))
    .ok()
}

#[cfg(test)]
mod tests {
    use super::binding;
    use crate::command::{Keys, all};

    #[test]
    fn every_chord_and_context_parses() {
        for command in all() {
            if command.keys != Keys::None {
                assert!(binding(command).is_some(), "{:?}", command.id);
            }
        }
    }
}
