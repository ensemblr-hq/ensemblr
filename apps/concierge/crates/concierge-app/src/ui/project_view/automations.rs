//! The Automations tab: the Automations that run in the Project, each with
//! how it stands, its last Run and the switch that turns it on and off,
//! and New Automation, which starts one with the Project already set. A
//! click opens the Automation screen.

use concierge_client::AutomationInfo;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::switch::Switch;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::{ProjectView, clickable};
use crate::model::automations::{TriggerKind, relative, summary};
use crate::model::grants::HELD_BACK;
use crate::model::projects::screen::project_automations;
use crate::ui::parts::{muted, now_ms, trigger_icon};
use crate::ui::settings::parts::section;
use crate::words::{tr, tr_with};

/// How tall an Automation's row is: two lines.
const ROW_HEIGHT: f32 = 48.;

impl ProjectView {
    pub(super) fn automations_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let project = self.project(cx);
        let now = now_ms(cx);
        let shown = project_automations(app.automations(), project);
        let list = if shown.is_empty() {
            muted(tr("projects-automations-empty"), cx).into_any_element()
        } else {
            v_flex()
                .gap_1()
                .children(
                    shown
                        .into_iter()
                        .map(|info| self.automation_row(info, now, cx)),
                )
                .into_any_element()
        };
        let body = v_flex()
            .gap_3()
            .child(list)
            .child(h_flex().child(self.new_automation_button(cx)));
        section(
            tr("projects-automations-heading"),
            Some(tr("projects-automations-line")),
            body,
            cx,
        )
        .into_any_element()
    }

    /// One Automation: what starts it, its name and how it stands, its
    /// last Run, and its switch.
    fn automation_row(
        &self,
        info: &AutomationInfo,
        now: u64,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let id = info.id;
        let line = summary(info, None, now);
        let line_color = if line.problem.is_some() {
            theme.warning
        } else {
            theme.muted_foreground
        };
        // The Project's page has the room to say what is wrong in full.
        let said = line.problem.unwrap_or(line.text);
        let last = info.last_run.map_or_else(
            || tr("projects-automation-no-runs").to_owned(),
            |last| {
                tr_with(
                    "projects-automation-last-run",
                    &[("when", relative(last, now).into())],
                )
            },
        );
        let open = self.app.clone();
        let row = h_flex()
            .id(SharedString::from(format!(
                "project-automation-{}",
                info.id
            )))
            .h(px(ROW_HEIGHT))
            .gap_3()
            .px_2()
            .rounded_md()
            .child(
                Icon::new(trigger_icon(TriggerKind::of(&info.spec.trigger)))
                    .small()
                    .text_color(theme.muted_foreground),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .child(info.spec.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_small()
                            .text_color(line_color)
                            .child(said),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(last),
            )
            .child(self.enabled_switch(info, cx))
            .on_click(move |_, _, cx| {
                open.update(cx, |app, cx| app.select_automation(id, cx));
            });
        clickable(row, cx).into_any_element()
    }

    /// The switch that turns an Automation on and off at once. A click on
    /// it is the switch's, not the row's.
    fn enabled_switch(&self, info: &AutomationInfo, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let connected = app.connected();
        let held_back = app.new_work_held_back();
        let (id, enabled) = (info.id, info.enabled);
        let switch = self.app.clone();
        div()
            .id(SharedString::from(format!(
                "project-automation-switch-{}",
                info.id
            )))
            .flex_none()
            .tip(match (enabled, held_back) {
                (true, _) => tr("projects-automation-pause-tip"),
                (false, true) => HELD_BACK.get(),
                (false, false) => tr("projects-automation-resume-tip"),
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Switch::new(SharedString::from(format!(
                    "project-automation-enabled-{}",
                    info.id
                )))
                    .checked(enabled)
                    // Turning one off stays possible.
                    .disabled(!connected || (held_back && !enabled))
                    .on_click(move |enabled, _, cx| {
                        let enabled = *enabled;
                        switch.update(cx, |app, cx| app.switch_automation(id, enabled, cx));
                    }),
            )
    }

    /// New Automation: opens the editor for one that runs in this Project.
    fn new_automation_button(&self, cx: &Context<'_, Self>) -> Button {
        let project = self.project(cx);
        let start = self.app.clone();
        Button::new("project-new-automation")
            .dense()
            .outline()
            .icon(IconName::Plus)
            .label(tr("main-window-new-automation"))
            .tip(tr("projects-new-automation-tip"))
            .disabled(!self.app.read(cx).connected())
            .on_click(move |_, _, cx| {
                start.update(cx, |app, cx| app.start_new_automation_in(Some(project), cx));
            })
    }
}
