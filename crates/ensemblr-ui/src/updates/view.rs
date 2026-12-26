//! The General Settings group, Main window toasts, and busy restart dialog.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, ElementId, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Task, WeakEntity, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use crate::dialog::{self, Dialog, Size, open};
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
        Option<SharedString>,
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

/// Asks in the originating window before interrupting the counted work for
/// `version`. A window that is gone cancels the `approval`.
pub fn confirm<C: UpdateEndpoint>(
    controls: &WeakEntity<Updates<C>>,
    window: AnyWindowHandle,
    version: String,
    approval: Approval,
    work: RunningWork,
    cx: &mut App,
) {
    let Some(live) = controls
        .upgrade()
        .filter(|controls| controls.read(cx).model().approves(&version, approval.id()))
    else {
        return;
    };
    let asked = window.update(cx, |_, window, cx| {
        RestartQuestion::ask(&live, version, approval, work, window, cx);
    });
    if asked.is_err() {
        Updates::cancel(controls, approval, cx);
    }
}

/// The question before a restart interrupts running work. It asks what the
/// daemon counted and ends when that approval expires.
struct RestartQuestion<C: UpdateEndpoint> {
    controls: WeakEntity<Updates<C>>,
    version: String,
    approval: Approval,
    work: RunningWork,
    /// Follows the controls until the question ends.
    follows: Option<Subscription>,
}

impl<C: UpdateEndpoint> RestartQuestion<C> {
    /// Opens the question for `approval` in `window`, following `controls`:
    /// once their question is gone it closes, and a new count closes it and
    /// asks again, so the new count gets a fresh Cancel.
    fn ask(
        controls: &Entity<Updates<C>>,
        version: String,
        approval: Approval,
        work: RunningWork,
        window: &mut Window,
        cx: &mut App,
    ) {
        let question = cx.new(|cx| {
            let follows =
                cx.observe_in(controls, window, |this: &mut Self, controls, window, cx| {
                    this.follow(&controls, window, cx);
                });
            Self {
                controls: controls.downgrade(),
                version,
                approval,
                work,
                follows: Some(follows),
            }
        });
        open(Size::Small, &question, window, cx);
    }

    /// Takes in what `controls` now say of the question, in `window`.
    fn follow(
        &mut self,
        controls: &Entity<Updates<C>>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let asked = controls.read(cx).model().question(self.approval.question());
        let next = match asked {
            Some((shown, true)) if shown.id() != self.approval.id() => Some(shown),
            Some(_) => {
                cx.notify();
                return;
            }
            None => None,
        };
        self.follows = None;
        dialog::finish(cx.entity_id(), window, cx);
        if let Some(approval) = next {
            Self::ask(
                controls,
                self.version.clone(),
                approval,
                self.work,
                window,
                cx,
            );
        }
    }
}

impl<C: UpdateEndpoint> Render for RestartQuestion<C> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let count = self.approval.count();
        v_flex()
            .debug_selector(move || format!("updates-restart-question-{count}"))
            .gap_2()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(busy(count, self.work))
            .when(self.work == RunningWork::TurnsAndWaitingMessages, |text| {
                text.child(tr("ui-updates-waiting-messages"))
            })
    }
}

impl<C: UpdateEndpoint> Dialog for RestartQuestion<C> {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(
            tr_with(
                "ui-updates-confirm",
                &[("version", self.version.as_str().into())],
            )
            .into(),
        )
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(tr("ui-updates-restart").into())
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        self.controls.upgrade().is_some_and(|controls| {
            controls
                .read(cx)
                .model()
                .approves(&self.version, self.approval.id())
        })
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let (version, approval) = (self.version.clone(), self.approval);
        let handle = window.window_handle();
        let _gone = self.controls.update(cx, |updates, cx| {
            updates.request_restart(version, handle, Some(approval), cx);
        });
        Task::ready(Ok(false))
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) {
        Updates::cancel(&self.controls, self.approval, cx);
    }
}
