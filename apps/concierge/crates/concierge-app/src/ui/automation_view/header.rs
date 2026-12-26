//! The header above every tab: the name, edited in place; whether the
//! Trigger is armed or the Automation is turned off; what starts it and
//! when, in words; and the switch that turns it on and off, Run now, Save
//! and Delete.

use chrono::Local;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    Window, div, px, transparent_black,
};
use gpui::{Div, Stateful};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::standing::standing_tag;
use super::{AutomationView, FIELD_INSET, FORM_WIDTH, INSET, field_error};
use crate::model::automations::form::Field;
use crate::model::automations::header::{run_now_tooltip, trigger_line};
use crate::model::automations::machines::run_machines_note;
use crate::model::automations::words::joined;
use crate::model::automations::{DELETION_NOTE, deletion_question, relative, terminal_command};
use crate::model::grants::HELD_BACK;
use crate::model::shortcuts::Keys;
use crate::state::automation::{AutomationModel, Pending};
use crate::ui::main_window::confirm::confirm_delete;
use crate::ui::parts::{muted, now_ms, trigger_icon, utc_now};
use crate::ui::task_view::HEADER_HEIGHT;
use crate::words::{msg, tr, tr_with};

/// How wide the name's box gets, so the buttons keep their place.
const NAME_WIDTH: f32 = 440.;

/// The least the name's box keeps when longer button labels, in another
/// language, take the header's room: a short name stays whole.
const NAME_LEAST: f32 = 220.;

impl AutomationView {
    /// The name and the buttons over the line on what starts a Run.
    pub(super) fn header(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        // The name's text lines up with the tabs and the prompt's editor;
        // its box, when it shows, reaches out to the left of them.
        v_flex()
            .id("automation-header")
            .flex_none()
            // As wide as the content under it, so its buttons end where
            // the content does.
            .w_full()
            .max_w(px(FORM_WIDTH))
            .pl(px(INSET - FIELD_INSET))
            .pr(px(INSET))
            .pb_1()
            .child(
                h_flex()
                    .h(px(HEADER_HEIGHT))
                    .gap_2()
                    .child(self.name_box(window, cx))
                    .child(div().flex_1())
                    .children(self.enabled_switch(cx))
                    .child(self.run_now_button(cx))
                    .child(self.save_button(cx))
                    .children(self.delete_button(cx)),
            )
            .child(self.trigger_row(cx))
    }

    /// The name, in a box without a frame until it has the keyboard or
    /// something is wrong with it.
    fn name_box(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let invalid = model.field_error(Field::Name).is_some();
        let focused = self.name.read(cx).focus_handle(cx).is_focused(window);
        let danger = cx.theme().danger;
        div()
            .flex_1()
            .min_w(px(NAME_LEAST))
            .max_w(px(NAME_WIDTH))
            .child(
                Input::new(&self.name)
                    .disabled(!model.is_editable(cx))
                    .text_title()
                    .when(!focused && !invalid, |input| {
                        input
                            .border_color(transparent_black())
                            .bg(transparent_black())
                    })
                    .when(invalid, |input| input.border_color(danger)),
            )
    }

    /// Whether the Trigger is armed or the Automation turned off, what
    /// starts a Run and when the next one is, and the last Run, after what
    /// is wrong with the name; under Save, whether there is anything to
    /// save.
    ///
    /// Read through `cx`. Where its Runs happen shows too, unless on this
    /// Machine alone (ADR 0092). What follows the line drops under it rather
    /// than cut it short; alone on its line, it is cut short.
    fn trigger_row(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let draft = model.draft();
        let app = self.app.read(cx);
        let info = model.id().and_then(|id| app.automations().get(id));
        let enabled = info.is_none_or(|info| info.enabled);
        let command = terminal_command(&draft.name, model.id(), app.automations());
        let line = trigger_line(draft, enabled, &command, utc_now(cx), &Local);
        let last = info.and_then(|info| info.last_run).map(|last| {
            tr_with(
                "automations-header-last-run",
                &[("when", relative(last, now_ms(cx)).into())],
            )
        });
        let name_error = model
            .field_error(Field::Name)
            .map(|error| error.to_string());
        let standing = info.map(|info| standing_tag(info.enabled, info.armed));
        let machines = info.and_then(run_machines_note);
        let unsaved = model.id().is_some() && model.is_dirty();
        let theme = cx.theme();
        h_flex()
            .id("automation-trigger-line")
            .min_w_0()
            .flex_wrap()
            .gap_x_2()
            .gap_y_1()
            .pl(px(FIELD_INSET))
            .pr_1()
            .text_body()
            .text_color(theme.muted_foreground)
            .children(
                name_error.map(|error| div().flex_none().child(field_error(error, theme.danger))),
            )
            .children(standing.map(|tag| div().flex_none().mr_1().child(tag)))
            .child(Icon::new(trigger_icon(draft.trigger)).small())
            .child(div().min_w_0().truncate().child(line))
            .children(last.map(|last| {
                div().flex_none().child(tr_with(
                    "automations-header-dotted",
                    &[("text", last.into())],
                ))
            }))
            .children(machines.map(|note| {
                div().flex_none().child(tr_with(
                    "automations-header-dotted",
                    &[("text", note.into())],
                ))
            }))
            .child(div().flex_1())
            .when(unsaved, |row| {
                row.child(
                    div()
                        .flex_none()
                        .child(muted(tr("automations-header-unsaved"), cx)),
                )
            })
    }

    /// The switch that turns the saved Automation on and off at once, apart
    /// from the form and its Save. An enabled Automation held back from
    /// running can still be turned off.
    fn enabled_switch(&self, cx: &Context<'_, Self>) -> Option<Stateful<Div>> {
        let model = self.model.read(cx);
        let enabled = model.shows_enabled(cx)?;
        let connected = self.app.read(cx).connected();
        let busy = model.pending().is_some();
        let held_back = model.held_back(cx);
        let switch = self.model.clone();
        let switch = Switch::new("automation-enabled")
            .label(tr("automations-header-enabled"))
            .checked(enabled)
            .disabled(!connected || busy || (held_back && !enabled) || model.restart_paused(cx))
            .on_click(move |enabled, _, cx| {
                let enabled = *enabled;
                switch.update(cx, |model, cx| model.set_enabled(enabled, cx));
            });
        Some(div().id("automation-enabled-tip").mr_1().child(switch).tip(
            match (enabled, held_back) {
                (true, _) => tr("automations-header-enabled-tip-on"),
                (false, true) => HELD_BACK.get(),
                (false, false) => tr("automations-header-enabled-tip-off"),
            },
        ))
    }

    /// Shows whether the saved Automation can start a Run from this editor.
    fn run_now_button(&self, cx: &Context<'_, Self>) -> Button {
        let model = self.model.read(cx);
        let held_back = model.held_back(cx);
        let connected = self.app.read(cx).connected();
        let pending = model.pending();
        let run = self.model.clone();
        let elsewhere = model
            .id()
            .and_then(|id| self.app.read(cx).automations().get(id))
            .filter(|info| !info.runs_here)
            .map(|info| joined(&info.machine_names));
        Button::new("run-now")
            .dense()
            .outline()
            .icon(IconName::Play)
            .label(tr("automations-header-run-now"))
            .tip(if held_back {
                HELD_BACK.to_string()
            } else {
                run_now_tooltip(model.is_dirty(), elsewhere.as_deref())
            })
            .loading(pending == Some(Pending::Starting))
            .disabled(
                model.id().is_none()
                    || !connected
                    || pending.is_some()
                    || held_back
                    || model.restart_paused(cx),
            )
            .on_click(move |_, _, cx| run.update(cx, AutomationModel::run_now))
    }

    /// Shows Save with the draft's current eligibility and shortcut.
    ///
    /// `cx` supplies the draft and whether a save is pending.
    fn save_button(&self, cx: &Context<'_, Self>) -> Button {
        let model = self.model.read(cx);
        let held_back = model.held_back(cx);
        let save = self.model.clone();
        Button::new("save-automation")
            .dense()
            .primary_action(model.can_save(cx), cx)
            .icon(IconName::Check)
            .label(tr("automations-header-save"))
            .tip(if held_back {
                HELD_BACK.to_string()
            } else {
                Keys::secondary("s").to_string()
            })
            .loading(model.pending() == Some(Pending::Saving))
            .on_click(move |_, _, cx| save.update(cx, AutomationModel::save))
    }

    /// Delete, for a saved Automation, with the question the sidebar asks
    /// before it.
    fn delete_button(&self, cx: &Context<'_, Self>) -> Option<Button> {
        let model = self.model.read(cx);
        let id = model.id()?;
        let name = self
            .app
            .read(cx)
            .automations()
            .get(id)
            .map_or_else(|| model.draft().name.clone(), |info| info.spec.name.clone());
        let pending = model.pending();
        let delete = self.model.clone();
        Some(
            Button::new("delete-automation")
                .dense()
                .ghost()
                .icon(Lucide::Trash)
                .text_color(cx.theme().muted_foreground)
                .tip(msg("automations-header-delete-tip"))
                .loading(pending == Some(Pending::Deleting))
                .disabled(pending.is_some() || model.restart_paused(cx))
                .on_click(move |_, window, cx| {
                    let delete = delete.clone();
                    confirm_delete(
                        deletion_question(&name).into(),
                        DELETION_NOTE.into(),
                        move |cx| delete.update(cx, AutomationModel::delete),
                        window,
                        cx,
                    );
                }),
        )
    }
}
