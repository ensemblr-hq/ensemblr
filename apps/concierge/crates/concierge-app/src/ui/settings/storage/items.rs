//! One file or folder in the Storage pane: its path, what it is and its
//! size, and the ways to open it, show it in the file manager and move it
//! to the trash.

use ensemblr_ui::tooltip::Tipped as _;
use std::path::Path;

use concierge_client::{StorageItem, StorageItemKind};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::file_name;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::assets::IconName as Lucide;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::super::parts::{code, note};
use super::confirm::{TrashQuestion, confirm_trash};
use crate::model::network::shown_path;
use crate::model::storage::{TrashButton, item_facts, kind_label, trash_button};
use crate::state::storage::StorageModel;
use crate::words::{msg, tr_with};

/// How far an item's row is indented under its Task, past the chevron.
pub(super) const NESTED_INDENT: f32 = ensemblr_ui::space::PAGE;

/// What an item's row needs besides the item.
pub(super) struct ItemRow<'a> {
    /// A name for its element ids, unique in the pane.
    pub(super) key: String,
    pub(super) model: &'a Entity<StorageModel>,
    pub(super) home: Option<&'a Path>,
    /// Whether its Move to Trash can't be used now.
    pub(super) locked: bool,
    /// How far it is indented.
    pub(super) indent: f32,
    /// Whether to name what it is before its size.
    pub(super) labelled: bool,
}

/// `item`'s row: an icon, its name and what it is, the path, and its
/// buttons. `row` says how to draw it and `cx` gives the theme. Returns the
/// element.
///
/// A Scratch or a session file is named by an id, so it leads with what it
/// is and its id stays in its path; an Output names itself. The whole path,
/// for inspecting and copying, is quieter under the rest.
pub(super) fn item_row(item: &StorageItem, row: &ItemRow<'_>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let icon = if item.directory {
        IconName::Folder
    } else {
        IconName::File
    };
    let named_by_id = matches!(
        item.kind,
        StorageItemKind::Scratch { .. }
            | StorageItemKind::ClaudeCode
            | StorageItemKind::Codex
            | StorageItemKind::Pi
            | StorageItemKind::Muse
    );
    let title = if named_by_id {
        kind_label(item).to_owned()
    } else {
        file_name(&item.path)
    };
    let facts = if row.labelled && !named_by_id {
        format!("{} · {}", kind_label(item), item_facts(item))
    } else {
        item_facts(item)
    };
    h_flex()
        .items_start()
        .gap_2()
        .pl(px(12. + row.indent))
        .pr_2()
        .py_2()
        .child(
            div()
                .pt_0p5()
                .child(Icon::new(icon).small().text_color(theme.muted_foreground)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_body()
                        .truncate()
                        .text_color(if item.exists {
                            theme.foreground
                        } else {
                            theme.muted_foreground
                        })
                        .child(title),
                )
                .child(note(facts, cx).when(!item.exists, |line| line.text_color(theme.warning)))
                .child(
                    code(shown_path(&item.path, row.home), cx)
                        .truncate()
                        .text_color(theme.muted_foreground),
                ),
        )
        .child(actions(item, row))
        .into_any_element()
}

/// Open, Show in the file manager and Move to Trash, for what is there.
fn actions(item: &StorageItem, row: &ItemRow<'_>) -> impl IntoElement {
    let id = |what: &str| SharedString::from(format!("{what}-{}", row.key));
    let (opened, revealed) = (item.path.clone(), item.path.clone());
    h_flex().flex_none().gap_1().when(item.exists, |actions| {
        actions
            .child(
                Button::new(id("open"))
                    .dense()
                    .ghost()
                    .icon(IconName::ExternalLink)
                    .tip(msg("settings-storage-open"))
                    .on_click(move |_, _, cx| cx.open_with_system(&opened)),
            )
            .child(
                Button::new(id("reveal"))
                    .dense()
                    .ghost()
                    .icon(IconName::FolderOpen)
                    .tip(msg("settings-storage-show"))
                    .on_click(move |_, _, cx| cx.reveal_path(&revealed)),
            )
            .children(trash_action(item, row, id("trash")))
    })
}

/// Move to Trash, behind its question; disabled, saying why, for what
/// can't go; none for what is gone.
///
/// `item` decides whether it can go, `row` supplies the lock and the model, and
/// `id` identifies the button and its probe.
fn trash_action(item: &StorageItem, row: &ItemRow<'_>, id: SharedString) -> Option<Button> {
    let (tooltip, offered) = match trash_button(item)? {
        TrashButton::Offered => (msg("settings-storage-move-to-trash"), true),
        TrashButton::Unavailable(why) => (why, false),
    };
    let model = row.model.clone();
    let asked = item.clone();
    let button = Button::new(id.clone())
        .probe(id)
        .dense()
        .ghost()
        .icon(Lucide::Trash)
        .tip(tooltip)
        .disabled(row.locked || !offered)
        .on_click(move |_, window, cx| {
            let name = file_name(&asked.path);
            let question = TrashQuestion {
                title: tr_with("settings-storage-move-question", &[("name", name.into())]).into(),
                detail: None,
                items: vec![asked.clone()],
            };
            confirm_trash(question, model.clone(), window, cx);
        });
    Some(button)
}
