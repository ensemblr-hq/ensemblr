//! The composer's model picker and the Thinking picker beside it (r6
//! XB3): the model menu lists each provider's models under its name, the
//! one in use checked, as Settings' Models pane does (`ui::model_picks`);
//! the Thinking button shows the level and opens the levels directly. ⌥P
//! opens the model menu; ⌥T still cycles the level.

use std::rc::Rc;

use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Choose, MENU_WIDTH, Pick, PickGroup, pick_menu};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::h_flex;
use gpui_component::menu::PopupMenu;
use gpui_component::popover::Popover;

use super::ComposerView;
use crate::command::CommandId;
use crate::command::chat::ChatTabCommand;
use crate::model::chat::composer::pickable;
use crate::strings::chat::composer as words;
use crate::strings::settings_rows::models::provider;
use crate::ui::model_picks::{Offer, kept_level, model_picks};
use crate::ui::sidebar::nav::tip_with_keys;

impl ComposerView {
    /// The model's button, then the Thinking button while the model has
    /// levels.
    pub(super) fn picker_buttons(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .gap_1()
            .child(self.model_button(cx))
            .children(self.thinking_button(cx))
    }

    /// The model the tab runs on, which opens the model menu.
    fn model_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let (model, _) = state.model(cx);
        let label = model_label(state.catalogue(), model.as_deref());
        let open = self.picker.clone();
        Popover::new("composer-picker")
            .appearance(false)
            .overlay_closable(false)
            .anchor(Anchor::BottomLeft)
            .trigger(
                Button::new("composer-picker-button")
                    .ghost()
                    .dense()
                    .label(label)
                    .dropdown_caret(true)
                    .tip(tip_with_keys(
                        words::PICK_MODEL,
                        CommandId::ChatTab(ChatTabCommand::ToggleModelPicker),
                    ))
                    .probe("composer-picker-button"),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_picker(window, cx);
                } else if this.picker.take().is_some() {
                    cx.notify();
                }
            }))
            .when_some(open, |popover, menu| {
                popover
                    .content(move |_, _, _| div().probe("composer-picker-menu").child(menu.clone()))
            })
    }

    /// The level the model thinks at, which opens the levels; none for a
    /// model without levels.
    fn thinking_button(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let state = self.state.read(cx);
        let (model, level) = state.model(cx);
        let entry = state
            .catalogue()
            .and_then(|catalogue| find(catalogue, model.as_deref()))?;
        let running = level.or(entry.default_level)?;
        let open = self.thinking.clone();
        Some(
            Popover::new("composer-thinking")
                .appearance(false)
                .overlay_closable(false)
                .anchor(Anchor::BottomLeft)
                .trigger(
                    Button::new("composer-thinking-button")
                        .ghost()
                        .dense()
                        .label(words::level(running))
                        .dropdown_caret(true)
                        .tip(tip_with_keys(
                            words::THINKING,
                            CommandId::ChatTab(ChatTabCommand::CycleThinking),
                        ))
                        .probe("composer-thinking-button"),
                )
                .open(open.is_some())
                .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                    if *open {
                        this.open_thinking(window, cx);
                    } else if this.thinking.take().is_some() {
                        cx.notify();
                    }
                }))
                .when_some(open, |popover, menu| {
                    popover.content(move |_, _, _| {
                        div().probe("composer-thinking-menu").child(menu.clone())
                    })
                })
                .into_any_element(),
        )
    }

    /// Opens the model menu: the catalogue by provider, other Harnesses'
    /// models held once the Session has sent.
    pub(super) fn open_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.state.clone();
        let pinned = self.facts.pinned;
        let catalogue = state.read(cx).catalogue().cloned().unwrap_or_default();
        let (current, level) = state.read(cx).model(cx);
        let current = find(&catalogue, current.as_deref()).map(|entry| entry.id.clone());
        let held = move |entry: &ModelEntry| {
            (!pickable(entry, pinned)).then(|| words::other_harness(&provider(&entry.provider)))
        };
        let picks = model_picks(
            &catalogue,
            &Offer {
                current: current.as_deref(),
                none: None,
                listed: &|_| true,
                held: &held,
            },
        );
        let models = picks.models;
        let choose: Choose = Rc::new(move |index, _, cx| {
            if let Some(Some(entry)) = models.get(index)
                && pickable(entry, pinned)
            {
                let level = kept_level(entry, level);
                state.update(cx, |state, cx| state.pick_model(entry, level, cx));
            }
        });
        let groups = picks.groups;
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            if groups.is_empty() {
                return Menu::new()
                    .row(Row::new(words::NO_MODELS).disabled(true))
                    .build(menu.min_w(gpui::px(MENU_WIDTH)), window, cx);
            }
            pick_menu(menu, MENU_WIDTH, &groups, &choose, window, cx)
        });
        self.picker = Some(Self::opened(&menu, window, cx, |this| this.picker = None));
    }

    /// Opens the levels of the tab's model, the one it runs at checked.
    fn open_thinking(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.state.clone();
        let (model, level) = state.read(cx).model(cx);
        let Some(entry) = state
            .read(cx)
            .catalogue()
            .and_then(|catalogue| find(catalogue, model.as_deref()))
            .cloned()
        else {
            return;
        };
        let running = level.or(entry.default_level);
        let group = PickGroup {
            heading: Some(words::THINKING.into()),
            picks: entry
                .levels
                .iter()
                .map(|offered| Pick {
                    label: level_label(&entry, *offered),
                    detail: SharedString::default(),
                    checked: running == Some(*offered),
                })
                .collect(),
            held: None,
        };
        let levels = entry.levels.clone();
        let choose: Choose = Rc::new(move |index, _, cx| {
            if let Some(offered) = levels.get(index).copied() {
                state.update(cx, |state, cx| state.pick_model(&entry, Some(offered), cx));
            }
        });
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            pick_menu(
                menu,
                THINKING_WIDTH,
                std::slice::from_ref(&group),
                &choose,
                window,
                cx,
            )
        });
        self.thinking = Some(Self::opened(&menu, window, cx, |this| this.thinking = None));
    }

    /// Gives `menu` the keyboard, and the field the keyboard back once
    /// `close` has forgotten it.
    fn opened(
        menu: &Entity<PopupMenu>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
        close: fn(&mut Self),
    ) -> Entity<PopupMenu> {
        cx.subscribe_in(
            menu,
            window,
            move |this, _, _: &DismissEvent, window, cx| {
                close(this);
                this.focus(window, cx);
                cx.notify();
            },
        )
        .detach();
        menu.focus_handle(cx).focus(window, cx);
        cx.notify();
        menu.clone()
    }
}

/// The Thinking menu's width: a level is a word or two.
const THINKING_WIDTH: f32 = 220.;

/// A level's name in the Thinking menu, the model's default saying so.
fn level_label(entry: &ModelEntry, level: ThinkingLevel) -> SharedString {
    let name = words::level(level);
    if entry.default_level == Some(level) {
        format!("{name} ({})", words::DEFAULT_LEVEL.to_lowercase()).into()
    } else {
        name.into()
    }
}

/// The model button's label: the model's name.
fn model_label(catalogue: Option<&Catalogue>, model: Option<&str>) -> SharedString {
    catalogue
        .and_then(|catalogue| find(catalogue, model))
        .map_or_else(
            || model.unwrap_or(words::DEFAULT_MODEL).to_owned(),
            |entry| entry.display_name.clone(),
        )
        .into()
}

/// The catalogue's entry for `model`, or its default for `None`.
fn find<'a>(catalogue: &'a Catalogue, model: Option<&str>) -> Option<&'a ModelEntry> {
    catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .find(|entry| model.map_or(entry.is_default, |model| entry.id == model))
}
