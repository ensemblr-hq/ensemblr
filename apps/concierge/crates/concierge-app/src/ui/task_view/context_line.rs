//! The Task's context, on one quiet line under its composer: its Access
//! level and Approval mode, the Connectors it gets, and its Folders with
//! the button that attaches another. Small muted text whose controls show
//! only under the pointer; it wraps in a narrow window, and every menu and
//! panel it opens hangs upward.

use concierge_client::TaskInfo;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, Context, DismissEvent, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::menu::PopupMenu;
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, h_flex};

use super::TaskView;
use super::reach::reach_picker;
use crate::model::folder_mode::attach_choices;
use crate::ui::connectors::connectors_popover;
use crate::ui::folder_mode::mode_menu;
use crate::ui::folders::{attach_trigger, folder_chips};

impl TaskView {
    /// The line for the Task `info`: what it may do and the Connectors it
    /// gets, then the places it reaches, each group kept whole as the line
    /// wraps.
    pub(super) fn context_line(&self, info: &TaskInfo, cx: &Context<'_, Self>) -> impl IntoElement {
        let project = info
            .project
            .and_then(|id| self.model.read(cx).app().read(cx).projects().get(id));
        let chips = folder_chips(&self.model, info, project, cx);
        let labelled = chips.is_empty();
        h_flex()
            .id("task-context")
            .debug_selector(|| "task-context".to_owned())
            .w_full()
            .flex_wrap()
            .gap_x_3()
            .gap_y_1()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .child(reach_picker(
                        &self.model,
                        info,
                        self.model.read(cx).is_changing_access(),
                        cx,
                    ))
                    .children(self.connectors_button(cx)),
            )
            // A hairline between what the Task may do and where it works,
            // so the two groups read apart.
            .child(ensemblr_ui::composer_frame::line_rule(cx))
            .child(
                h_flex()
                    .debug_selector(|| "task-folders".to_owned())
                    .max_w_full()
                    .min_w_0()
                    .flex_wrap()
                    .gap_1()
                    .children(chips)
                    .child(self.folder_button(labelled, cx)),
            )
    }

    /// How many Connectors the Task gets, opening the list where it can
    /// choose otherwise, once the daemon has said.
    fn connectors_button(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let view = cx.entity().downgrade();
        let popover = connectors_popover(
            &self.connectors,
            (&self.connector_list, &self.connector_others),
            self.model.read(cx).harness(),
            self.connectors_open,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_connectors_open(open, cx));
            },
            &self.connectors_lift,
            cx,
        )?
        .offset(px(ensemblr_ui::parts::POPOVER_OFFSET));
        Some(
            div()
                .relative()
                .flex_none()
                .child(popover)
                .child(self.connectors_lift.trigger()),
        )
    }

    /// The Task's links to Ensemblr Projects, which its Connectors panel
    /// picks, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn ensemblr_links(
        &self,
        cx: &gpui::App,
    ) -> Option<gpui::Entity<crate::state::ensemblr_links::EnsemblrLinksModel>> {
        self.connector_list.read(cx).links().cloned()
    }

    /// Add Folder and its menu of the two modes, just above the button.
    /// The menu's surface is the composer's, so it opens in a raised
    /// popover frame: over the composer, a bare menu would blend into it.
    fn folder_button(&self, labelled: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let open = self.folder_menu.clone();
        let popover = ensemblr_ui::chrome::overlay(Popover::new("task-attach-folder"), cx)
            .p_0()
            .anchor(Anchor::BottomLeft)
            .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
            .trigger(attach_trigger(&self.model, labelled, cx))
            .open(open.is_some())
            .on_open_change(move |open: &bool, window, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_folder_menu(open, window, cx));
            })
            .when_some(open, |popover, menu| {
                popover.content(move |_, _, _| menu.clone())
            });
        div().flex_none().child(popover)
    }

    /// Opens Add Folder's menu, the keyboard in it, or closes it. It stays
    /// shut while the Task holds back changes, as its button is off.
    fn set_folder_menu(&mut self, open: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !open || self.model.read(cx).held_back(cx) {
            if self.folder_menu.take().is_some() {
                cx.notify();
            }
            return;
        }
        let model = self.model.clone();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let model = model.clone();
            mode_menu(menu, attach_choices(), window, cx, move |mode, _, cx| {
                model.update(cx, |model, cx| model.attach_folder(mode, cx));
            })
        });
        // A pick or ⎋ dismisses the menu, and the popover with it.
        cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            if this.folder_menu.take().is_some() {
                cx.notify();
            }
        })
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.folder_menu = Some(menu);
        cx.notify();
    }

    /// Opens or closes the Connectors panel.
    pub(crate) fn set_connectors_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.connectors_open != open {
            self.connectors_open = open;
            cx.notify();
        }
    }
}
