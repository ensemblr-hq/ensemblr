//! The model picker both apps' composers open from
//! [`crate::model_trigger`]: a rail of Favorites and the usable
//! Harnesses, a search over a list of models, each with its mark, a star
//! and a check on the current one, the first nine on ⌘1…⌘9 (Ctrl on
//! Linux), the highlighted model's thinking levels beside it, and a
//! footer with Fast where the Harness has it and the app's access
//! controls.
//!
//! Each app maps its own models into [`PickerData`] and hears what the
//! user picks through [`Pick`]; the picker knows no Task, Session or
//! settings file. Starring changes the picker's own copy at once; the app
//! keeps the star in its daemon's settings.
//!
//! The keyboard: typing searches every Harness; ↑↓ move in the column
//! that has the keyboard; → goes from the rail to the list and from the
//! list to the levels, ← back; ↵ picks; ⎋ closes a footer list, then
//! clears the search, then the picker.
//!
//! The pointer: a row highlights as the pointer moves over it, but one it
//! only crosses heading for the levels waits until it rests there
//! (`aim`), so the levels shown stay the model's it left.

mod aim;
mod data;
mod lift;
mod render;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use ensemblr_lang::Msg;

use crate::words::{msg, tr_with};

use crate::language::FollowsLanguage as _;
use gpui::{
    App, AppContext as _, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    Subscription, UniformListScrollHandle, Window, actions,
};
use gpui_component::input::{
    Enter, Escape, InputEvent, InputState, MoveDown, MoveLeft, MoveRight, MoveUp,
};

pub use data::{
    FooterMenu, FooterOption, PickerData, PickerHarness, PickerLevel, PickerModel, Tab,
};
pub use lift::Lift;

/// The picker's key context.
pub const CONTEXT: &str = "ModelPicker";

/// How many rows ⌘1…⌘9 reach.
pub const SHORTCUTS: usize = 9;

actions!(
    model_picker,
    [
        /// Picks the list's first row.
        PickRow1,
        /// Picks the second row.
        PickRow2,
        /// Picks the third row.
        PickRow3,
        /// Picks the fourth row.
        PickRow4,
        /// Picks the fifth row.
        PickRow5,
        /// Picks the sixth row.
        PickRow6,
        /// Picks the seventh row.
        PickRow7,
        /// Picks the eighth row.
        PickRow8,
        /// Picks the ninth row.
        PickRow9
    ]
);

/// Binds ⌘1…⌘9 (Ctrl on Linux) to the rows while the picker has the
/// keyboard. The binding sits in the picker's context, deeper than an app's
/// own ⌘1…⌘9 (Ensemblr's chat tabs), so it wins there; a key-down listener
/// doesn't, since the app's binding takes the key first. Each app calls it
/// once at start.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys(crate::keys::bindings(
        CONTEXT,
        [
            ("secondary-1", Box::new(PickRow1)),
            ("secondary-2", Box::new(PickRow2)),
            ("secondary-3", Box::new(PickRow3)),
            ("secondary-4", Box::new(PickRow4)),
            ("secondary-5", Box::new(PickRow5)),
            ("secondary-6", Box::new(PickRow6)),
            ("secondary-7", Box::new(PickRow7)),
            ("secondary-8", Box::new(PickRow8)),
            ("secondary-9", Box::new(PickRow9)),
        ],
        cx,
    ));
}

/// What the user picked, for the app to carry out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// A model, at a level by its place in the model's levels; `None`
    /// keeps the level the chat runs at, as near as the model offers.
    Model {
        /// The model, by its place in [`PickerData::models`].
        model: usize,
        /// The level, by its place in the model's levels.
        level: Option<usize>,
    },
    /// A star put on or taken off.
    Star {
        /// The model.
        model: usize,
        /// Whether it is starred now.
        starred: bool,
    },
    /// Fast turned on or off.
    Fast(bool),
    /// A footer control's choice.
    Footer {
        /// The control, by its place in [`PickerData::footer`].
        menu: usize,
        /// The choice, by its place in its options.
        option: usize,
    },
}

/// What the app does with a [`Pick`].
pub type OnPick = Rc<dyn Fn(Pick, &mut Window, &mut App)>;

/// Which column the arrows move in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// The rail of tabs.
    Rail,
    /// The list of models.
    List,
    /// The highlighted model's levels.
    Levels,
}

/// The picker. It emits [`DismissEvent`] once a model is picked or ⎋
/// closes it.
pub struct ModelPicker {
    data: PickerData,
    tab: Tab,
    /// The list's rows, as places in `data.models`.
    rows: Vec<usize>,
    /// The highlighted row, by its place in `rows`.
    row: Option<usize>,
    /// The highlighted level of the highlighted model.
    level: Option<usize>,
    column: Column,
    /// The footer control whose list is open.
    footer_open: Option<usize>,
    query: Entity<InputState>,
    scroll: UniformListScrollHandle,
    /// Where the pointer heads, so crossing rows on the way to the levels
    /// keeps the model highlighted.
    aim: aim::Aim,
    on_pick: OnPick,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for ModelPicker {}

impl std::fmt::Debug for ModelPicker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelPicker")
            .field("tab", &self.tab)
            .field("row", &self.row)
            .field("column", &self.column)
            .finish_non_exhaustive()
    }
}

impl Focusable for ModelPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl ModelPicker {
    /// A picker of `data` on its opening tab, the current model
    /// highlighted.
    pub fn new(
        data: PickerData,
        on_pick: OnPick,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder_following(window, cx, || SEARCH));
        let subscriptions =
            vec![
                cx.subscribe_in(&query, window, |this, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.refilter(cx);
                    }
                }),
            ];
        let tab = data.opening_tab();
        let mut this = Self {
            data,
            tab,
            rows: Vec::new(),
            row: None,
            level: None,
            column: Column::List,
            footer_open: None,
            query,
            scroll: UniformListScrollHandle::new(),
            aim: aim::Aim::default(),
            on_pick,
            _subscriptions: subscriptions,
        };
        this.show_tab(tab, cx);
        this
    }

    /// What it shows.
    #[must_use]
    pub const fn data(&self) -> &PickerData {
        &self.data
    }

    /// Shows `data` in place of what it showed, keeping the tab, the
    /// search and the highlighted model where they still exist.
    pub fn set_data(&mut self, data: PickerData, cx: &mut Context<'_, Self>) {
        let highlighted = self.highlighted_model().map(|model| model.key.clone());
        self.data = data;
        self.rows = self.data.rows(self.tab, &self.query_text(cx));
        self.row = highlighted
            .and_then(|key| {
                self.rows
                    .iter()
                    .position(|&model| self.data.models.get(model).is_some_and(|it| it.key == key))
            })
            .or_else(|| (!self.rows.is_empty()).then_some(0));
        self.level = self.level_of_row();
        cx.notify();
    }

    /// The tab shown.
    #[must_use]
    pub const fn tab(&self) -> Tab {
        self.tab
    }

    /// The column the arrows move in.
    #[must_use]
    pub const fn column(&self) -> Column {
        self.column
    }

    /// The rows listed, as places in [`PickerData::models`].
    #[must_use]
    pub fn rows(&self) -> &[usize] {
        &self.rows
    }

    /// The highlighted model, by its place in [`PickerData::models`].
    #[must_use]
    pub fn highlighted(&self) -> Option<usize> {
        self.rows.get(self.row?).copied()
    }

    /// The highlighted model itself.
    fn highlighted_model(&self) -> Option<&PickerModel> {
        self.highlighted()
            .and_then(|model| self.data.models.get(model))
    }

    /// The highlighted level of the highlighted model.
    #[must_use]
    pub const fn highlighted_level(&self) -> Option<usize> {
        self.level
    }

    /// The footer control whose list is open.
    #[must_use]
    pub const fn footer_open(&self) -> Option<usize> {
        self.footer_open
    }

    /// The search's text.
    fn query_text(&self, cx: &App) -> String {
        self.query.read(cx).value().to_string()
    }

    /// Shows `tab`, clearing the search: its current model highlighted,
    /// else its first.
    pub fn show_tab(&mut self, tab: Tab, cx: &mut Context<'_, Self>) {
        self.tab = tab;
        self.footer_open = None;
        self.rows = self.data.rows(tab, &self.query_text(cx));
        self.row = self
            .data
            .current
            .and_then(|current| self.rows.iter().position(|&model| model == current))
            .or_else(|| (!self.rows.is_empty()).then_some(0));
        self.level = self.level_of_row();
        self.reveal();
        cx.notify();
    }

    /// Shows `tab` from the rail, the search cleared.
    pub fn select_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.query
            .update(cx, |query, cx| query.set_value("", window, cx));
        self.show_tab(tab, cx);
    }

    /// Puts `text` in the search, as typing it would.
    pub fn search(&mut self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.query
            .update(cx, |query, cx| query.set_value(text.to_owned(), window, cx));
        self.refilter(cx);
    }

    /// The tabs in the rail's order.
    fn tabs(&self) -> Vec<Tab> {
        std::iter::once(Tab::Favorites)
            .chain((0..self.data.harnesses.len()).map(Tab::Harness))
            .collect()
    }

    /// After the search changed: the matches, the best highlighted.
    fn refilter(&mut self, cx: &mut Context<'_, Self>) {
        self.rows = self.data.rows(self.tab, &self.query_text(cx));
        self.row = (!self.rows.is_empty()).then_some(0);
        self.level = self.level_of_row();
        self.column = Column::List;
        self.reveal();
        cx.notify();
    }

    /// The level to highlight on the highlighted model: the one the chat
    /// runs at when it is the current model, else its default.
    fn level_of_row(&self) -> Option<usize> {
        let model = self.highlighted()?;
        let levels = &self.data.models.get(model)?.levels;
        if self.data.current == Some(model)
            && let Some(level) = self.data.current_level.filter(|&at| at < levels.len())
        {
            return Some(level);
        }
        levels
            .iter()
            .position(|level| level.default)
            .or_else(|| (!levels.is_empty()).then_some(0))
    }

    /// Highlights the row at `row`, by its place in the list.
    pub fn highlight(&mut self, row: usize, cx: &mut Context<'_, Self>) {
        if row >= self.rows.len() || self.row == Some(row) {
            return;
        }
        self.row = Some(row);
        self.level = self.level_of_row();
        cx.notify();
    }

    /// Keeps the highlighted row in view.
    fn reveal(&self) {
        if let Some(row) = self.row {
            self.scroll
                .scroll_to_item(row, gpui::ScrollStrategy::Nearest);
        }
    }

    /// Moves the highlight `delta` steps in the column with the keyboard,
    /// stopping at the ends.
    pub fn step(&mut self, delta: isize, window: &mut Window, cx: &mut Context<'_, Self>) {
        let moved =
            |at: usize, count: usize| at.saturating_add_signed(delta).min(count.saturating_sub(1));
        match self.column {
            Column::Rail => {
                let tabs = self.tabs();
                let at = tabs.iter().position(|tab| *tab == self.tab).unwrap_or(0);
                if let Some(&tab) = tabs.get(moved(at, tabs.len()))
                    && tab != self.tab
                {
                    self.select_tab(tab, window, cx);
                }
            }
            Column::List => {
                if self.rows.is_empty() {
                    return;
                }
                let row = self.row.map_or(0, |row| moved(row, self.rows.len()));
                self.row = Some(row);
                self.level = self.level_of_row();
                self.reveal();
            }
            Column::Levels => {
                let count = self
                    .highlighted_model()
                    .map_or(0, |model| model.levels.len());
                if count > 0 {
                    self.level = Some(self.level.map_or(0, |level| moved(level, count)));
                }
            }
        }
        cx.notify();
    }

    /// Moves the keyboard to the next column right (`true`) or left; the
    /// levels only for a model that has them. Whether it moved.
    pub fn cross(&mut self, right: bool, cx: &mut Context<'_, Self>) -> bool {
        let has_levels = self
            .highlighted_model()
            .is_some_and(|model| !model.levels.is_empty());
        let next = match (self.column, right) {
            (Column::Rail, true) | (Column::Levels, false) => Column::List,
            (Column::List, true) if has_levels => Column::Levels,
            (Column::List, false) => Column::Rail,
            _ => return false,
        };
        self.column = next;
        cx.notify();
        true
    }

    /// Picks the highlighted model, at the highlighted level from the
    /// levels column; from the rail, moves to the list.
    pub fn confirm(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        match self.column {
            Column::Rail => {
                self.column = Column::List;
                cx.notify();
            }
            Column::List => {
                if let Some(model) = self.highlighted() {
                    self.choose(model, None, window, cx);
                }
            }
            Column::Levels => {
                if let Some(model) = self.highlighted() {
                    self.choose(model, self.level, window, cx);
                }
            }
        }
    }

    /// Picks the `n`th row, from 1: ⌘`n`.
    pub fn shortcut(&mut self, n: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(&model) = n.checked_sub(1).and_then(|at| self.rows.get(at)) {
            self.choose(model, None, window, cx);
        }
    }

    /// Picks `model` at `level` and closes, unless its Harness is held.
    pub fn choose(
        &mut self,
        model: usize,
        level: Option<usize>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.data.held(model).is_some() {
            return;
        }
        (self.on_pick)(Pick::Model { model, level }, window, cx);
        cx.emit(DismissEvent);
    }

    /// Gives the keyboard back to the search, after a click on a star, a
    /// segment or a footer control took it.
    pub fn keep_keys(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.query.focus_handle(cx).focus(window, cx);
    }

    /// Stars `model`, or takes its star off.
    pub fn toggle_star(&mut self, model: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.keep_keys(window, cx);
        let Some(key) = self.data.models.get(model).map(|model| model.key.clone()) else {
            return;
        };
        let starred = !self.data.is_starred(model);
        if starred {
            self.data.starred.push(key);
        } else {
            self.data.starred.retain(|kept| *kept != key);
        }
        // Favorites keeps an unstarred row until the tab is shown again,
        // so the row under the pointer doesn't vanish under it.
        (self.on_pick)(Pick::Star { model, starred }, window, cx);
        cx.notify();
    }

    /// Turns Fast on or off.
    pub fn set_fast(&mut self, fast: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.keep_keys(window, cx);
        if self.data.fast.is_none() || self.data.fast == Some(fast) {
            return;
        }
        self.data.fast = Some(fast);
        (self.on_pick)(Pick::Fast(fast), window, cx);
        cx.notify();
    }

    /// Opens footer control `menu`'s list, or closes it.
    pub fn toggle_footer(&mut self, menu: usize, cx: &mut Context<'_, Self>) {
        self.footer_open = (self.footer_open != Some(menu)).then_some(menu);
        cx.notify();
    }

    /// Picks `option` of footer control `menu`.
    pub fn choose_footer(
        &mut self,
        menu: usize,
        option: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.keep_keys(window, cx);
        let Some(control) = self.data.footer.get_mut(menu) else {
            return;
        };
        let Some(picked) = control.options.get(option) else {
            return;
        };
        if picked.disabled.is_some() {
            return;
        }
        control.label = picked.label.clone();
        for (at, choice) in control.options.iter_mut().enumerate() {
            choice.checked = at == option;
        }
        self.footer_open = None;
        (self.on_pick)(Pick::Footer { menu, option }, window, cx);
        cx.notify();
    }

    /// ⎋: closes the open footer list, else clears the search, else the
    /// picker.
    pub fn back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.footer_open.take().is_some() {
            cx.notify();
        } else if !self.query_text(cx).is_empty() {
            // Back to the tab as it opened, its current model highlighted.
            self.select_tab(self.tab, window, cx);
        } else {
            cx.emit(DismissEvent);
        }
    }

    fn on_up(&mut self, _: &MoveUp, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, window, cx);
    }

    fn on_down(&mut self, _: &MoveDown, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, window, cx);
    }

    /// → leaves the search only from its end, so the caret still moves.
    fn on_right(&mut self, _: &MoveRight, _: &mut Window, cx: &mut Context<'_, Self>) {
        let at_end = {
            let query = self.query.read(cx);
            query.cursor() >= query.value().len()
        };
        if (at_end || self.column != Column::List) && self.cross(true, cx) {
            cx.stop_propagation();
        }
    }

    /// ← leaves the search only from its start.
    fn on_left(&mut self, _: &MoveLeft, _: &mut Window, cx: &mut Context<'_, Self>) {
        let at_start = self.query.read(cx).cursor() == 0;
        if (at_start || self.column != Column::List) && self.cross(false, cx) {
            cx.stop_propagation();
        }
    }

    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.confirm(window, cx);
    }

    fn on_escape(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.back(window, cx);
    }
}

/// What ⌘`n` reads as in `cx`'s [`crate::keys::KeyStyle`]: "⌘1", "Ctrl+1".
#[must_use]
pub fn shortcut_label(n: usize, cx: &App) -> String {
    crate::keys::secondary(&n.to_string(), crate::keys::mac(cx))
}

/// The search's placeholder.
pub const SEARCH: Msg = msg("ui-model-picker-search");
/// The Favorites tab.
pub const FAVORITES: Msg = msg("ui-model-picker-favorites");
/// The levels column's heading.
pub const THINKING: Msg = msg("ui-model-picker-thinking");
/// The default level's tag.
pub const DEFAULT: Msg = msg("ui-model-picker-default");
/// Favorites, empty.
pub const NO_FAVORITES: Msg = msg("ui-model-picker-no-favorites");
/// The line under it.
pub const NO_FAVORITES_LINE: Msg = msg("ui-model-picker-no-favorites-line");
/// A model without levels.
pub const NO_LEVELS: Msg = msg("ui-model-picker-no-levels");
/// Fast, off.
pub const STANDARD: Msg = msg("ui-model-picker-standard");
/// Fast, on.
pub const FAST: Msg = msg("ui-model-picker-fast");
/// The star's tooltip.
pub const STAR: Msg = msg("ui-model-picker-star");
/// The lit star's tooltip.
pub const UNSTAR: Msg = msg("ui-model-picker-unstar");

/// What a Harness's tab says while it has offered no models here.
#[must_use]
pub fn no_models(harness: &str) -> String {
    tr_with("ui-model-picker-no-models", &[("harness", harness.into())])
}

/// What the list says when the search matches nothing.
#[must_use]
pub fn no_match(query: &str) -> String {
    tr_with(
        "ui-model-picker-no-match",
        &[("query", query.trim().into())],
    )
}
