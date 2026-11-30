//! The General Settings group, Main window notice, and busy restart dialog.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, WeakEntity, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, StyledExt as _, h_flex, v_flex};

use crate::dialog::{Size, open_alert};
use crate::parts::Dense as _;
use crate::probe::Probe as _;
use crate::settings_parts::{group, section};
use crate::type_ramp::TypeRamp as _;
use crate::words::{tr, tr_with};

use super::controls::{RunningWork, UpdateEndpoint, Updates};
use super::copy::{blocked_version, busy, feedback, status};
use super::model::{Approval, Model};

/// The local General Settings section, including the managed or developer description.
pub fn settings<C: UpdateEndpoint>(controls: Option<&Entity<Updates<C>>>, cx: &App) -> AnyElement {
    let offline = Model::default();
    let model = controls.map_or(&offline, |controls| &controls.read(cx).model);
    let body = v_flex()
        .p_4()
        .gap_2()
        .children(automatic_switch(controls, model))
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(status(model)),
        )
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
        );
    section(
        tr("ui-updates-title"),
        None,
        group(vec![body.into_any_element()], cx),
        cx,
    )
    .probe("updates-settings")
    .into_any_element()
}

/// Builds the switch only for a snapshot with a local automatic-update preference.
fn automatic_switch<C: UpdateEndpoint>(
    controls: Option<&Entity<Updates<C>>>,
    model: &Model,
) -> Option<gpui::Div> {
    controls.zip(model.automatic()).map(|(controls, enabled)| {
        let controls = controls.clone();
        let label = tr("ui-updates-automatic");
        let installing = model.snapshot.as_ref().is_some_and(|snapshot| {
            snapshot.state == ensemblr_base::update::UpdateState::Installing
        });
        h_flex()
            .justify_between()
            .gap_3()
            .child(div().min_w_0().child(label))
            .child(
                div().debug_selector(|| "updates-switch".to_owned()).child(
                    Switch::new("updates-automatic")
                        .accessibility_label(label)
                        .checked(enabled)
                        .disabled(model.busy() || installing)
                        .on_click(move |enabled, _, cx| {
                            controls.update(cx, |updates, cx| updates.set_automatic(*enabled, cx));
                        }),
                ),
            )
    })
}

/// Shows the ready or blocked notice in normal layout, with its own dismissal.
pub fn notice<C: UpdateEndpoint>(controls: &Entity<Updates<C>>, cx: &App) -> Option<AnyElement> {
    let model = &controls.read(cx).model;
    let (state, key) = model.notice()?;
    let dismiss = controls.clone();
    Some(
        h_flex()
            .debug_selector(|| "updates-notice".to_owned())
            .gap_2()
            .px_4()
            .py_2()
            .flex_wrap()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .text_small()
                    .children(
                        blocked_version(state).map(|version| div().font_semibold().child(version)),
                    )
                    .child(div().child(status(model)))
                    .children(
                        feedback(model)
                            .map(|text| div().text_color(cx.theme().muted_foreground).child(text)),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .children(action("updates-notice", controls, cx))
                    .child(
                        Button::new("updates-dismiss")
                            .ghost()
                            .dense()
                            .label(tr("ui-updates-dismiss"))
                            .on_click(move |_, _, cx| {
                                dismiss.update(cx, |updates, cx| {
                                    updates.model.dismiss(key.clone());
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .into_any_element(),
    )
}

/// Builds the restart control or the exact validated link from the latest snapshot.
fn action<C: UpdateEndpoint>(
    id: &'static str,
    controls: &Entity<Updates<C>>,
    cx: &App,
) -> Option<AnyElement> {
    let model = &controls.read(cx).model;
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
        gpui::base::Link::new((ElementId::from(id), "download"))
            .href(url)
            .text_small()
            .text_color(cx.theme().link)
            .text_decoration_1()
            .accessibility_label(label)
            .child(label)
            .open_with(move |url, _, _, cx| {
                if controls.read(cx).model.download() == Some(url) {
                    cx.open_url(url);
                }
            })
            .into_any_element(),
    )
}

/// Asks in the originating window before interrupting the counted work for `version`.
pub(super) fn confirm<C: UpdateEndpoint>(
    controls: &WeakEntity<Updates<C>>,
    window: AnyWindowHandle,
    version: String,
    approval: Approval,
    work: RunningWork,
    cx: &mut App,
) {
    if !controls
        .upgrade()
        .is_some_and(|controls| controls.read(cx).model.approves(&version, approval.id))
    {
        return;
    }
    let dialog = controls.clone();
    if window
        .update(cx, |_, native, cx| {
            open_alert(Size::Small, native, cx, move |alert, _, _| {
                let chosen = dialog.clone();
                let cancel = dialog.clone();
                let version = version.clone();
                alert
                    .confirm()
                    .title(tr_with(
                        "ui-updates-confirm",
                        &[("version", version.as_str().into())],
                    ))
                    .description(
                        v_flex()
                            .gap_2()
                            .child(busy(approval.count))
                            .when(work == RunningWork::TurnsAndWaitingMessages, |text| {
                                text.child(tr("ui-updates-waiting-messages"))
                            }),
                    )
                    .ok_text(tr("ui-updates-restart"))
                    .ok_variant(ButtonVariant::Danger)
                    .on_ok(move |_, _, cx| {
                        let version = version.clone();
                        let _gone = chosen.update(cx, |updates, cx| {
                            updates.request_restart(version, window, Some(approval), cx);
                        });
                        true
                    })
                    .on_close(move |_, _, cx| Updates::cancel(&cancel, approval, cx))
            });
        })
        .is_err()
    {
        Updates::cancel(controls, approval, cx);
    }
}
