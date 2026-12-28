//! The Trigger section of the editor: which kind starts the Runs, and the
//! settings of that kind. A schedule says in words what it means and when
//! its next Run is, as it is typed.

use chrono::Local;
use concierge_client::AutomationInfo;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonGroup, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, h_flex,
    v_flex,
};

use super::{AutomationView, copy_button, field, field_error};
use crate::model::automations::form::{Field, schedule_line};
use crate::model::automations::simple_schedule::SimpleSchedule;
use crate::model::automations::words;
use crate::model::automations::{AutomationDraft, TriggerKind, terminal_command};
use crate::state::automation::{AutomationModel, Pending};
use crate::ui::parts::{RING_ROOM, trigger_icon, utc_now};
use crate::ui::settings::parts::section;
use crate::words::{msg, tr, tr_with};

/// What the secret is drawn as. It is copied, not read off the screen.
const SECRET_MASK: &str = "••••••••••••••••";

impl AutomationView {
    /// The kinds to choose from, as one segmented control, and the settings
    /// of the chosen one of `draft`, off unless `editable`.
    ///
    /// The control wraps, since a language with long names would otherwise
    /// run off the page. Each segment but the first then has a left edge of
    /// its own, over its neighbour's right one, so the one that starts a row
    /// is closed too.
    pub(super) fn trigger_section(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let saved = self
            .model
            .read(cx)
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id).cloned());
        let model = self.model.clone();
        // The chosen kind is raised: the group's own selected style is too
        // faint to find, in dark above all.
        let (tint, ink) = ensemblr_ui::parts::picked_segment(cx);
        let kinds = ButtonGroup::new("trigger-kinds")
            .outline()
            .flex_wrap()
            .disabled(!editable)
            .children(
                TriggerKind::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, kind)| {
                        Button::new(("trigger-kind", kind as usize))
                            .when(index > 0, |segment| segment.border_l_1().ml(px(-1.)))
                            .icon(trigger_icon(kind))
                            .label(kind.label())
                            .selected(kind == draft.trigger)
                            .when(kind == draft.trigger, |chosen| {
                                chosen.bg(tint).text_color(ink)
                            })
                    }),
            )
            .on_click(move |chosen: &Vec<usize>, _, cx| {
                let Some(kind) = chosen
                    .first()
                    .and_then(|index| TriggerKind::ALL.get(*index))
                else {
                    return;
                };
                let kind = *kind;
                model.update(cx, |model, cx| model.edit(|d| d.trigger = kind, cx));
            });
        let settings = match draft.trigger {
            TriggerKind::Schedule => self.schedule_settings(draft, saved.as_ref(), editable, cx),
            TriggerKind::WatchedFolder => self.watched_settings(draft, editable, cx),
            TriggerKind::LocalWebhook => self.webhook_settings(saved.as_ref(), cx),
            TriggerKind::LoginOrWake => note(tr("automations-trigger-login-note"), cx),
            TriggerKind::TerminalCommand => self.terminal_settings(draft, cx),
        };
        section(
            tr("automations-trigger-title"),
            Some(tr("automations-trigger-line")),
            v_flex()
                .gap_4()
                // Nothing here is boxed, so it all starts where the
                // heading's words do, as the rows in a group do.
                .px(px(ensemblr_ui::space::CARD))
                // The five kinds don't fit a narrow column: they scroll.
                .child(
                    div()
                        .id("trigger-kinds-scroll")
                        .min_w_0()
                        .overflow_x_scroll()
                        // The scroll box clips: its edge sits a ring's width
                        // outside the kinds, so a focused one keeps its ring.
                        .m(px(-RING_ROOM))
                        .child(div().flex_none().p(px(RING_ROOM)).child(kinds)),
                )
                .child(settings),
            cx,
        )
        .into_any_element()
    }

    /// The schedule box, then what is wrong with it, or what it says in
    /// words and when it next runs.
    fn schedule_settings(
        &self,
        draft: &AutomationDraft,
        saved: Option<&AutomationInfo>,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let error = self
            .model
            .read(cx)
            .field_error(Field::Schedule)
            .map(|error| error.to_string());
        let invalid = error.is_some();
        // A turned-off Automation's schedule starts nothing until it is on.
        let enabled = saved.is_none_or(|info| info.enabled);
        let line = schedule_line(&draft.schedule, enabled, utc_now(cx), &Local);
        let theme = cx.theme();
        let simple =
            draft.schedule.trim().is_empty() || SimpleSchedule::parse(&draft.schedule).is_some();
        let cron_shown = !simple || self.cron_open || invalid;
        // The picker shows its days and time itself, and the header when it
        // runs next; only cron needs reading back in words.
        let below = match (error, line) {
            (Some(error), _) => Some(field_error(error, theme.danger)),
            (None, Some(line)) if cron_shown => Some(
                h_flex()
                    .items_start()
                    .gap_2()
                    .child(
                        div().pt_0p5().child(
                            Icon::new(IconName::Calendar)
                                .small()
                                .text_color(theme.muted_foreground),
                        ),
                    )
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(line.words),
                            )
                            .child(
                                div()
                                    .text_small()
                                    .text_color(theme.muted_foreground)
                                    .child(line.next),
                            ),
                    )
                    .into_any_element(),
            ),
            (None, _) => None,
        };
        let danger = theme.danger;
        let mono = theme.mono_font_family.clone();
        let cron = v_flex().gap_1().child(note(cron_hint(), cx)).child(
            Input::new(&self.schedule)
                .font_family(mono)
                .disabled(!editable)
                .when(invalid, |input| input.border_color(danger)),
        );
        let advanced = simple.then(|| {
            Button::new("schedule-advanced")
                .ghost()
                .dense()
                .icon(if cron_shown {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .label(tr("automations-schedule-advanced"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cron_open = !this.cron_open;
                    cx.notify();
                }))
        });
        field(
            tr("automations-field-schedule-label"),
            None,
            v_flex()
                .items_start()
                .gap_2()
                .child(self.schedule_picker(draft, editable, cx))
                .children(advanced)
                .when(cron_shown, |content| content.child(cron))
                .into_any_element(),
            below,
            cx,
        )
    }

    fn watched_settings(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let model = self.model.clone();
        let error = self
            .model
            .read(cx)
            .field_error(Field::WatchedFolder)
            .map(|error| error.to_string());
        let chosen = draft.watched.is_some();
        field(
            tr("automations-watched-label"),
            Some(tr("automations-watched-hint")),
            h_flex()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .when(!chosen, |text| text.text_color(cx.theme().muted_foreground))
                        .child(draft.watched.as_ref().map_or_else(
                            || tr("automations-watched-none").to_owned(),
                            |p| p.display().to_string(),
                        )),
                )
                .child(
                    Button::new("choose-watched-folder")
                        .dense()
                        .outline()
                        .icon(IconName::FolderOpen)
                        .label(if chosen {
                            tr("automations-watched-change")
                        } else {
                            tr("automations-watched-choose")
                        })
                        .disabled(!editable)
                        .on_click(move |_, _, cx| {
                            model.update(cx, AutomationModel::choose_watched_folder);
                        }),
                )
                .into_any_element(),
            error.map(|error| field_error(error, cx.theme().danger)),
            cx,
        )
    }

    fn webhook_settings(
        &self,
        saved: Option<&AutomationInfo>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let Some(webhook) = saved.and_then(|info| info.webhook.clone()) else {
            return note(tr("automations-webhook-unsaved"), cx);
        };
        let rotating = self.model.read(cx).pending() == Some(Pending::Rotating);
        let busy = self.model.read(cx).pending().is_some();
        let model = self.model.clone();
        v_flex()
            .gap_3()
            .child(field(
                tr("automations-webhook-url"),
                Some(tr("automations-webhook-url-hint")),
                value_row(
                    webhook.url.clone(),
                    copy_button("copy-webhook-url", msg("automations-copy-url"), webhook.url),
                    cx,
                ),
                None,
                cx,
            ))
            .child(field(
                tr("automations-webhook-secret"),
                Some(tr("automations-webhook-secret-hint")),
                value_row(
                    SECRET_MASK.to_owned(),
                    copy_button(
                        "copy-webhook-secret",
                        msg("automations-copy-secret"),
                        webhook.secret,
                    ),
                    cx,
                ),
                None,
                cx,
            ))
            .child(
                h_flex().child(
                    Refresh::new("rotate-secret", rotating)
                        .map(|button| {
                            button
                                .dense()
                                .outline()
                                .label(tr("automations-webhook-rotate"))
                                .tip(msg("automations-webhook-rotate-tip"))
                                .disabled(busy && !rotating)
                        })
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
            tr("automations-command-label"),
            Some(tr("automations-command-hint")),
            value_row(
                command.clone(),
                copy_button("copy-command", msg("automations-copy-command"), command),
                cx,
            ),
            None,
            cx,
        )
    }
}

/// A line of settings text with the button that copies it.
fn value_row(text: String, copy: impl IntoElement, cx: &gpui::App) -> AnyElement {
    h_flex()
        .gap_2()
        .px_3()
        .py_2()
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
                .text_body()
                .child(text),
        )
        .child(copy)
        .into_any_element()
}

/// A sentence about the Trigger, with the kind's icon.
fn note(text: impl Into<gpui::SharedString>, cx: &gpui::App) -> AnyElement {
    h_flex()
        .gap_2()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(Icon::new(IconName::Info).small().flex_none())
        .child(div().flex_1().min_w_0().child(text.into()))
        .into_any_element()
}

/// Returns how the cron field reads, with nine o'clock as the system
/// writes it.
fn cron_hint() -> String {
    tr_with(
        "automations-trigger-cron-hint",
        &[("time", words::nine().into())],
    )
}
