//! The Hotkeys pane of Settings: the global shortcuts, the
//! key that sends from a composer, and the in-app shortcuts with a recorder
//! to rebind each (ADR 0040).
//!
//! The recorder takes the next keystroke before GPUI matches it to a
//! binding (`App::intercept_keystrokes`), so recording a key that is
//! already a shortcut, Ctrl+Q (⌘Q on macOS) included, doesn't run it. It gives up when
//! the pane loses the keyboard, on a click anywhere else, and when Settings
//! moves to another section or closes.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::command_chip;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::parts::{caps_of_trigger, group, key_caps, note, row, section};
use crate::command::UiCommand;
use crate::hotkey::{OFF_SWITCH, SHORTCUTS, Shortcut};
use crate::model::shortcuts::{Command, KeyStyle, Keys, Modifiers, SendKey, Shortcuts};
use crate::model::status::Hotkey;
use crate::state::app::AppState;
use crate::state::shortcuts::{self, ShortcutsModel};
use crate::ui::parts::{brand, muted};
use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;
use ensemblr_ui::settings_parts::choices::{Choice, RadioFocus, Radios, radios};

/// What the recorder says while it waits.
const RECORDING: Msg = msg("settings-hotkeys-recording");

/// What it says of a key that can't be a shortcut, naming the modifiers as
/// `style`'s keyboards do.
const fn needs_modifier(style: KeyStyle) -> Msg {
    match style {
        KeyStyle::Linux => msg("settings-hotkeys-needs-modifier-linux"),
        KeyStyle::Mac => msg("settings-hotkeys-needs-modifier-mac"),
    }
}

/// What an unbound global shortcut shows.
const NOT_SET: Msg = msg("settings-hotkeys-not-set");

/// What a global shortcut says when its keys change only in the desktop.
const CHANGE_IN_DESKTOP: Msg = msg("settings-hotkeys-change-in-desktop");

/// What the Quick panel's shortcut says on macOS when it couldn't be
/// registered.
const KEYS_TAKEN: Msg = msg("settings-hotkeys-keys-taken");

/// The same for a shortcut other than the Quick panel's, which the menu-bar
/// icon doesn't open.
const KEYS_TAKEN_OTHER: Msg = msg("settings-hotkeys-keys-taken-other");

/// The line under the heading of the global shortcuts, on a Mac when `mac`.
const fn global_line(mac: bool) -> Msg {
    if mac {
        msg("settings-hotkeys-global-line-mac")
    } else {
        msg("settings-hotkeys-global-line")
    }
}

/// What the row of `shortcut` says when another app holds its keys, which
/// only macOS tells apart, so `None` unless `mac`.
fn taken_note(mac: bool, hotkey: &Hotkey, shortcut: &Shortcut) -> Option<Msg> {
    let taken = match hotkey {
        Hotkey::Unavailable { .. } => true,
        Hotkey::Bound { .. } => hotkey.trigger(shortcut.id).is_none_or(str::is_empty),
        Hotkey::Starting | Hotkey::Off => false,
    };
    (mac && taken).then(|| {
        if shortcut.command == UiCommand::ToggleQuickPanel {
            KEYS_TAKEN
        } else {
            KEYS_TAKEN_OTHER
        }
    })
}

/// The Hotkeys pane.
pub(crate) struct HotkeysPane {
    app: Entity<AppState>,
    /// The app's shortcuts; `None` only where the app never set them up.
    shortcuts: Option<Entity<ShortcutsModel>>,
    recording: Option<Recording>,
    /// The pane's keyboard, which the recorder holds while it waits.
    focus: FocusHandle,
    /// The send key radios' one Tab stop.
    send_key_focus: RadioFocus,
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
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let shortcuts = shortcuts::shortcuts(cx);
        let focus = cx.focus_handle();
        let mut subscriptions = vec![
            cx.observe(&app, |_, _, cx| cx.notify()),
            // Keys pressed elsewhere aren't meant for the recorder.
            cx.on_blur(&focus, window, |this, _, cx| this.stop_recording(cx)),
        ];
        if let Some(shortcuts) = &shortcuts {
            subscriptions.push(cx.observe(shortcuts, |_, _, cx| cx.notify()));
        }
        Self {
            app,
            shortcuts,
            recording: None,
            focus,
            send_key_focus: RadioFocus::new(cx),
            _subscriptions: subscriptions,
        }
    }

    /// The command whose keystroke is being recorded, if any.
    #[cfg(test)]
    pub(crate) fn recording(&self) -> Option<Command> {
        self.recording.as_ref().map(|recording| recording.command)
    }

    /// The send key radios' Tab stop.
    #[cfg(test)]
    pub(crate) fn send_key_focus(&self) -> &FocusHandle {
        self.send_key_focus.handle()
    }

    /// Gives up waiting for a keystroke, keeping the old shortcut.
    pub(crate) fn stop_recording(&mut self, cx: &mut Context<'_, Self>) {
        if self.recording.take().is_some() {
            cx.notify();
        }
    }

    fn current(&self, cx: &App) -> Shortcuts {
        self.shortcuts
            .as_ref()
            .map_or_else(Shortcuts::default, |model| {
                model.read(cx).shortcuts().clone()
            })
    }

    /// Waits for the keystroke `command` should have, in `window`, with the
    /// pane holding the keyboard.
    pub(crate) fn record(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        window.focus(&self.focus, cx);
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

    /// Runs `change` on the shortcuts model, when the app set one up.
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
        let app = self.app.read(cx);
        let hotkey = app.hotkey().clone();
        let failure = app.hotkey_settings_failure().map(str::to_owned);
        let rows = SHORTCUTS
            .iter()
            .enumerate()
            .map(|(index, shortcut)| global_row(index, shortcut, &hotkey, failure.as_deref(), cx))
            .collect();
        section(
            msg("settings-hotkeys-global-title").get(),
            Some(global_line(shortcuts::key_style(cx) == KeyStyle::Mac).get()),
            group(rows, cx),
            cx,
        )
    }

    /// The two send keys to choose from.
    fn send_key_section(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let current = self.current(cx).send_key();
        let style = shortcuts::key_style(cx);
        let choices = SendKey::ALL
            .iter()
            .map(|key| Choice {
                label: key.label_in(style).into(),
                detail: key.detail_in(style).into(),
                enabled: true,
            })
            .collect();
        let pane = cx.entity().downgrade();
        let list = Radios {
            id: "send-key",
            focus: &self.send_key_focus,
            chosen: SendKey::ALL.iter().position(|key| *key == current),
            locked: false,
        };
        let body = radios(
            list,
            choices,
            move |index, _, cx| {
                let Some(key) = SendKey::ALL.get(index).copied() else {
                    return;
                };
                let _gone = pane.update(cx, |pane, cx| {
                    pane.update_shortcuts(cx, |model, cx| model.set_send_key(key, cx));
                });
            },
            window,
            cx,
        );
        section(
            msg("settings-hotkeys-send-title").get(),
            Some(msg("settings-hotkeys-send-line").get()),
            body,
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
                    .dense()
                    .outline()
                    .icon(gpui::assets::IconName::Undo2)
                    .label(msg("settings-hotkeys-reset-all"))
                    .disabled(!shortcuts.any_changed())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.update_shortcuts(cx, ShortcutsModel::reset_all);
                    })),
            ),
        );
        section(
            msg("settings-hotkeys-in-app-title").get(),
            Some(msg("settings-hotkeys-in-app-line").get()),
            body,
            cx,
        )
    }

    /// One in-app command: its label, its keys or the recorder, and Reset.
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
        let keys_button = Button::new(("record", index)).dense().map(|button| {
            if recording.is_some() {
                button
                    .outline()
                    .border_color(brand(cx))
                    .text_color(brand(cx))
                    .label(RECORDING)
            } else {
                // No padding on the right, so the caps end where the
                // global shortcuts' buttons do.
                button
                    .ghost()
                    .pr_0()
                    .tip(tr_with(
                        "settings-hotkeys-change-for",
                        &[("command", command.label().into())],
                    ))
                    .child(key_caps(&shortcuts.keys(command).caps(), cx))
            }
        });
        let control = h_flex()
            .gap_1()
            .when(!shortcuts.is_default(command), |control| {
                control.child(
                    Button::new(("reset", index))
                        .dense()
                        .ghost()
                        .icon(gpui::assets::IconName::Undo2)
                        .tip(tr_with(
                            "settings-hotkeys-back-to",
                            &[("keys", command.default_keys().to_string().into())],
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.update_shortcuts(cx, |model, cx| model.reset(command, cx));
                        })),
                )
            })
            .child(
                div()
                    .when(recording.is_some(), |recorder| {
                        // A click anywhere else gives up.
                        recorder.on_mouse_down_out(
                            cx.listener(|this, _, _, cx| this.stop_recording(cx)),
                        )
                    })
                    .child(
                        keys_button.on_click(cx.listener(move |this, _, window, cx| {
                            if this.recording.is_none() {
                                this.record(command, window, cx);
                            }
                        })),
                    ),
            )
            .into_any_element();
        let below = if recording.is_some_and(|recording| recording.refused) {
            Some(note(needs_modifier(shortcuts::key_style(cx)), cx).into_any_element())
        } else {
            shortcuts
                .clash(command)
                .map(|clash| warning(clash.message(), cx))
        };
        row(
            command.label(),
            command.description().map(SharedString::from),
            control,
            below,
            cx,
        )
    }
}

/// A global shortcut: its keys and the button that changes them, or how to
/// bind it by hand. Once the desktop's settings for them failed to open,
/// `failure` says why and the row says to change them there instead. On macOS
/// the app registers the keys itself, so there are no desktop settings to
/// send the user to, and a shortcut without keys says another app has them. `index` numbers the row's button and `cx` reads the
/// theme.
fn global_row(
    index: usize,
    shortcut: &Shortcut,
    hotkey: &Hotkey,
    failure: Option<&str>,
    cx: &Context<'_, HotkeysPane>,
) -> AnyElement {
    let mac = shortcuts::key_style(cx) == KeyStyle::Mac;
    let (control, below): (AnyElement, Option<AnyElement>) = match hotkey {
        Hotkey::Starting => (
            muted(msg("settings-hotkeys-setting-up"), cx).into_any_element(),
            None,
        ),
        Hotkey::Bound { configurable, .. } => {
            let keys = hotkey.trigger(shortcut.id).unwrap_or_default();
            let shown = if keys.is_empty() {
                muted(NOT_SET, cx).into_any_element()
            } else {
                key_caps(&caps_of_trigger(keys), cx).into_any_element()
            };
            let can_change = *configurable && failure.is_none();
            let control = h_flex()
                .gap_2()
                .child(shown)
                .when(can_change, |control| {
                    control.child(
                        Button::new(("change-global", index))
                            .dense()
                            .outline()
                            .label(msg("settings-hotkeys-change"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.update(cx, AppState::configure_hotkey);
                            })),
                    )
                })
                .into_any_element();
            let below = match failure {
                Some(failure) => Some(
                    v_flex()
                        .gap_1()
                        .child(warning(
                            tr_with(
                                "settings-hotkeys-settings-failed",
                                &[("failure", failure.into())],
                            ),
                            cx,
                        ))
                        .child(note(CHANGE_IN_DESKTOP, cx))
                        .into_any_element(),
                ),
                None if mac => {
                    taken_note(mac, hotkey, shortcut).map(|line| note(line, cx).into_any_element())
                }
                None => (!configurable).then(|| note(CHANGE_IN_DESKTOP, cx).into_any_element()),
            };
            (control, below)
        }
        Hotkey::Unavailable { .. } if mac => (
            muted(NOT_SET, cx).into_any_element(),
            taken_note(mac, hotkey, shortcut).map(|line| note(line, cx).into_any_element()),
        ),
        Hotkey::Unavailable { .. } => (
            muted(NOT_SET, cx).into_any_element(),
            Some(bind_by_hand(index, shortcut.fallback, cx)),
        ),
        Hotkey::Off => (
            muted(msg("settings-hotkeys-off"), cx).into_any_element(),
            Some(
                note(
                    tr_with(
                        "settings-hotkeys-turned-off",
                        &[("switch", OFF_SWITCH.into())],
                    ),
                    cx,
                )
                .into_any_element(),
            ),
        ),
    };
    row(shortcut.label(mac), None, control, below, cx)
}

/// Returns how to bind a global shortcut where the desktop has no portal: the
/// `command` to bind, in a command box whose ids come from `index`. `cx` reads
/// the theme.
fn bind_by_hand(index: usize, command: &'static str, cx: &App) -> AnyElement {
    v_flex()
        .gap_1()
        .child(note(msg("settings-hotkeys-bind-by-hand"), cx))
        .child(command_chip(("copy-command", index), command, cx))
        .into_any_element()
}

/// A clash, in the warning colour.
fn warning(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .text_small()
        .text_color(cx.theme().warning)
        .child(Icon::new(IconName::TriangleAlert).xsmall().flex_none())
        .child(div().flex_1().min_w_0().child(message.into()))
        .into_any_element()
}

impl Render for HotkeysPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("hotkeys")
            .track_focus(&self.focus)
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(self.global_section(cx))
            .child(self.send_key_section(window, cx))
            .child(self.in_app_section(cx))
    }
}

#[cfg(test)]
mod tests;
