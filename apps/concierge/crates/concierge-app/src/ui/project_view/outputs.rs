//! The Outputs tab: every Output of every Task in the Project, the most
//! recently changed first, each with the Task it came from. A click opens
//! one and a right click opens the menu the Task's Outputs panel has
//! (`ui::file_menu`); the Task's title opens the Task. Work files stay
//! out (ADR 0057). A file only another Machine has says "On" it and opens
//! nothing (ADR 0076).

use ensemblr_ui::parts::SmallText as _;
use gpui::{
    AnyElement, Context, ElementId, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::{ProjectView, clickable, failed, loading};
use crate::model::projects::screen::{OutputRow, output_rows};
use crate::state::project::Read;
use crate::ui::file_menu::{FileTarget, MenuHost, file_element};
use crate::ui::outputs::file_location;
use crate::ui::parts::{file_icon, file_name, muted, now_ms};
use crate::ui::settings::parts::section;

/// How wide the column with each Output's Task gets.
const TASK_WIDTH: f32 = 200.;

impl ProjectView {
    pub(super) fn outputs_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let body = match self.model.read(cx).outputs() {
            Read::Loading => loading(cx),
            Read::Failed(_) => failed("retry-project-outputs", "the Outputs", &self.model, cx),
            Read::Loaded(outputs) if outputs.is_empty() => muted(
                "No Outputs yet. The files this Project's Tasks make or change show up here.",
                cx,
            )
            .into_any_element(),
            Read::Loaded(outputs) => {
                let rows = output_rows(outputs, self.app.read(cx).tasks(), now_ms());
                v_flex()
                    .gap_1()
                    .children(rows.into_iter().map(|row| self.output_row(&row, cx)))
                    .into_any_element()
            }
        };
        section(
            "Outputs",
            Some(
                "The files this Project's Tasks made or changed, the most recently changed \
                 first. Right-click one for more.",
            ),
            body,
            cx,
        )
        .into_any_element()
    }

    /// One Output: its icon, its name and its folder, and on the right the
    /// Task it came from and when it last changed.
    ///
    /// The row is keyed by the file and the Task, not by its place in the
    /// list, so a hover or an open menu stays on it when the list reorders.
    fn output_row(&self, output: &OutputRow, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let key = ElementId::from(SharedString::from(format!(
            "project-output-{}-{}",
            output.path.display(),
            output.task.map(|task| task.to_string()).unwrap_or_default()
        )));
        let (full_path, folder) = file_location(&output.path, output.elsewhere.as_deref());
        let full_path = SharedString::from(full_path);
        let row = h_flex()
            .id(key.clone())
            .gap_3()
            .px_2()
            .py_2()
            .rounded_md()
            .tooltip(move |window, cx| Tooltip::new(full_path.clone()).build(window, cx))
            .child(
                file_icon(&output.path)
                    .small()
                    .text_color(theme.muted_foreground),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(file_name(&output.path)),
                    )
                    .child(
                        div()
                            .text_small()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(folder),
                    ),
            )
            .child(self.output_task(key, output, cx));
        if output.elsewhere.is_some() {
            // Nothing here to open or show.
            return row
                .debug_selector(|| "elsewhere-output".to_owned())
                .opacity(0.6)
                .into_any_element();
        }
        let target = FileTarget::of(&output.path);
        file_element(clickable(row, cx), target, MenuHost::Own, &self.app)
    }

    /// The Task an Output came from, which a click opens, and when the file
    /// last changed. A Task deleted meanwhile has nothing to open.
    fn output_task(
        &self,
        key: ElementId,
        output: &OutputRow,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let title = div()
            .id((key, "task"))
            .max_w_full()
            .truncate()
            .text_small()
            .text_color(theme.muted_foreground)
            .child(output.task_title.clone());
        let title = match output.task {
            Some(task) => {
                let app = self.app.clone();
                let link = theme.foreground;
                title
                    .cursor_pointer()
                    .hover(move |style| style.text_color(link).underline())
                    // A press or a click on the title is the title's: it
                    // neither opens the file nor its menu.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        app.update(cx, |app, cx| app.select(Some(task), cx));
                    })
                    .into_any_element()
            }
            None => title.into_any_element(),
        };
        v_flex()
            .flex_none()
            .max_w(px(TASK_WIDTH))
            .items_end()
            .child(title)
            .children(output.changed.clone().map(|changed| {
                div()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(changed)
            }))
            .into_any_element()
    }
}
