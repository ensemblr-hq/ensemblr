//! The header above every tab: the Project's name, edited in place, with
//! New Task and the menu beside it, and under them how many Folders, Tasks
//! and Automations it has.

use ensemblr_ui::menu::{Menu, Row};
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
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Escape, Input};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::ProjectView;
use crate::model::grants::HELD_BACK;
use crate::model::projects::screen::{project_automations, project_tasks, summary};
use crate::model::projects::{DELETION_NOTE, deletion_question};
use crate::ui::automation_view::{FIELD_INSET, FORM_WIDTH, INSET};
use crate::ui::main_window::confirm::confirm_delete;
use crate::ui::task_view::HEADER_HEIGHT;
use crate::words::tr;

/// How wide the name's box gets, so the buttons keep their place. The
/// Automation screen's is as wide.
const NAME_WIDTH: f32 = 440.;

impl ProjectView {
    /// The name and the buttons over the line that counts what the
    /// Project holds.
    pub(super) fn header(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        // The name's text lines up with the tabs; its box, when it shows,
        // reaches out to the left of them.
        v_flex()
            .id("project-header")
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
                    .child(self.new_task_button(cx))
                    .child(self.menu_button(cx)),
            )
            .child(self.counts(cx))
    }

    /// The name, in a box without a frame until it has the keyboard.
    /// Escape puts the Project's name back.
    fn name_box(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let focused = self.name.read(cx).focus_handle(cx).is_focused(window);
        div()
            .flex_1()
            .min_w_0()
            .max_w(px(NAME_WIDTH))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if let Some(name) = this.info(cx).map(|info| info.name.clone()) {
                    this.name
                        .update(cx, |input, cx| input.set_value(name, window, cx));
                }
                this.focus(window, cx);
            }))
            .child(Input::new(&self.name).text_title().when(!focused, |input| {
                input
                    .border_color(transparent_black())
                    .bg(transparent_black())
            }))
    }

    /// How many Folders, Tasks and Automations the Project has.
    fn counts(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let app = self.app.read(cx);
        let project = self.project(cx);
        let folders = self.info(cx).map_or(0, |info| info.folders.len());
        let tasks = project_tasks(app.tasks(), project, false).len();
        let automations = project_automations(app.automations(), project).len();
        h_flex()
            .id("project-counts")
            .gap_2()
            .pl(px(FIELD_INSET))
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(Lucide::Box).small())
            .child(summary(folders, tasks, automations))
    }

    /// New Task: starts a Task in the Project and opens it.
    fn new_task_button(&self, cx: &Context<'_, Self>) -> Button {
        let app = self.app.read(cx);
        let held_back = app.new_work_held_back();
        let blocked = !app.connected() || app.start_blocked();
        let project = self.project(cx);
        let start = self.app.clone();
        Button::new("project-new-task")
            .dense()
            .primary_action(!blocked, cx)
            .icon(IconName::Plus)
            .label(tr("projects-new-task"))
            .tip(if held_back {
                HELD_BACK.get()
            } else {
                tr("projects-new-task-tip")
            })
            .loading(app.is_creating())
            .on_click(move |_, _, cx| {
                start.update(cx, |app, cx| app.new_project_task(project, cx));
            })
    }

    /// The menu beside New Task: Rename and Delete….
    fn menu_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let app = self.app.clone();
        let project = self.project(cx);
        let name = self
            .info(cx)
            .map(|info| info.name.clone())
            .unwrap_or_default();
        Button::new("project-menu")
            .dense()
            .ghost()
            .icon(IconName::Ellipsis)
            .tip(tr("projects-actions"))
            .dropdown_menu(move |menu, window, cx| {
                let rename = view.clone();
                let (app, name) = (app.clone(), name.clone());
                Menu::new()
                    .row(
                        Row::new(tr("main-window-rename"))
                            .icon(Lucide::Pencil)
                            .on_click(move |_, window, cx| {
                                let view = rename.clone();
                                // After the menu has closed and given focus back,
                                // so the name keeps it.
                                window.defer(cx, move |window, cx| {
                                    // The view is gone only when its window closed.
                                    let _gone = view.update(cx, |this, cx| {
                                        this.start_renaming(window, cx);
                                    });
                                });
                            }),
                    )
                    .row(
                        Row::new(tr("main-window-delete"))
                            .icon(Lucide::Trash)
                            .danger()
                            .on_click(move |_, window, cx| {
                                let (app, name) = (app.clone(), name.clone());
                                // After the menu has closed, so the question takes
                                // the focus.
                                window.defer(cx, move |window, cx| {
                                    confirm_delete(
                                        deletion_question(&name).into(),
                                        DELETION_NOTE.into(),
                                        move |cx| {
                                            app.update(cx, |app, cx| {
                                                app.delete_project(project, cx);
                                            });
                                        },
                                        window,
                                        cx,
                                    );
                                });
                            }),
                    )
                    .build(menu, window, cx)
            })
    }
}
