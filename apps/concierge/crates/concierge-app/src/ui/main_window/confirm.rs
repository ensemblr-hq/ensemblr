//! The question the sidebar asks before it deletes a Task, a Project or an
//! Automation, and the one the Project screen asks before it detaches a
//! Folder. Deleting a Task also lists the files it made outside its
//! Scratch, each with a checkbox, unchecked: the ones the user checks go to
//! the trash with it (ADR 0051).

use ensemblr_ui::dialog::{self, Dialog, Size};
use std::path::PathBuf;

use concierge_client::StorageItem;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::button::ButtonVariant;
use gpui_component::checkbox::Checkbox;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use crate::model::network::shown_path;
use crate::model::storage::deletion::{Deletion, Picked, description};
use crate::words::tr;
use concierge_client::readable_size as size;

/// How tall the list of files gets before it scrolls.
const LIST_HEIGHT: f32 = 220.;

/// Asks the user whether to delete what `title` names, saying in
/// `description` what goes with it, and calls `delete` when they say yes.
/// Cancel or Escape deletes nothing; the guarded sheet ignores backdrop clicks.
pub(crate) fn confirm_delete(
    title: SharedString,
    description: SharedString,
    delete: impl FnOnce(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    confirm(
        Question {
            title,
            description,
            ok: tr("main-window-confirm-delete").into(),
            variant: ButtonVariant::Danger,
        },
        delete,
        window,
        cx,
    );
}

pub(crate) use ensemblr_ui::dialog::{Question, confirm};

/// Asks whether to delete the Task `title` names. `deletion` is what goes
/// with it, when the daemon measured it, and `note` what its Run keeps.
/// `delete` gets the files outside its Scratch the user checked.
pub(crate) fn confirm_delete_task(
    title: SharedString,
    deletion: Option<Deletion>,
    note: Option<&str>,
    delete: impl FnOnce(Vec<PathBuf>, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let text: SharedString = description(deletion.as_ref(), note).into();
    let elsewhere = deletion
        .map(|deletion| deletion.elsewhere)
        .unwrap_or_default();
    if elsewhere.is_empty() {
        confirm_delete(title, text, move |cx| delete(Vec::new(), cx), window, cx);
        return;
    }
    let picks = cx.new(|_| DeletePicks {
        title,
        text,
        items: elsewhere,
        picked: Picked::default(),
        home: std::env::var_os("HOME").map(PathBuf::from),
        delete: Some(Box::new(delete)),
    });
    dialog::open(Size::Medium, &picks, window, cx);
}

/// Deletes the Task with the files picked from what it made.
type Delete = Box<dyn FnOnce(Vec<PathBuf>, &mut App)>;

/// The question before a Task with files made outside its Scratch is deleted:
/// what goes with it, then each file with its checkbox.
struct DeletePicks {
    title: SharedString,
    text: SharedString,
    items: Vec<StorageItem>,
    picked: Picked,
    /// The user's home, to show paths under it from `~`.
    home: Option<PathBuf>,
    delete: Option<Delete>,
}

impl DeletePicks {
    fn row(&self, index: usize, item: &StorageItem, cx: &Context<'_, Self>) -> impl IntoElement {
        let path = item.path.clone();
        let label = shown_path(&item.path, self.home.as_deref());
        h_flex()
            .items_start()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                Checkbox::new(("delete-output", index))
                    .checked(self.picked.contains(&item.path))
                    .on_click(cx.listener(move |this, checked: &bool, _, cx| {
                        this.picked.set(&path, *checked);
                        cx.notify();
                    }))
                    .flex_1()
                    .min_w_0()
                    .child(path_label(label, cx)),
            )
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(size(item.size)),
            )
    }

    /// The files, in a box that scrolls once it is [`LIST_HEIGHT`] tall.
    fn files(&self, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let rows: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| self.row(index, item, cx))
            .collect();
        div()
            // The frame stays put around the scroller: the scrollbar wrapper
            // scrolls its element's own border with the rows.
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.5))
            .child(
                div()
                    .id("delete-outputs")
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scrollbar()
                    .child(v_flex().py_1().children(rows)),
            )
            .into_any_element()
    }
}

impl Render for DeletePicks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(self.text.clone())
            .child(self.files(cx))
    }
}

impl Dialog for DeletePicks {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(tr("main-window-confirm-delete").into())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        if let Some(delete) = self.delete.take() {
            let checked = self.picked.paths();
            window.defer(cx, move |_, cx| delete(checked, cx));
        }
        Task::ready(Ok(true))
    }
}

/// A path in the code font, as a checkbox's label.
fn path_label(label: String, cx: &App) -> impl IntoElement {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .text_color(cx.theme().foreground)
        .child(label)
}
