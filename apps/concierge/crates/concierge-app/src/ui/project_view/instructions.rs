//! The last three tabs: the Instructions, previewed with Edit in editor;
//! the files in the Project's Memory, which open in the user's editor and
//! can be deleted; and its Connectors, inline rather than in the sidebar
//! menu's dialog.

use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::Path;

use concierge_client::{InstructionsPreview, MemoryFile};
use ensemblr_ui::parts::Dense as _;
use gpui::assets::IconName as Lucide;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, rems,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::memory::confirm_delete;
use super::{ProjectView, clickable, failed, loading};
use crate::model::connectors::PROJECT_LINE;
use crate::model::projects::screen::{MEMORY_EMPTY, MEMORY_LINE, is_memory_index, memory_name};
use crate::state::project::Read;
use crate::ui::conflicts::{self, conflict_badge};
use crate::ui::file_menu::{FileTarget, MenuHost, file_element};
use crate::ui::markdown;
use crate::ui::parts::{file_icon, muted};
use crate::ui::settings::parts::{alert, group, note, section};

/// Whether `copy` is a Conflict copy of the Instructions, which sit
/// beside `CLAUDE.md`, rather than of a file in the Memory.
fn is_instructions_copy(copy: &Path) -> bool {
    copy.file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with("CLAUDE.conflict-"))
}

impl ProjectView {
    pub(super) fn instructions_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let preview = match self.model.read(cx).instructions() {
            Read::Loading => loading(cx),
            Read::Failed(_) => failed(
                "retry-project-instructions",
                "the Instructions",
                &self.model,
                cx,
            ),
            Read::Loaded(preview) if preview.text.trim().is_empty() => muted(
                "No Instructions yet. Write down how the agent should work in this Project: who \
                 it's for, what to keep in mind, what to avoid.",
                cx,
            )
            .into_any_element(),
            Read::Loaded(preview) => preview_box(preview, cx),
        };
        let body = v_flex()
            .gap_3()
            .children(self.conflicts_row("instructions-conflicts", true, cx))
            .child(preview)
            .child(h_flex().child(self.edit_button(cx)));
        section(
            "Instructions",
            Some(
                "Every agent follows these in every Task of this Project: Claude Code, Codex and \
                 Pi. They're the Project's CLAUDE.md.",
            ),
            body,
            cx,
        )
        .into_any_element()
    }

    /// Edit in editor: opens the Instructions in the user's editor, making
    /// the file the first time. The preview follows when the window comes
    /// back to the front.
    fn edit_button(&self, cx: &Context<'_, Self>) -> Button {
        let project = self.project(cx);
        let open = self.app.clone();
        Button::new("edit-project-instructions")
            .dense()
            .outline()
            .icon(Lucide::Pencil)
            .label("Edit in editor")
            .disabled(!self.app.read(cx).connected())
            .on_click(move |_, _, cx| {
                open.update(cx, |app, cx| app.open_instructions(project, cx));
            })
    }

    pub(super) fn memory_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        let body = match self.model.read(cx).memory() {
            Read::Loading => loading(cx),
            Read::Failed(_) => failed("retry-project-memory", "the Memory", &self.model, cx),
            Read::Loaded(memory) if memory.files.is_empty() => {
                muted(MEMORY_EMPTY, cx).into_any_element()
            }
            Read::Loaded(memory) => group(
                memory
                    .files
                    .iter()
                    .map(|file| self.memory_row(file, cx))
                    .collect(),
                cx,
            )
            .into_any_element(),
        };
        let refusal = self.model.read(cx).memory_refusal().map(|refusal| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                refusal.to_owned(),
                cx,
            )
        });
        let body = v_flex()
            .gap_3()
            .children(self.conflicts_row("memory-conflicts", false, cx))
            .children(refusal)
            .child(body);
        section("Memory", Some(MEMORY_LINE), body, cx).into_any_element()
    }

    /// The badge that lists the Conflict copies of the Instructions, or of
    /// the Memory when `instructions` is false (ADR 0075), with what a copy
    /// is beside it. `None` while there are none.
    fn conflicts_row(
        &self,
        id: &'static str,
        instructions: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let mut info = self.info(cx)?.clone();
        info.conflicts
            .retain(|copy| is_instructions_copy(copy) == instructions);
        let badge = conflict_badge(id, &info, &self.app, cx)?;
        Some(
            h_flex()
                .gap_2()
                .child(badge)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(muted(conflicts::MESSAGE, cx)),
                )
                .into_any_element(),
        )
    }

    /// One file of the Memory: its name and what it is about, and Delete…
    /// for every file but the index. A click opens it in the user's
    /// editor, and a right click opens the menu files have everywhere.
    fn memory_row(&self, file: &MemoryFile, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let file_name = file
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let delete = (!is_memory_index(&file.path)).then(|| self.delete_button(&file_name, cx));
        let row = h_flex()
            .id(SharedString::from(format!(
                "project-memory-{}",
                file.path.display()
            )))
            .gap_3()
            .px_3()
            .py_3()
            .child(
                file_icon(&file.path)
                    .small()
                    .text_color(theme.muted_foreground),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_body().truncate().child(memory_name(&file.path)))
                    .children(
                        file.description
                            .clone()
                            .map(|description| note(description, cx)),
                    ),
            )
            .children(delete);
        file_element(
            clickable(row, cx),
            FileTarget::file(&file.path),
            MenuHost::Own,
            &self.app,
        )
    }

    /// Delete… for the Memory file `file_name`: asks first. It sits in a box
    /// that takes the click, so the row doesn't open the file as well.
    fn delete_button(&self, file_name: &str, cx: &Context<'_, Self>) -> AnyElement {
        let (name, model) = (file_name.to_owned(), self.model.clone());
        let deleting = model.read(cx).is_deleting_memory(file_name);
        let selector = format!("delete-memory-{file_name}");
        div()
            .id(SharedString::from(format!("delete-memory-box-{file_name}")))
            .debug_selector(move || selector.clone())
            .flex_none()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(
                Button::new(SharedString::from(format!("delete-memory-{file_name}")))
                    .dense()
                    .ghost()
                    .icon(Lucide::Trash)
                    .tip("Delete…")
                    .disabled(deleting)
                    .on_click(move |_, window, cx| {
                        confirm_delete(name.clone(), model.clone(), window, cx);
                    }),
            )
            .into_any_element()
    }

    pub(super) fn connectors_section(&self, cx: &Context<'_, Self>) -> AnyElement {
        section(
            "Connectors",
            Some(PROJECT_LINE),
            self.connectors.clone(),
            cx,
        )
        .into_any_element()
    }
}

/// The start of the Instructions in a framed box, as tall as they are: the
/// tab's column scrolls. A note under it says when the file goes on.
fn preview_box(preview: &InstructionsPreview, cx: &Context<'_, ProjectView>) -> AnyElement {
    v_flex()
        .gap_1()
        .child(
            div()
                .id("project-instructions-preview")
                .rounded_lg()
                .border_1()
                .border_color(cx.theme().border)
                .px_4()
                .py_3()
                .text_body()
                .child(
                    TextView::markdown("project-instructions-text", preview.text.clone())
                        // Headings stay small: the screen's own header is
                        // the biggest text on it.
                        .style(
                            TextViewStyle::default()
                                .paragraph_gap(rems(0.5))
                                .heading_font_size(|level, base| match level {
                                    1 | 2 => base + px(1.),
                                    _ => base,
                                }),
                        )
                        .markdown_extensions(markdown::pane_tables()),
                ),
        )
        .children(
            preview
                .truncated
                .then(|| note("Showing the start. Edit in editor shows all of it.", cx)),
        )
        .into_any_element()
}
