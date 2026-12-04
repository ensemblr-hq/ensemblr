//! The General Settings group, Main window toasts, and busy restart dialog.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, ParentElement as _, Styled as _, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::dialog::DialogEntrance;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, h_flex, v_flex};

use crate::dialog::{Size, open_alert};
use crate::parts::Dense as _;
use crate::probe::Probe as _;
use crate::refresh::Refresh;
use crate::settings_parts::{dimmable_row, group, section};
use crate::toast::{Toast, Tone};
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

use super::copy::{blocked_version, busy, checked, feedback, preference_feedback, status};
use ensemblr_update_client::{Approval, Checked, Model, NoticeKey};
use ensemblr_update_client::{RunningWork, UpdateEndpoint, Updates};

/// The local General Settings section, including the managed or developer description.
pub fn settings<C: UpdateEndpoint>(controls: Option<&Entity<Updates<C>>>, cx: &App) -> AnyElement {
    settings_with(controls, false, cx, dimmable_row)
}

/// Lays out Updates with the app's own setting row and locks its switch when managed.
pub fn settings_with<C: UpdateEndpoint>(
    controls: Option<&Entity<Updates<C>>>,
    locked: bool,
    cx: &App,
    row: impl FnOnce(
        &'static str,
        Option<gpui::SharedString>,
        AnyElement,
        Option<AnyElement>,
        bool,
        &App,
    ) -> AnyElement,
) -> AnyElement {
    let offline = Model::default();
    let model = controls.map_or(&offline, |controls| controls.read(cx).model());
    let below = v_flex()
        .gap_2()
        .children(feedback(model).map(|text| {
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(text)
        }))
        .children(
            controls
                .and_then(|controls| action("updates-settings", controls, cx))
                .map(|action| h_flex().child(action)),
        )
        .into_any_element();
    let control = v_flex()
        .items_end()
        .gap_1()
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .children(check_button(controls, model))
                .children(automatic_switch(controls, model, locked)),
        )
        .children(preference_feedback(model).map(|text| {
            div()
                .probe("updates-preference-error")
                .max_w(px(240.))
                .text_small()
                .text_color(cx.theme().danger)
                .child(text)
        }))
        .into_any_element();
    let body = row(
        tr("ui-updates-automatic"),
        Some(status(model).into()),
        control,
        Some(below),
        !locked,
        cx,
    );
    section(tr("ui-updates-title"), None, group(vec![body], cx), cx)
        .probe("updates-settings")
        .into_any_element()
}

/// Builds the switch only for a snapshot with a local automatic-update preference.
fn automatic_switch<C: UpdateEndpoint>(
    controls: Option<&Entity<Updates<C>>>,
    model: &Model,
    locked: bool,
) -> Option<gpui::Div> {
    controls.zip(model.automatic()).map(|(controls, enabled)| {
        let controls = controls.clone();
        let label = tr("ui-updates-automatic");
        let installing = model.snapshot().is_some_and(|snapshot| {
            snapshot.state == ensemblr_base::update::UpdateState::Installing
        });
        div().debug_selector(|| "updates-switch".to_owned()).child(
            Switch::new("updates-automatic")
                .accessibility_label(label)
                .checked(enabled)
                .disabled(locked || model.busy() || installing)
                .on_click(move |enabled, _, cx| {
                    controls.update(cx, |updates, cx| updates.set_automatic(*enabled, cx));
                }),
        )
    })
}

/// The refresh button that checks for updates now, turning while a check
/// runs and disabled while [`Model::can_check`] refuses one. Built only
/// for a snapshot with a local automatic-update preference, from the
/// `controls` that hold `model`.
fn check_button<C: UpdateEndpoint>(
    controls: Option<&Entity<Updates<C>>>,
    model: &Model,
) -> Option<gpui::Div> {
    let controls = controls?.clone();
    model.automatic()?;
    let label = tr("ui-updates-check");
    let checking = model.checking();
    let idle = !checking && !model.can_check();
    Some(
        div().debug_selector(|| "updates-check".to_owned()).child(
            Refresh::new("updates-check", checking)
                .map(|button| {
                    button
                        .ghost()
                        .dense()
                        .accessibility_label(label)
                        .tip(label)
                        .disabled(idle)
                })
                .on_click(move |_, _, cx| {
                    controls.update(cx, Updates::check);
                }),
        ),
    )
}

/// The close button that dismisses the notice `key` from `controls`, with
/// its tip.
fn close<C: UpdateEndpoint>(
    controls: &Entity<Updates<C>>,
    key: NoticeKey,
) -> (Button, &'static str) {
    let dismiss = controls.clone();
    let button = Button::new("updates-dismiss").on_click(move |_, _, cx| {
        dismiss.update(cx, |updates, cx| updates.dismiss(key.clone(), cx));
    });
    (button, tr("ui-updates-dismiss"))
}

/// The update toast for a Main window while the model has a notice: the
/// ready or blocked release, a restart's result, or what the user's check
/// found, with Restart or the download link and a close button that
/// dismisses it until the notice changes. Reads `controls` with `cx`, so
/// the window drawing it redraws when the model changes. Returns nothing
/// while there is no notice; put the card in a [`crate::toast::stack`].
pub fn toast<C: UpdateEndpoint>(controls: &Entity<Updates<C>>, cx: &App) -> Option<AnyElement> {
    let model = controls.read(cx).model();
    let (state, key) = model.notice()?;
    if let (NoticeKey::Checked(_), Some(found)) = (&key, model.checked()) {
        return Some(
            Toast {
                id: "updates-checked",
                tone: if found == Checked::Failed {
                    Tone::Attention
                } else {
                    Tone::Info
                },
                title: checked(found).to_owned(),
                body: None,
                action: None,
                close: Some(close(controls, key)),
            }
            .render(cx),
        );
    }
    let status = status(model);
    let title = state.and_then(blocked_version);
    let feedback = feedback(model);
    let body = match (&title, feedback) {
        (Some(_), Some(feedback)) => Some(format!("{status} {feedback}")),
        (Some(_), None) => Some(status.clone()),
        (None, feedback) => feedback,
    };
    let attention = matches!(
        state,
        Some(ensemblr_base::update::UpdateState::Blocked { .. })
    ) || model.restart_feedback().is_some();
    Some(
        Toast {
            id: "updates-notice",
            tone: if attention {
                Tone::Attention
            } else {
                Tone::Info
            },
            title: title.unwrap_or(status),
            body,
            action: action("updates-notice", controls, cx),
            close: Some(close(controls, key)),
        }
        .render(cx),
    )
}

/// The toast that asks the user to quit and reopen the app, for a window
/// whose app found a newer daemon already running. It has nothing to close:
/// it lasts until the app restarts. Draws with the theme `cx` holds.
#[must_use]
pub fn reopen_toast(cx: &App) -> AnyElement {
    Toast {
        id: "updates-reopen",
        tone: Tone::Info,
        title: super::copy::reopen_label().to_owned(),
        body: None,
        action: None,
        close: None,
    }
    .render(cx)
}

/// Builds the Restart button, or the Download button that opens the exact
/// validated link, from the latest snapshot `controls` hold, read with `cx`;
/// `id` keys both. Each is disabled while the controls are busy. Returns
/// nothing when the snapshot offers neither.
fn action<C: UpdateEndpoint>(
    id: &'static str,
    controls: &Entity<Updates<C>>,
    cx: &App,
) -> Option<AnyElement> {
    let model = controls.read(cx).model();
    let locked = model.busy();
    if let Some(version) = model.ready().map(str::to_owned) {
        let controls = controls.clone();
        return Some(
            div()
                .debug_selector(move || format!("{id}-restart"))
                .child(
                    Button::new((ElementId::from(id), "restart"))
                        .outline()
                        .dense()
                        .label(tr("ui-updates-restart"))
                        .disabled(locked)
                        .on_click(move |_, window, cx| {
                            controls.update(cx, |updates, cx| {
                                updates.restart(version.clone(), window.window_handle(), cx);
                            });
                        }),
                )
                .into_any_element(),
        );
    }
    let url = model.download()?.to_owned();
    let controls = controls.clone();
    let label = tr("ui-updates-download");
    Some(
        div()
            .debug_selector(move || format!("{id}-download"))
            .child(
                Button::new((ElementId::from(id), "download"))
                    .outline()
                    .dense()
                    .label(label)
                    .accessibility_label(label)
                    .disabled(locked)
                    .on_click(move |_, _, cx| {
                        let model = controls.read(cx).model();
                        if !model.busy() && model.download() == Some(url.as_str()) {
                            cx.open_url(&url);
                        }
                    }),
            )
            .into_any_element(),
    )
}

/// Asks in the originating window before interrupting the counted work for `version`.
pub fn confirm<C: UpdateEndpoint>(
    controls: &WeakEntity<Updates<C>>,
    window: AnyWindowHandle,
    version: String,
    approval: Approval,
    work: RunningWork,
    cx: &mut App,
) {
    if !controls
        .upgrade()
        .is_some_and(|controls| controls.read(cx).model().approves(&version, approval.id()))
    {
        return;
    }
    let dialog = controls.clone();
    if window
        .update(cx, |_, native, cx| {
            let cancel_focus = cx.focus_handle().tab_stop(true);
            let first = cancel_focus.clone();
            let restart = cx.focus_handle().tab_stop(true);
            let owner = Rc::new(RefCell::new(None));
            let drawn = owner.clone();
            let visible = Cell::new(approval.id());
            open_alert(Size::Small, native, cx, move |alert, window, cx| {
                let state = dialog
                    .upgrade()
                    .and_then(|controls| controls.read(cx).model().question(approval.question()));
                if state.is_none()
                    && let Some(owner) = drawn.borrow().clone()
                {
                    close_expired_question(owner, window, cx);
                }
                let (shown, enabled) = state.unwrap_or((approval, false));
                let count_changed = enabled && visible.replace(shown.id()) != shown.id();
                if count_changed && let Some(owner) = drawn.borrow().clone() {
                    focus_new_question(owner, first.clone(), window, cx);
                }
                let restart_enabled = enabled && !count_changed;
                let cancel = dialog.clone();
                let keyboard = dialog.clone();
                let focus = restart.clone();
                let chosen = version.clone();
                let version = version.clone();
                alert
                    .confirm()
                    .entrance(DialogEntrance::None)
                    .title(tr_with(
                        "ui-updates-confirm",
                        &[("version", version.as_str().into())],
                    ))
                    .description(
                        v_flex()
                            .gap_2()
                            .child(busy(shown.count(), work))
                            .when(work == RunningWork::TurnsAndWaitingMessages, |text| {
                                text.child(tr("ui-updates-waiting-messages"))
                            }),
                    )
                    .footer(restart_footer(
                        &first,
                        &restart,
                        dialog.clone(),
                        version,
                        shown,
                        (enabled, restart_enabled),
                    ))
                    .on_ok(move |_, window, cx| {
                        if restart_enabled && focus.is_focused(window) {
                            submit_approval(&keyboard, &chosen, shown, window, cx);
                        }
                        false
                    })
                    .on_cancel(move |_, _, _| enabled)
                    .on_close(move |_, _, cx| Updates::cancel(&cancel, approval, cx))
            });
            *owner.borrow_mut() = native.focused(cx);
            cancel_focus.focus(native, cx);
        })
        .is_err()
    {
        Updates::cancel(controls, approval, cx);
    }
}

/// Restores Cancel's focus when a new count appears in the existing dialog.
fn focus_new_question(owner: FocusHandle, cancel: FocusHandle, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        if owner.contains_focused(window, cx) {
            cancel.focus(window, cx);
        }
        window.refresh();
    });
}

/// Closes the expired question on the next update when its own dialog has focus.
fn close_expired_question(owner: FocusHandle, window: &mut Window, cx: &mut App) {
    if owner.contains_focused(window, cx) {
        window.defer(cx, move |window, cx| {
            if owner.contains_focused(window, cx) {
                window.close_dialog(cx);
            }
        });
    }
}

/// Builds the counted question's buttons. Only activation of Restart sends approval.
fn restart_footer<C: UpdateEndpoint>(
    cancel_focus: &FocusHandle,
    restart_focus: &FocusHandle,
    controls: WeakEntity<Updates<C>>,
    version: String,
    approval: Approval,
    (cancel_enabled, restart_enabled): (bool, bool),
) -> AnyElement {
    let cancel = controls.clone();
    let confirm = Button::new("update-confirm-restart")
        .with_variant(ButtonVariant::Danger)
        .track_focus(restart_focus)
        .label(tr("ui-updates-restart"))
        .disabled(!restart_enabled)
        .on_click(move |event, window: &mut Window, cx| {
            if event.click_count() <= 1 {
                submit_approval(&controls, &version, approval, window, cx);
            }
        });
    h_flex()
        .justify_end()
        .gap_2()
        .child(
            Button::new("update-cancel-restart")
                .outline()
                .track_focus(cancel_focus)
                .label(tr("ui-dialog-cancel"))
                .disabled(!cancel_enabled)
                .on_click(move |_, window, cx| {
                    Updates::cancel(&cancel, approval, cx);
                    window.close_dialog(cx);
                }),
        )
        .child(
            div()
                .debug_selector(|| format!("update-confirm-button-{}", approval.count()))
                .child(confirm),
        )
        .into_any_element()
}

/// Sends the approval for the visible version from this window's Restart button.
fn submit_approval<C: UpdateEndpoint>(
    controls: &WeakEntity<Updates<C>>,
    version: &str,
    approval: Approval,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    let _gone = controls.update(cx, |updates, cx| {
        updates.request_restart(version.to_owned(), handle, Some(approval), cx);
    });
}
