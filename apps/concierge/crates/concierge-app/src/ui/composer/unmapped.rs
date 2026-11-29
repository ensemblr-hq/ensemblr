//! The strip above the Composer that warns before a message goes out that
//! the Task has Folders this Machine hasn't mapped, which Claude then
//! doesn't reach (ADR 0076): map them, or send without them.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement as _, Styled as _, WeakEntity};
use gpui_component::button::Button;
use gpui_component::{Disableable as _, IconName, h_flex};

use super::Composer;
use super::strip::warning_strip;
use crate::model::folders::{Unmapped, warning};
use crate::model::harness::wont_reach_folder;
use crate::state::task::TaskModel;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// What the strip says when the daemon refused a message for Folders it
/// can't name here, such as when this Machine's list of them is out of date.
const REFUSED: Msg = msg("composer-unmapped-refused");

/// The strip, or `None` when every Folder the Task reaches has a path here
/// and the daemon hasn't said otherwise.
pub(super) fn strip(
    task: &Entity<TaskModel>,
    composer: &WeakEntity<Composer>,
    cx: &App,
) -> Option<AnyElement> {
    let model = task.read(cx);
    let unmapped = model.unmapped_folders(cx);
    let refusal = model.unmapped_refusal();
    if unmapped.is_empty() && refusal.is_none() {
        return None;
    }
    let said = if unmapped.is_empty() {
        refusal.map_or_else(|| REFUSED.get().to_owned(), str::to_owned)
    } else {
        warning(&unmapped)
    };
    let blocked = model.is_sending() || model.outside_session(cx);
    let several = unmapped.len() > 1;
    let maps = unmapped
        .iter()
        .enumerate()
        .map(|(index, folder)| map_button(task, index, folder, several));
    let composer = composer.clone();
    let without = Button::new("send-without-unmapped")
        .dense()
        .outline()
        .label(if several {
            tr("composer-unmapped-send-without-many")
        } else {
            tr("composer-unmapped-send-without-one")
        })
        .tip(wont_reach_folder(task.read(cx).harness()))
        .disabled(blocked)
        .on_click(move |_, _, cx| {
            // The view is gone only when its window closed.
            let _gone = composer.update(cx, |this, cx| this.send_without_unmapped(cx));
        });
    let actions = h_flex()
        .flex_wrap()
        .gap_2()
        .children(maps)
        .child(without)
        .into_any_element();
    Some(warning_strip(
        "unmapped-folders",
        IconName::TriangleAlert,
        said,
        Some(actions),
        cx,
    ))
}

/// The button that asks for the directory `folder` is in here. It says
/// which Folder when the strip lists several.
fn map_button(
    task: &Entity<TaskModel>,
    index: usize,
    folder: &Unmapped,
    several: bool,
) -> impl IntoElement {
    let task = task.clone();
    let (target, path) = (folder.target, folder.folder.clone());
    let label = if several {
        tr_with(
            "composer-unmapped-map-named",
            &[("name", folder.name().into())],
        )
    } else {
        tr("composer-unmapped-map").to_owned()
    };
    Button::new(("map-folder", index))
        .dense()
        .outline()
        .label(label)
        .tip(match &folder.attached_on {
            Some(machine) => tr_with(
                "composer-unmapped-attached-on",
                &[
                    ("machine", machine.as_str().into()),
                    ("path", path.display().to_string().into()),
                ],
            ),
            None => path.display().to_string(),
        })
        .on_click(move |_, _, cx| {
            let path = path.clone();
            task.update(cx, |task, cx| task.map_folder(target, path, cx));
        })
}
