//! The composer's model control and the picker it opens, both shared with
//! Ensemblr (`ensemblr_ui::model_trigger`, `ensemblr_ui::model_picker`,
//! ADR 0144): the Harness's mark once the Harness is settled, then the
//! model and its level; in the picker, Favorites and each installed
//! Harness, the levels beside the list, and the Task's Access level and
//! Approval mode in the footer.

use std::rc::Rc;

use concierge_core::{AccessLevel, ApprovalMode, StarredModels};
use ensemblr_ui::model_picker::{FooterMenu, FooterOption, ModelPicker, OnPick, Pick};
use ensemblr_ui::model_trigger::model_trigger;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, App, AppContext as _, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, Styled as _, Window, div,
};
use gpui_component::popover::Popover;

use super::Composer;
use crate::model::composer::{model_choice, offered_levels, picker_label};
use crate::model::grants::{LEVELS, access_items, hold_back_levels};
use crate::model::picker::{Choice, Facts, mark, picker_data};
use crate::state::composer::ComposerState;
use crate::state::task::TaskModel;
use crate::ui::never_ask::confirm_never_ask;
use crate::ui::task_view::reach::approval_brief;

impl Composer {
    /// The model and thinking level the Task runs on, after its Harness's
    /// mark when `mark`, in the popover that opens the picker.
    pub(super) fn model_control(
        &self,
        mark_shown: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let task = self.task.read(cx);
        let models = &task.options().models;
        let current = task.info().and_then(|info| info.model.as_deref());
        let level = task.info().and_then(|info| info.thinking_level);
        let empty = models.is_empty();
        let trigger = model_trigger(
            "model",
            mark_shown.then(|| mark(task.harness())),
            picker_label(models, current, level),
        )
        .loading(task.is_changing_model())
        // Never greyed out: before the Harness starts, the picker says
        // when the models come, so "Default" doesn't read as broken.
        .tip(if empty {
            format!(
                "The models show up once {} has started",
                task.harness().agent()
            )
        } else {
            "The model and thinking level this Task runs on, from its next message".to_owned()
        });
        let open = self.picker.clone();
        let popover = ensemblr_ui::chrome::overlay(Popover::new("model-picker"), cx)
            .anchor(Anchor::BottomLeft)
            .offset(self.lift.offset())
            .p_0()
            .child(Self::overlay_probe(true, cx))
            .trigger(trigger)
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_picker(window, cx);
                } else if this.picker.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, picker| {
                popover.content(move |_, _, _| div().child(picker.clone()))
            });
        div().relative().child(popover).child(self.lift.trigger())
    }

    /// Opens the picker on the Task's models, every installed Harness's
    /// and the stars, the keyboard in its search.
    pub(crate) fn open_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let task = self.task.read(cx);
        let lists = task.app().read(cx).model_lists().clone();
        let can_change =
            task.info().is_some_and(|info| info.can_change_harness) && task.can_write();
        let facts = Facts {
            harness: task.harness(),
            can_change,
            offered: &task.options().models,
            model: task.info().and_then(|info| info.model.as_deref()),
            level: task.info().and_then(|info| info.thinking_level),
            lists: &lists,
            footer: footer(task, cx),
        };
        let (data, choices) = picker_data(&facts);
        let on_pick = on_pick(&self.task, &self.state, choices);
        let picker = cx.new(|cx| ModelPicker::new(data, on_pick, window, cx));
        cx.subscribe_in(&picker, window, |this, _, _: &DismissEvent, window, cx| {
            this.picker = None;
            this.focus(window, cx);
            cx.notify();
        })
        .detach();
        picker.focus_handle(cx).focus(window, cx);
        self.picker = Some(picker);
        cx.notify();
    }

    /// The picker, while open, for the scenes to drive.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn picker(&self) -> Option<&Entity<ModelPicker>> {
        self.picker.as_ref()
    }
}

/// The footer's two controls: the Task's Access level and Approval mode,
/// as its header's menus offer them. None for a Task the user can't
/// change.
fn footer(task: &TaskModel, cx: &App) -> Vec<FooterMenu> {
    let Some(info) = task.info() else {
        return Vec::new();
    };
    if !task.can_write() {
        return Vec::new();
    }
    let held_back = task.held_back(cx);
    let mut levels = access_items(info.access, &info.grants);
    if held_back {
        levels = hold_back_levels(levels);
    }
    let access = FooterMenu {
        heading: "Access level".into(),
        icon: "icons/shield.svg".into(),
        label: info.access.to_string().into(),
        options: levels
            .iter()
            .map(|item| FooterOption {
                label: item.level.to_string().into(),
                detail: Some(item.detail().into()),
                checked: item.current,
                disabled: item.held_back.then(|| item.detail().into()),
            })
            .collect(),
    };
    let current = info.approval_mode;
    let approval = FooterMenu {
        heading: "Approval mode".into(),
        icon: "icons/message-circle-question-mark.svg".into(),
        label: current.to_string().into(),
        options: ApprovalMode::ALL
            .into_iter()
            .map(|mode| FooterOption {
                label: mode.to_string().into(),
                detail: Some(capitalised(approval_brief(mode)).into()),
                checked: mode == current,
                disabled: (held_back && crate::model::grants::widens_approval(current, mode))
                    .then(|| crate::model::grants::HELD_BACK.into()),
            })
            .collect(),
    };
    vec![access, approval]
}

/// `text` with its first letter capitalised, as a line under a choice.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// What each pick does: a model of the Task's Harness through the Task, one
/// of another Harness by moving the Task there first (before its first
/// message), a star through the app, the footer's choices as the header's.
fn on_pick(
    task: &Entity<TaskModel>,
    state: &Entity<ComposerState>,
    choices: Vec<Choice>,
) -> OnPick {
    let task = task.clone();
    let state = state.clone();
    Rc::new(move |pick, window, cx| match pick {
        Pick::Model { model, level } => {
            let Some(choice) = choices.get(model) else {
                return;
            };
            let level = level.and_then(|at| offered_levels(&choice.model).get(at).copied());
            let picked = model_choice(&choice.model);
            let harness = choice.harness;
            if harness != task.read(cx).harness() {
                task.update(cx, |task, cx| task.move_to(harness, picked, level, cx));
            } else if level.is_some() {
                state.update(cx, |state, cx| state.set_model_and_level(picked, level, cx));
            } else {
                state.update(cx, |state, cx| state.set_model(picked, cx));
            }
        }
        Pick::Star { model, starred } => {
            let Some(choice) = choices.get(model) else {
                return;
            };
            let key = StarredModels::key(choice.harness, &choice.model.value);
            let app = task.read(cx).app().clone();
            app.update(cx, |app, cx| app.star_model(key, starred, cx));
        }
        Pick::Footer { menu: 0, option } => {
            if let Some(level) = LEVELS.get(option).copied() {
                set_access(&task, level, cx);
            }
        }
        Pick::Footer { option, .. } => {
            let Some(mode) = ApprovalMode::ALL.get(option).copied() else {
                return;
            };
            let asked = task.update(cx, |task, cx| task.pick_approval_mode(mode, cx));
            if let Some(question) = asked {
                let task = task.clone();
                confirm_never_ask(question, window, cx, move |cx| {
                    task.update(cx, |task, cx| task.set_approval_mode(mode, cx));
                });
            }
        }
        Pick::Fast(_) => {}
    })
}

/// Moves `task` to `level`, as the header's menu does.
fn set_access(task: &Entity<TaskModel>, level: AccessLevel, cx: &mut App) {
    task.update(cx, |task, cx| task.set_access_level(level, cx));
}
