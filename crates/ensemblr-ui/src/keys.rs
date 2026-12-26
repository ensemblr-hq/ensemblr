//! How both apps write a key chord for a person to read: ⌘ ⌥ ⇧ on macOS,
//! Ctrl Alt Shift on Linux. A snapshot sets [`KeyStyle`] from the chrome it
//! draws, so a Linux band never shows ⌘ because the build machine is a Mac.

use gpui::{Action, App, Global, KeyBinding, KeyBindingContextPredicate};

/// Whether keycaps are drawn as macOS draws them, where it isn't this
/// platform's own way: the snapshots of the other platform's chrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyStyle {
    /// ⌘ ⌥ ⇧ rather than Ctrl Alt Shift.
    pub mac: bool,
}

impl Global for KeyStyle {}

/// Whether to draw the Mac's keycaps: the [`KeyStyle`] when one is set,
/// else this platform's.
#[must_use]
pub fn mac(cx: &App) -> bool {
    cx.try_global::<KeyStyle>()
        .map_or(cfg!(target_os = "macos"), |style| style.mac)
}

/// `keys` bound to `action` in `context`, with `secondary-` read as ⌘ on
/// macOS and Ctrl elsewhere. `KeyBinding::new` parses without the platform
/// since gpui-pre 0.3.10 and panics on `secondary-`; `KeyBinding::load` asks
/// the platform. `None`, logged, when GPUI refuses the chord or the context.
#[must_use]
pub fn binding<A: Action>(
    keys: &str,
    action: A,
    context: Option<&str>,
    cx: &App,
) -> Option<KeyBinding> {
    load(keys, Box::new(action), context, cx)
}

/// Each of `chords` bound to its action in `context`, as [`binding`] binds
/// one; a chord GPUI refuses is left out and logged. For `cx.bind_keys`.
#[must_use]
pub fn bindings<const N: usize>(
    context: &str,
    chords: [(&str, Box<dyn Action>); N],
    cx: &App,
) -> Vec<KeyBinding> {
    chords
        .into_iter()
        .filter_map(|(keys, action)| load(keys, action, Some(context), cx))
        .collect()
}

/// The binding of the chord `keys` to `action` where `context` matches, or
/// anywhere without one. `None`, with the fault logged, when GPUI refuses
/// the chord or the context doesn't parse.
#[must_use]
pub fn load(
    keys: &str,
    action: Box<dyn Action>,
    context: Option<&str>,
    cx: &App,
) -> Option<KeyBinding> {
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
    KeyBinding::load(keys, action, predicate, false, None, cx)
        .inspect_err(|error| tracing::error!(%error, keys, "GPUI refused a key binding"))
        .ok()
}

/// `key` with the secondary modifier, as `mac` writes it: "⌘1", "Ctrl+1".
#[must_use]
pub fn secondary(key: &str, mac: bool) -> String {
    if mac {
        format!("⌘{key}")
    } else {
        format!("Ctrl+{key}")
    }
}

#[cfg(test)]
mod tests {
    use gpui::{NoAction, TestAppContext};

    use super::{binding, secondary};

    #[test]
    fn the_secondary_modifier_is_command_on_the_mac_and_ctrl_on_linux() {
        assert_eq!(secondary("1", true), "⌘1");
        assert_eq!(secondary("1", false), "Ctrl+1");
        assert_eq!(secondary("↵", false), "Ctrl+↵");
    }

    #[gpui::test]
    fn a_secondary_binding_takes_this_platforms_modifier(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let bound = binding("secondary-1", NoAction, Some("Picker"), cx)
                .expect("GPUI takes a secondary chord through the platform");
            let modifiers = bound.keystrokes()[0].inner().modifiers;
            assert_eq!(modifiers.platform, cfg!(target_os = "macos"));
            assert_eq!(modifiers.control, !cfg!(target_os = "macos"));
            assert!(binding("hyper-1", NoAction, None, cx).is_none());
            assert!(binding("1", NoAction, Some("Picker &&"), cx).is_none());
        });
    }
}
