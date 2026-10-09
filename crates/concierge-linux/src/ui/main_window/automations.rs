//! The sidebar's Automations: a row for each, with what starts its Runs and
//! when it runs next, and the button that starts a new one.

use concierge_client::AutomationInfo;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{MainWindow, ROW_HEIGHT, callout, placeholder, section};
use crate::model::automations::{TriggerKind, summary};
use crate::model::selection::Selection;
use crate::state::app::AppState;
use crate::ui::parts::{brand, now_ms, trigger_icon};

/// What the Main window asks before it opens something else over the
/// editor's unsaved edits.
const DISCARD_QUESTION: &str = "Discard unsaved changes?";

/// The height of an Automation's row: its name over what starts it.
const AUTOMATION_ROW_HEIGHT: f32 = 40.;

impl MainWindow {
    /// The question that stands in the way of opening something else while
    /// the editor holds unsaved edits.
    pub(super) fn discard_prompt(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if !self.app.read(cx).is_asking_to_discard() {
            return None;
        }
        let color = cx.theme().warning;
        Some(
            callout(h_flex().id("discard-prompt"), color)
                .child(Icon::new(IconName::TriangleAlert).text_color(color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(DISCARD_QUESTION),
                )
                .child(
                    Button::new("keep-editing")
                        .small()
                        .outline()
                        .label("Keep editing")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app.update(cx, AppState::keep_editing);
                        })),
                )
                .child(
                    Button::new("discard-edits")
                        .small()
                        .danger()
                        .label("Discard")
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.app.update(cx, AppState::discard_edits) {
                                window.remove_window();
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    /// The Automations section.
    pub(super) fn automations_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.read(cx);
        let selection = app.selection();
        let connected = app.client().is_some();
        let now = now_ms();
        let mut rows: Vec<AnyElement> = Vec::new();
        if selection == Some(Selection::NewAutomation) {
            rows.push(new_row(cx));
        }
        rows.extend(app.automations().iter().map(|info| {
            let open = selection == Some(Selection::Automation(info.id));
            Self::automation_row(info, open, now, cx)
        }));
        if rows.is_empty() {
            rows.push(placeholder(IconName::Calendar, "No Automations yet", cx));
        }
        rows.push(
            h_flex()
                .id("new-automation")
                .h(px(ROW_HEIGHT))
                .gap_2()
                .px_2()
                .rounded_md()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .when(connected, |row| {
                    row.cursor_pointer()
                        .hover(|style| {
                            style
                                .bg(cx.theme().sidebar_accent.opacity(0.6))
                                .text_color(cx.theme().sidebar_foreground)
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app.update(cx, AppState::start_new_automation);
                        }))
                })
                .when(!connected, |row| row.opacity(0.5))
                .child(Icon::new(IconName::Plus).small())
                .child("New Automation")
                .into_any_element(),
        );
        section("Automations", None, rows, cx).into_any_element()
    }

    /// An Automation's row. It is identified by the Automation, not its
    /// place in the list, so hover state stays with it when the list changes.
    fn automation_row(
        info: &AutomationInfo,
        open: bool,
        now: u64,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = info.id;
        let kind = TriggerKind::of(&info.spec.trigger);
        let line = summary(info, now);
        let row_id = ElementId::from(SharedString::from(format!("automation-{id}")));
        let second = if line.problem {
            cx.theme().warning
        } else {
            cx.theme().muted_foreground
        };
        h_flex()
            .id(row_id)
            .h(px(AUTOMATION_ROW_HEIGHT))
            .gap_2()
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .when(open, |row| {
                row.bg(cx.theme().sidebar_accent)
                    .text_color(cx.theme().sidebar_accent_foreground)
            })
            .when(!open, |row| {
                row.text_color(cx.theme().sidebar_foreground)
                    .hover(|style| style.bg(cx.theme().sidebar_accent.opacity(0.6)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.app.update(cx, |app, cx| app.select_automation(id, cx));
            }))
            .child(
                Icon::new(trigger_icon(kind))
                    .small()
                    .text_color(if info.armed {
                        cx.theme().sidebar_foreground
                    } else {
                        cx.theme().muted_foreground.opacity(0.6)
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(if open {
                                FontWeight::MEDIUM
                            } else {
                                FontWeight::NORMAL
                            })
                            .child(info.spec.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(second)
                            .child(line.text),
                    ),
            )
            .into_any_element()
    }
}

/// The row of the Automation being written, until it is saved.
fn new_row(cx: &Context<'_, MainWindow>) -> AnyElement {
    h_flex()
        .h(px(AUTOMATION_ROW_HEIGHT))
        .gap_2()
        .px_2()
        .rounded_md()
        .bg(cx.theme().sidebar_accent)
        .text_color(cx.theme().sidebar_accent_foreground)
        .text_sm()
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(IconName::Plus).small().text_color(brand()))
        .child("New Automation")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        AutomationInfo, AutomationSpec, TaskInfo, TaskListEvent, TaskStatus, TriggerSpec,
    };
    use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId, TaskId};
    use gpui::{AppContext as _, Entity, TestAppContext};

    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, ListFeed};
    use crate::ui::main_window::MainWindow;

    fn automation_id() -> AutomationId {
        "0190f0e2-6c1e-7b1a-9f00-000000000201".parse().unwrap()
    }

    fn task_id() -> TaskId {
        "0190f0e2-6c1e-7b1a-9f00-000000000007".parse().unwrap()
    }

    fn automation() -> AutomationInfo {
        AutomationInfo {
            id: automation_id(),
            spec: AutomationSpec {
                name: "Receipts".to_owned(),
                prompt: "Sort the new receipts".to_owned(),
                project: None,
                folders: Vec::new(),
                access: AccessLevel::FolderAccess,
                grants: Vec::new(),
                approval_mode: ApprovalMode::Ask,
                trigger: TriggerSpec::TerminalCommand,
            },
            home_machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa"
                .parse::<MachineId>()
                .unwrap(),
            armed: true,
            problem: None,
            next_run: None,
            last_run: None,
            webhook: None,
        }
    }

    fn run_task() -> TaskInfo {
        TaskInfo {
            id: task_id(),
            title: Some("Sort the new receipts".to_owned()),
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            access: AccessLevel::FolderAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            status: TaskStatus::Idle,
            created: 0,
            last_activity: 0,
            place: 0,
        }
    }

    #[gpui::test]
    fn the_content_pane_follows_what_the_sidebar_opens(cx: &mut TestAppContext) {
        let runtime = runtime::start().unwrap();
        let io = Io::new(runtime.handle().clone());
        cx.update(gpui_component::init);
        let app = cx.new(|_| AppState::new(io));
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(vec![run_task()])),
                cx,
            );
            app.automations_loaded(vec![automation()], cx);
        });
        let mut main: Option<Entity<MainWindow>> = None;
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            gpui::base::Root::new(view, window, cx)
        });
        let main = main.unwrap();
        let panes = |cx: &gpui::VisualTestContext| {
            main.read_with(cx, |main, _| {
                (main.automation_view().is_some(), main.task_view().is_some())
            })
        };
        assert_eq!(panes(cx), (false, false));

        app.update(cx, AppState::start_new_automation);
        cx.run_until_parked();
        assert_eq!(panes(cx), (true, false));

        app.update(cx, |app, cx| app.select_automation(automation_id(), cx));
        cx.run_until_parked();
        assert_eq!(panes(cx), (true, false));

        // A Run is a Task: choosing one in the history opens it.
        app.update(cx, |app, cx| app.select(Some(task_id()), cx));
        cx.run_until_parked();
        assert_eq!(panes(cx), (false, true));
    }
}
