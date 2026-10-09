//! The Trigger section of the editor: which kind starts the Runs, and the
//! settings of that kind.

use concierge_client::{AutomationInfo, TriggerSpec};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::Input;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::{AutomationView, copy_button, field};
use crate::model::automations::{AutomationDraft, TriggerKind, relative, terminal_command};
use crate::state::automation::{AutomationModel, Pending};
use crate::ui::parts::{now_ms, trigger_icon};

/// What the secret is drawn as. It is copied, not read off the screen.
const SECRET_MASK: &str = "••••••••••••••••";

impl AutomationView {
    /// The kinds to choose from, and the settings of the chosen one.
    pub(super) fn trigger_section(
        &self,
        draft: &AutomationDraft,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let saved = self
            .model
            .read(cx)
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id).cloned());
        let kinds = h_flex()
            .flex_wrap()
            .gap_1p5()
            .children(TriggerKind::ALL.into_iter().map(|kind| {
                let model = self.model.clone();
                let chosen = kind == draft.trigger;
                Button::new(("trigger-kind", kind as usize))
                    .small()
                    .icon(trigger_icon(kind))
                    .label(kind.label())
                    .when(chosen, ButtonVariants::primary)
                    .when(!chosen, Button::outline)
                    .on_click(move |_, _, cx| {
                        model.update(cx, |model, cx| model.edit(|d| d.trigger = kind, cx));
                    })
            }));
        v_flex()
            .gap_3()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child("Trigger"),
            )
            .child(kinds)
            .child(match draft.trigger {
                TriggerKind::Schedule => self.schedule_settings(saved.as_ref(), cx),
                TriggerKind::WatchedFolder => self.watched_settings(draft, cx),
                TriggerKind::LocalWebhook => self.webhook_settings(saved.as_ref(), cx),
                TriggerKind::LoginOrWake => note(
                    "A Run starts when you log in, and when this computer wakes from sleep.",
                    cx,
                ),
                TriggerKind::TerminalCommand => self.terminal_settings(draft, cx),
            })
            .into_any_element()
    }

    fn schedule_settings(
        &self,
        saved: Option<&AutomationInfo>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        // The daemon's answer for the schedule it has, not the one being typed.
        let next = saved
            .filter(|info| matches!(info.spec.trigger, TriggerSpec::Schedule { .. }))
            .and_then(|info| info.next_run)
            .map(|next| format!("Next Run {}.", relative(next, now_ms())));
        field(
            "Schedule",
            Some(
                "Five fields: minute, hour, day of month, month, weekday. \
                 0 9 * * MON is Mondays at 9:00.",
            ),
            v_flex()
                .gap_1p5()
                .child(Input::new(&self.schedule).disabled(!self.model.read(cx).is_editable()))
                .children(next.map(|next| {
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(next)
                }))
                .into_any_element(),
            cx,
        )
        .into_any_element()
    }

    fn watched_settings(&self, draft: &AutomationDraft, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.clone();
        field(
            "Watched Folder",
            Some("A Run starts when something in this Folder changes."),
            h_flex()
                .gap_2()
                .child(div().flex_1().min_w_0().truncate().text_sm().child(
                    draft.watched.as_ref().map_or_else(
                        || "No Folder chosen".to_owned(),
                        |p| p.display().to_string(),
                    ),
                ))
                .child(
                    Button::new("choose-watched-folder")
                        .small()
                        .outline()
                        .icon(IconName::FolderOpen)
                        .label("Choose Folder")
                        .on_click(move |_, _, cx| {
                            model.update(cx, AutomationModel::choose_watched_folder);
                        }),
                )
                .into_any_element(),
            cx,
        )
        .into_any_element()
    }

    fn webhook_settings(
        &self,
        saved: Option<&AutomationInfo>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let Some(webhook) = saved.and_then(|info| info.webhook.clone()) else {
            return note(
                "Save the Automation to get the webhook's URL and secret.",
                cx,
            );
        };
        let rotating = self.model.read(cx).pending() == Some(Pending::Rotating);
        let busy = self.model.read(cx).pending().is_some();
        let model = self.model.clone();
        v_flex()
            .gap_3()
            .child(field(
                "URL",
                Some("Call it from this computer with POST."),
                value_row(
                    webhook.url.clone(),
                    copy_button("copy-webhook-url", "URL", webhook.url),
                    cx,
                ),
                cx,
            ))
            .child(field(
                "Secret",
                Some("Send it as `Authorization: Bearer <secret>`. A call without it is refused."),
                value_row(
                    SECRET_MASK.to_owned(),
                    copy_button("copy-webhook-secret", "secret", webhook.secret),
                    cx,
                ),
                cx,
            ))
            .child(
                h_flex().child(
                    Button::new("rotate-secret")
                        .small()
                        .outline()
                        .icon(IconName::RefreshCw)
                        .label("Make a new secret")
                        .tooltip("The old secret stops working")
                        .loading(rotating)
                        .disabled(busy)
                        .on_click(move |_, _, cx| model.update(cx, AutomationModel::rotate_secret)),
                ),
            )
            .into_any_element()
    }

    fn terminal_settings(&self, draft: &AutomationDraft, cx: &Context<'_, Self>) -> AnyElement {
        let command = terminal_command(
            &draft.name,
            self.model.read(cx).id(),
            self.app.read(cx).automations(),
        );
        field(
            "Command",
            Some("Run it in a terminal. The Automation has to be saved under this name."),
            value_row(
                command.clone(),
                copy_button("copy-command", "command", command),
                cx,
            ),
            cx,
        )
        .into_any_element()
    }
}

/// A line of settings text with the button that copies it.
fn value_row(text: String, copy: impl IntoElement, cx: &gpui::App) -> AnyElement {
    h_flex()
        .gap_2()
        .px_3()
        .py_1p5()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().secondary)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_sm()
                .child(text),
        )
        .child(copy)
        .into_any_element()
}

/// A sentence about the Trigger, with the kind's icon.
fn note(text: &'static str, cx: &gpui::App) -> AnyElement {
    h_flex()
        .gap_2()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(IconName::Info).small())
        .child(text)
        .into_any_element()
}
