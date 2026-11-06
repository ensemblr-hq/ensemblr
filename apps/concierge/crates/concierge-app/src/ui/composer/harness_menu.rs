//! The composer's Harness button and its menu: the installed Harnesses,
//! the Task's checked, each with its mark and the line that says what it
//! runs. The button shows until the first message (ADR 0088).

use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use std::rc::Rc;

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use gpui::{App, Entity, IntoElement, px};
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu};

use crate::model::harness::{offers_harness, pick_detail};
use crate::state::composer::ComposerState;
use crate::state::task::TaskModel;
use crate::ui::access::{MENU_WIDTH, choice_with_icon};
use crate::ui::harness_mark::harness_mark;

/// What picking a Harness does.
pub(crate) type Choose = Rc<dyn Fn(Harness, &mut App)>;

/// The Harness `task` runs on, and the menu that changes it. Only while
/// the Task has had no message, can be written to, and more than one
/// Harness is installed. Not `labelled`, it is the Harness's mark alone,
/// named in its tooltip, so the Account beside it has the room.
pub(crate) fn harness_picker(
    task: &Entity<TaskModel>,
    state: &Entity<ComposerState>,
    labelled: bool,
    cx: &App,
) -> Option<impl IntoElement> {
    let task = task.read(cx);
    let offered = task.app().read(cx).new_task_harness().offered().to_vec();
    let can_change = task.info().is_some_and(|info| info.can_change_harness);
    if !offers_harness(can_change, task.can_write(), &offered) {
        return None;
    }
    let current = task.harness();
    let state = state.clone();
    let choose: Choose = Rc::new(move |harness, cx| {
        state.update(cx, |state, cx| state.set_harness(harness, cx));
    });
    Some(
        Button::new("harness")
            .dense()
            .ghost()
            .icon(harness_mark(current))
            .when(labelled, |button| button.label(current.to_string()))
            .dropdown_caret(true)
            .loading(task.is_changing_harness())
            .disabled(task.is_sending())
            .tip(if labelled {
                "The agent for this Task. Set before sending.".to_owned()
            } else {
                format!("{current}: the agent for this Task. Set before sending.")
            })
            .dropdown_menu(move |menu, _, _| harness_menu(menu, current, &offered, &choose)),
    )
}

/// `offered`, with `current` checked. Picking the checked one does nothing.
fn harness_menu(
    menu: PopupMenu,
    current: Harness,
    offered: &[Harness],
    choose: &Choose,
) -> PopupMenu {
    offered.iter().fold(
        menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
        |menu, &harness| {
            let checked = harness == current;
            let choose = Rc::clone(choose);
            menu.item(
                choice_with_icon(
                    MENU_WIDTH,
                    Some(harness_mark(harness)),
                    harness.to_string(),
                    pick_detail(harness),
                    checked,
                    false,
                )
                .on_click(move |_, _, cx| {
                    if !checked {
                        choose(harness, cx);
                    }
                }),
            )
        },
    )
}
