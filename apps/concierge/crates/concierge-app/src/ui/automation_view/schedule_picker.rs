//! The schedule picker: which days and at what time, written into the
//! schedule's cron line as they are picked. A cron line the picker can't
//! show stays in the cron field, which is under Advanced otherwise.

use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::{Dense as _, MenuCaret as _, SmallText as _};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::button::{Button, ButtonGroup};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, Selectable as _, h_flex, v_flex};

use super::AutomationView;
use crate::model::automations::AutomationDraft;
use crate::model::automations::simple_schedule::{DAYS, MINUTES, SimpleSchedule};
use crate::model::automations::words::hour_label;
use crate::state::automation::AutomationModel;
use crate::words::msg;

impl AutomationView {
    /// The days and the time, when the draft's schedule is days at a time
    /// or still empty; else a line saying it is cron, with the way back.
    pub(super) fn schedule_picker(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let blank = draft.schedule.trim().is_empty();
        // A new Automation's schedule is blank: no day picked yet, 09:00.
        let unpicked = SimpleSchedule {
            days: [false; 7],
            ..SimpleSchedule::WEEKDAYS_AT_NINE
        };
        let Some(schedule) = SimpleSchedule::parse(&draft.schedule).or(blank.then_some(unpicked))
        else {
            return cron_only(&self.model, editable, cx);
        };
        h_flex()
            .flex_wrap()
            .gap_3()
            .child(days(&self.model, schedule, editable, cx))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(msg("automations-schedule-at")),
                    )
                    .child(time(&self.model, schedule, editable)),
            )
            .into_any_element()
    }
}

/// Writes `schedule` into the draft, which shows it in the cron field too.
/// A time picked before any day runs on weekdays.
fn write(model: &Entity<AutomationModel>, schedule: SimpleSchedule, cx: &mut gpui::App) {
    let schedule = if schedule.days.iter().any(|on| *on) {
        schedule
    } else {
        SimpleSchedule {
            days: SimpleSchedule::WEEKDAYS_AT_NINE.days,
            ..schedule
        }
    };
    model.update(cx, |model, cx| {
        model.edit(|draft| draft.schedule = schedule.cron(), cx);
    });
}

/// A button per day, the chosen ones tinted.
fn days(
    model: &Entity<AutomationModel>,
    schedule: SimpleSchedule,
    editable: bool,
    cx: &Context<'_, AutomationView>,
) -> impl IntoElement {
    let (tint, ink) = ensemblr_ui::parts::picked_segment(cx);
    let model = model.clone();
    ButtonGroup::new("schedule-days")
        .outline()
        .disabled(!editable)
        .children(DAYS.iter().enumerate().map(|(index, day)| {
            let on = schedule.days.get(index).copied().unwrap_or(false);
            Button::new(("schedule-day", index))
                .label(day.get())
                .selected(on)
                .when(on, |button| button.bg(tint).text_color(ink))
        }))
        .on_click(move |chosen: &Vec<usize>, _, cx| {
            if let Some(&day) = chosen.first() {
                write(&model, schedule.toggled(day), cx);
            }
        })
}

/// The time, as a button that opens the hours, and one that opens the
/// minutes.
fn time(
    model: &Entity<AutomationModel>,
    schedule: SimpleSchedule,
    editable: bool,
) -> impl IntoElement {
    let (hours, minutes) = (model.clone(), model.clone());
    let bare_digits = hour_label(schedule.hour)
        .bytes()
        .all(|byte| byte.is_ascii_digit());
    h_flex()
        .gap_1()
        .child(
            Button::new("schedule-hour")
                .outline()
                .dense()
                .label(hour_label(schedule.hour))
                .disabled(!editable)
                .menu_caret(!editable)
                .tip(msg("automations-schedule-hour"))
                .dropdown_menu(move |menu, window, cx| {
                    Menu::new()
                        .rows((0..24).map(|hour| {
                            let model = hours.clone();
                            Row::new(hour_label(hour))
                                .checked(hour == schedule.hour)
                                .on_click(move |_, _, cx| {
                                    write(&model, schedule.at(hour, schedule.minute), cx);
                                })
                        }))
                        .build(menu, window, cx)
                }),
        )
        .when(bare_digits, |row| row.child(div().child(":")))
        .child(
            Button::new("schedule-minute")
                .outline()
                .dense()
                .label(format!("{:02}", schedule.minute))
                .disabled(!editable)
                .menu_caret(!editable)
                .tip(msg("automations-schedule-minute"))
                .dropdown_menu(move |menu, window, cx| {
                    let mut offered = MINUTES.to_vec();
                    if !offered.contains(&schedule.minute) {
                        offered.push(schedule.minute);
                        offered.sort_unstable();
                    }
                    Menu::new()
                        .rows(offered.into_iter().map(|minute| {
                            let model = minutes.clone();
                            Row::new(format!("{minute:02}"))
                                .checked(minute == schedule.minute)
                                .on_click(move |_, _, cx| {
                                    write(&model, schedule.at(schedule.hour, minute), cx);
                                })
                        }))
                        .build(menu, window, cx)
                }),
        )
}

/// A schedule the picker can't show: it says so, and offers to start over
/// from weekdays at 09:00.
fn cron_only(
    model: &Entity<AutomationModel>,
    editable: bool,
    cx: &Context<'_, AutomationView>,
) -> AnyElement {
    let model = model.clone();
    v_flex()
        .items_start()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(msg("automations-schedule-cron-only")),
        )
        .child(
            Button::new("schedule-simple")
                .outline()
                .dense()
                .label(msg("automations-schedule-simple").get())
                .disabled(!editable)
                .on_click(move |_, _, cx| write(&model, SimpleSchedule::WEEKDAYS_AT_NINE, cx)),
        )
        .into_any_element()
}
