//! The strip above the Composer that warns before a message goes out that
//! the Task has Folders this Machine hasn't mapped, which Claude then
//! doesn't reach (ADR 0076): map them, or send without them.

use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    WeakEntity, px,
};
use gpui_component::button::Button;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use super::Composer;
use crate::model::folders::{Unmapped, warning};
use crate::model::harness::wont_reach_folder;
use crate::state::task::TaskModel;

/// What the strip says when the daemon refused a message for Folders it
/// can't name here, such as when this Machine's list of them is out of date.
const REFUSED: &str = "A Folder isn't on this Machine.";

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
        refusal.map_or_else(|| REFUSED.to_owned(), str::to_owned)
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
        .xsmall()
        .outline()
        .label(if several {
            "Send without them"
        } else {
            "Send without it"
        })
        .tooltip(wont_reach_folder(task.read(cx).harness()))
        .disabled(blocked)
        .on_click(move |_, _, cx| {
            // The view is gone only when its window closed.
            let _gone = composer.update(cx, |this, cx| this.send_without_unmapped(cx));
        });
    Some(
        v_flex()
            .id("unmapped-folders")
            .debug_selector(|| "unmapped-folders".to_owned())
            .w_full()
            .mb_1p5()
            .px_2p5()
            .py_2()
            .gap_1p5()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().warning.opacity(0.4))
            .bg(cx.theme().warning.opacity(0.1))
            .text_sm()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .small()
                            .text_color(cx.theme().warning),
                    )
                    .child(gpui::div().min_w_0().flex_1().child(said)),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_1p5()
                    .pl(px(24.))
                    .children(maps)
                    .child(without),
            )
            .into_any_element(),
    )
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
        format!("Map {}…", folder.name())
    } else {
        "Map…".to_owned()
    };
    Button::new(("map-folder", index))
        .xsmall()
        .outline()
        .label(label)
        .tooltip(match &folder.attached_on {
            Some(machine) => format!("Attached on {machine} as {}", path.display()),
            None => path.display().to_string(),
        })
        .on_click(move |_, _, cx| {
            let path = path.clone();
            task.update(cx, |task, cx| task.map_folder(target, path, cx));
        })
}
