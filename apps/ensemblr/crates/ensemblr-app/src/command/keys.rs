//! The key bindings, from the table (phase 7, Builder B): `Keys::Global`
//! with no key context, `Keys::Context` in its own. A binding with no
//! context outranks the same chord in one (`docs/gpui.md` §Shortcuts), so
//! a test holds that no global chord shadows a context chord.

use gpui::{Action, App, KeyBinding, KeyBindingContextPredicate};

use super::{Command, Keys, action, all};

/// A context chord's private target. Native menu items retain the command's
/// real action, which therefore has no context-only binding for AppKit to
/// display and claim globally.
#[derive(Debug, Clone, Copy, PartialEq, Eq, gpui::Action)]
#[action(namespace = ensemblr, no_json)]
struct ContextBinding {
    command: super::CommandId,
}

/// Binds every command's keys. The start calls it once, after the menu
/// bar's.
pub(crate) fn bind(cx: &mut App) {
    let bindings = all()
        .filter_map(|command| binding(command, cx))
        .collect::<Vec<_>>();
    cx.bind_keys(bindings);
    // The model picker's ⌘1…⌘9, deeper than the chat tabs' own.
    ensemblr_ui::model_picker::bind_keys(cx);
    ensemblr_ui::question::bind_keys(cx);
    cx.on_action(|forward: &ContextBinding, cx| {
        let command = forward.command;
        cx.defer(move |cx| cx.dispatch_action(action(command).as_ref()));
    });
}

/// `command`'s binding, if it has keys. A chord or a context that doesn't
/// parse is a bug in the table, which a test catches; here it binds
/// nothing rather than stop the app.
pub(super) fn binding(command: &Command, cx: &App) -> Option<KeyBinding> {
    let (chord, context, target): (&str, Option<&str>, Box<dyn Action>) = match command.keys {
        Keys::None => return None,
        Keys::Global(_) | Keys::Platform { .. } => {
            (command.keys.global()?, None, action(command.id))
        }
        Keys::Context(context, chord) => (
            chord,
            Some(context),
            Box::new(ContextBinding {
                command: command.id,
            }),
        ),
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
    KeyBinding::load(chord, target, predicate, false, None, cx)
        .inspect_err(|error| tracing::error!(%error, chord, "a chord doesn't parse"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::{ContextBinding, binding};
    use gpui::TestAppContext;

    use crate::command::{Keys, action, all};

    #[gpui::test]
    fn every_chord_and_context_parses(cx: &mut TestAppContext) {
        cx.update(|cx| {
            for command in all() {
                if command.keys != Keys::None {
                    assert!(binding(command, cx).is_some(), "{:?}", command.id);
                }
            }
        });
    }

    #[gpui::test]
    fn context_chords_target_forwarders_so_native_menus_get_no_accelerator(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| context_chords_target_forwarders(cx));
    }

    fn context_chords_target_forwarders(cx: &gpui::App) {
        for command in all() {
            let Some(binding) = binding(command, cx) else {
                continue;
            };
            match command.keys {
                Keys::Context(..) => assert!(binding.action().partial_eq(&ContextBinding {
                    command: command.id,
                })),
                Keys::Global(_) | Keys::Platform { .. } => {
                    assert!(binding.action().partial_eq(action(command.id).as_ref()));
                }
                Keys::None => unreachable!(),
            }
        }
    }
}
