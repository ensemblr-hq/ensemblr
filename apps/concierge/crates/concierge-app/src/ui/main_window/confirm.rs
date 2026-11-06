//! The question the sidebar asks before it deletes a Task, a Project or an
//! Automation, and the one the Project screen asks before it detaches a
//! Folder. Deleting a Task also lists the files it made outside its
//! Scratch, each with a checkbox, unchecked: the ones the user checks go to
//! the trash with it (ADR 0051).

use std::path::PathBuf;
use std::rc::Rc;

use concierge_client::StorageItem;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    App, AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::ButtonVariant;
use gpui_component::checkbox::Checkbox;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, WindowExt as _, h_flex, v_flex};

use crate::model::network::shown_path;
use crate::model::previews::size;
use crate::model::storage::deletion::{Deletion, Picked, description};

/// How wide the question before deleting a Task is when it lists files.
const WIDTH: f32 = 560.;

/// How tall the list of files gets before it scrolls.
const LIST_HEIGHT: f32 = 220.;

/// Asks the user whether to delete what `title` names, saying in
/// `description` what goes with it, and calls `delete` when they say yes.
/// Cancel, Escape or clicking away deletes nothing.
pub(crate) fn confirm_delete(
    title: SharedString,
    description: SharedString,
    delete: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    confirm(
        Question {
            title,
            description,
            ok: "Delete",
            variant: ButtonVariant::Danger,
        },
        delete,
        window,
        cx,
    );
}

/// A question before doing something: what it asks, what follows, and the
/// button that does it.
pub(crate) struct Question {
    pub(crate) title: SharedString,
    pub(crate) description: SharedString,
    pub(crate) ok: &'static str,
    pub(crate) variant: ButtonVariant,
}

/// Asks the user `question` and calls `act` when they choose its button.
/// Cancel, Escape or clicking away does nothing.
pub(crate) fn confirm(
    question: Question,
    act: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let act = Rc::new(act);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let act = Rc::clone(&act);
        alert
            .confirm()
            .title(question.title.clone())
            .description(question.description.clone())
            .ok_text(question.ok)
            .ok_variant(question.variant)
            .on_ok(move |_, _, cx| {
                act(cx);
                true
            })
    });
}

/// Asks whether to delete the Task `title` names. `deletion` is what goes
/// with it, when the daemon measured it, and `note` what its Run keeps.
/// `delete` gets the files outside its Scratch the user checked.
pub(crate) fn confirm_delete_task(
    title: SharedString,
    deletion: Option<Deletion>,
    note: Option<&str>,
    delete: impl Fn(Vec<PathBuf>, &mut App) + 'static,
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
    let picks = cx.new(|_| DeletePicks::new(elsewhere));
    let delete = Rc::new(delete);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let (delete, picks) = (Rc::clone(&delete), picks.clone());
        alert
            .confirm()
            .width(px(WIDTH))
            .title(title.clone())
            .description(v_flex().gap_3().child(text.clone()).child(picks.clone()))
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                let checked = picks.read(cx).picked.paths();
                delete(checked, cx);
                true
            })
    });
}

/// The files a Task made outside its Scratch, each with its checkbox.
pub(crate) struct DeletePicks {
    items: Vec<StorageItem>,
    picked: Picked,
    /// The user's home, to show paths under it from `~`.
    home: Option<PathBuf>,
}

impl DeletePicks {
    fn new(items: Vec<StorageItem>) -> Self {
        Self {
            items,
            picked: Picked::default(),
            home: std::env::var_os("HOME").map(PathBuf::from),
        }
    }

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
}

impl Render for DeletePicks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
