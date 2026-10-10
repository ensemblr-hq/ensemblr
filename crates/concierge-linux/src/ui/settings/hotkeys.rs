//! The Hotkeys pane of Settings: the global shortcuts the desktop owns, the
//! key that sends from a composer, and the in-app shortcuts with a recorder
//! to rebind each (ADR 0040).
//!
//! The recorder takes the next keystroke before GPUI matches it to a
//! binding (`App::intercept_keystrokes`), so recording a key that is
//! already a shortcut, Ctrl+Q included, doesn't run it.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Entity, IntoElement, Keystroke, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::radio::{Radio, RadioGroup};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::parts::{caps_of_trigger, group, key_caps, note, row, section};
use crate::hotkey::{OFF_SWITCH, SHORTCUTS, Shortcut};
use crate::model::shortcuts::{Command, Keys, Modifiers, SendKey, Shortcuts};
use crate::model::status::Hotkey;
use crate::state::app::AppState;
use crate::state::shortcuts::{self, ShortcutsModel};
use crate::ui::parts::{brand, muted};

/// What the recorder says while it waits.
const RECORDING: &str = "Press the new shortcut · Esc cancels";

/// What it says of a key that can't be a shortcut.
const NEEDS_MODIFIER: &str = "Hold Ctrl, Alt or Super with the key, or use an F key.";

/// The Hotkeys pane.
pub(crate) struct HotkeysPane {
    app: Entity<AppState>,
    /// The app's shortcuts; `None` only where the app never set them up.
    shortcuts: Option<Entity<ShortcutsModel>>,
    recording: Option<Recording>,
    _subscriptions: Vec<Subscription>,
}

/// A command whose new keystroke the recorder waits for.
struct Recording {
    command: Command,
    /// The last key pressed couldn't be a shortcut.
    refused: bool,
    /// Takes the keystrokes while it waits.
    _intercept: Subscription,
}

impl HotkeysPane {
    pub(crate) fn new(
        app: Entity<AppState>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let shortcuts = shortcuts::shortcuts(cx);
        let mut subscriptions = vec![cx.observe(&app, |_, _, cx| cx.notify())];
        if let Some(shortcuts) = &shortcuts {
            subscriptions.push(cx.observe(shortcuts, |_, _, cx| cx.notify()));
        }
        Self {
            app,
            shortcuts,
            recording: None,
            _subscriptions: subscriptions,
        }
    }

    /// The command whose keystroke is being recorded, if any.
    #[cfg(test)]
    pub(crate) fn recording(&self) -> Option<Command> {
        self.recording.as_ref().map(|recording| recording.command)
    }

    fn current(&self, cx: &App) -> Shortcuts {
        self.shortcuts
            .as_ref()
            .map_or_else(Shortcuts::default, |model| {
                model.read(cx).shortcuts().clone()
            })
    }

    /// Waits for the keystroke `command` should have, in `window`.
    pub(crate) fn record(&mut self, command: Command, window: &Window, cx: &mut Context<'_, Self>) {
        let here = window.window_handle();
        let pane = cx.entity().downgrade();
        let intercept = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != here {
                return;
            }
            let taken = pane
                .update(cx, |pane, cx| pane.recorded(&event.keystroke, cx))
                .unwrap_or(false);
            if taken {
                cx.stop_propagation();
            }
        });
        self.recording = Some(Recording {
            command,
            refused: false,
            _intercept: intercept,
        });
        cx.notify();
    }

    /// Takes `keystroke` for the command being recorded. Esc gives up, a
    /// key that can't be a shortcut is refused, and a modifier pressed
    /// alone is let through. True when the keystroke was the recorder's.
    fn recorded(&mut self, keystroke: &Keystroke, cx: &mut Context<'_, Self>) -> bool {
        let Some(recording) = &mut self.recording else {
            return false;
        };
        let held = &keystroke.modifiers;
        if keystroke.key == "escape" && held.number_of_modifiers() == 0 {
            self.recording = None;
            cx.notify();
            return true;
        }
        let modifiers = Modifiers {
            ctrl: held.control,
            alt: held.alt,
            shift: held.shift,
            super_key: held.platform,
        };
        let Some(keys) = Keys::pressed(modifiers, &keystroke.key) else {
            return false;
        };
        if !keys.recordable() {
            recording.refused = true;
            cx.notify();
            return true;
        }
        let command = recording.command;
        self.recording = None;
        if let Some(model) = &self.shortcuts {
            model.update(cx, |model, cx| model.rebind(command, keys, cx));
        }
        cx.notify();
        true
    }

    fn update_shortcuts(
        &self,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut ShortcutsModel, &mut Context<'_, ShortcutsModel>),
    ) {
        if let Some(model) = &self.shortcuts {
            model.update(cx, change);
        }
    }

    /// One row per global shortcut, with its keys or how to bind it.
    fn global_section(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let hotkey = self.app.read(cx).hotkey().clone();
        let rows = SHORTCUTS
            .iter()
            .enumerate()
            .map(|(index, shortcut)| global_row(index, shortcut, &hotkey, cx))
            .collect();
        section(
            "Global shortcuts",
            Some("Your desktop owns these keys. They work from any app while Concierge runs."),
            group(rows, cx),
            cx,
        )
    }

    /// The two send keys to choose from.
    fn send_key_section(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let current = self.current(cx).send_key();
        let selected = SendKey::ALL.iter().position(|key| *key == current);
        let pane = cx.entity().downgrade();
        let choices = RadioGroup::vertical("send-key")
            .selected_index(selected)
            .on_click(move |index, _, cx| {
                let Some(key) = SendKey::ALL.get(*index).copied() else {
                    return;
                };
                let _gone = pane.update(cx, |pane, cx| {
                    pane.update_shortcuts(cx, |model, cx| model.set_send_key(key, cx));
                });
            })
            .children(SendKey::ALL.map(|key| {
                Radio::new(key.id())
                    .label(key.label())
                    .child(note(key.detail(), cx))
            }));
        section(
            "Send messages with",
            Some("In the Main window and in the Quick panel."),
            group(
                vec![div().px_3().py_3().child(choices).into_any_element()],
                cx,
            ),
            cx,
        )
    }

    /// One row per command, then Reset all.
    fn in_app_section(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let shortcuts = self.current(cx);
        let rows = Command::ALL
            .into_iter()
            .enumerate()
            .map(|(index, command)| self.command_row(index, command, &shortcuts, cx))
            .collect();
        let body = v_flex().gap_3().child(group(rows, cx)).child(
            h_flex().child(
                Button::new("reset-all-shortcuts")
                    .small()
                    .outline()
                    .icon(gpui::assets::IconName::Undo2)
                    .label("Reset all to defaults")
                    .disabled(!shortcuts.any_changed())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.update_shortcuts(cx, ShortcutsModel::reset_all);
                    })),
            ),
        );
        section(
            "In-app shortcuts",
            Some("Click a shortcut, or press Enter on it, then press the new keys."),
            body,
            cx,
        )
    }

    fn command_row(
        &self,
        index: usize,
        command: Command,
        shortcuts: &Shortcuts,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let recording = self
            .recording
            .as_ref()
            .filter(|recording| recording.command == command);
        let keys_button = Button::new(("record", index)).small().map(|button| {
            if recording.is_some() {
                button
                    .outline()
                    .border_color(brand())
                    .text_color(brand())
                    .label(RECORDING)
            } else {
                button
                    .ghost()
                    .tooltip(format!("Change the shortcut for {}", command.label()))
                    .child(key_caps(shortcuts.keys(command).caps(), cx))
            }
        });
        let control = h_flex()
            .gap_1()
            .when(!shortcuts.is_default(command), |control| {
                control.child(
                    Button::new(("reset", index))
                        .xsmall()
                        .ghost()
                        .icon(gpui::assets::IconName::Undo2)
                        .tooltip(format!("Back to {}", command.default_keys()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.update_shortcuts(cx, |model, cx| model.reset(command, cx));
                        })),
                )
            })
            .child(
                keys_button.on_click(cx.listener(move |this, _, window, cx| {
                    if this.recording.is_none() {
                        this.record(command, window, cx);
                    }
                })),
            )
            .into_any_element();
        let below = if recording.is_some_and(|recording| recording.refused) {
            Some(note(NEEDS_MODIFIER, cx).into_any_element())
        } else {
            shortcuts
                .clash(command)
                .map(|clash| warning(clash.message(), cx))
        };
        row(
            command.label(),
            Some(command.description().into()),
            control,
            below,
            cx,
        )
    }
}

/// A global shortcut: its keys and the button that changes them, or how to
/// bind it by hand.
fn global_row(
    index: usize,
    shortcut: &Shortcut,
    hotkey: &Hotkey,
    cx: &Context<'_, HotkeysPane>,
) -> AnyElement {
    let (control, below): (AnyElement, Option<AnyElement>) = match hotkey {
        Hotkey::Starting => (muted("Setting up…", cx).into_any_element(), None),
        Hotkey::Bound { configurable, .. } => {
            let keys = hotkey.trigger(shortcut.id).unwrap_or_default();
            let shown = if keys.is_empty() {
                muted("Not set", cx).into_any_element()
            } else {
                key_caps(caps_of_trigger(keys), cx).into_any_element()
            };
            let control = h_flex()
                .gap_2()
                .child(shown)
                .when(*configurable, |control| {
                    control.child(
                        Button::new(("change-global", index))
                            .small()
                            .outline()
                            .label("Change…")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::configure_hotkey);
                            })),
                    )
                })
                .into_any_element();
            let below = (!configurable).then(|| {
                note("Change it in your desktop's keyboard settings.", cx).into_any_element()
            });
            (control, below)
        }
        Hotkey::Unavailable { .. } => (
            muted("Not bound", cx).into_any_element(),
            Some(bind_by_hand(index, shortcut.fallback, cx)),
        ),
        Hotkey::Off => (
            muted("Off", cx).into_any_element(),
            Some(note(format!("Turned off by {OFF_SWITCH}."), cx).into_any_element()),
        ),
    };
    row(shortcut.description, None, control, below, cx)
}

/// How to bind a global shortcut where the desktop has no portal: the
/// command to bind, and a button that copies it.
fn bind_by_hand(index: usize, command: &'static str, cx: &App) -> AnyElement {
    v_flex()
        .gap_1p5()
        .child(note(
            "Bind this command to a key in your desktop's settings:",
            cx,
        ))
        .child(
            h_flex()
                .gap_1()
                .child(
                    div()
                        .px_2()
                        .py_1()
                        .rounded(cx.theme().radius)
                        .bg(cx.theme().secondary)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_xs()
                        .child(command),
                )
                .child(
                    Button::new(("copy-command", index))
                        .small()
                        .ghost()
                        .icon(IconName::Copy)
                        .tooltip("Copy the command")
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(command.to_owned()));
                        }),
                ),
        )
        .into_any_element()
}

/// A clash, in the warning colour.
fn warning(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    h_flex()
        .gap_1p5()
        .text_xs()
        .text_color(cx.theme().warning)
        .child(Icon::new(IconName::TriangleAlert).xsmall())
        .child(message.into())
        .into_any_element()
}

impl Render for HotkeysPane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(self.global_section(cx))
            .child(self.send_key_section(cx))
            .child(self.in_app_section(cx))
    }
}

#[cfg(test)]
mod tests;
