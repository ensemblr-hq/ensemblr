//! Every popup, context and dropdown menu in both apps, built one way.
//!
//! A [`Row`] is one item: its label in Title Case, an icon in the leading
//! slot (blank when it has none, the same width in every menu), a short
//! code's mono badge before the label when it has one, the
//! command's shortcut on the right, and one of a few looks: destructive in
//! the danger ink, unavailable in the muted ink with its reason beside it,
//! checked with a check in the icon slot, running with a dot on the right.
//!
//! A [`Menu`] lays rows out on a gpui-component `PopupMenu`: a separator
//! above every destructive row, none first, last or doubled, group
//! [`Menu::heading`]s in one caption style, and scrolling only when the
//! rows outgrow the window ([`crate::menu_fit`]). Rows are gpui-component's
//! own, so every menu has one row height, one padding and one highlight:
//! the theme's `accent.background`, which `theme::states` sets from the
//! selected-row fill. The inks a row reads are named once, in [`Ink`].
//!
//! Menus the app anchors itself keep [`EDGE`] from the window's edges.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    Action, App, ClickEvent, FontWeight, IntoElement as _, ParentElement as _, Rems, SharedString,
    Styled as _, Transformation, Window, div, px, rems, size,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex};

use crate::menu_fit::{self, Rows};
use crate::type_ramp::TypeRamp as _;
use crate::{icon_size, space};

/// Between a menu the app anchors itself and the window's edges.
pub const EDGE: f32 = 12.;

/// The running dot's size.
const DOT: f32 = 6.;

/// A badge's height, well inside a row's so it reads as a tag on the line.
const BADGE_HEIGHT: f32 = 16.;

/// A badge's padding on either side of its code.
const BADGE_PAD: f32 = 4.;

/// A badge's corner radius.
const BADGE_RADIUS: f32 = 3.;

/// The inks a row's looks read, named once so they follow the theme's
/// state tokens. The highlight and the disabled label are gpui-component's
/// own, from the theme (`accent.background`, `muted.foreground`).
struct Ink;

impl Ink {
    /// A destructive row's label and icon.
    fn danger(cx: &App) -> gpui::Hsla {
        cx.theme().danger
    }

    /// An unavailable row's reason, and a group's heading.
    fn secondary(cx: &App) -> gpui::Hsla {
        cx.theme().muted_foreground
    }

    /// A row's icon: muted beside its label, as the sidebar's are.
    fn icon(cx: &App) -> gpui::Hsla {
        cx.theme().muted_foreground
    }

    /// A running row's dot.
    fn running(cx: &App) -> gpui::Hsla {
        crate::theme::accent_mark(cx)
    }
}

/// The size a row's icon is drawn at, the sidebar's ([`icon_size::INLINE`]).
const ICON: f32 = icon_size::INLINE;

/// The slot gpui-component gives a menu icon, which it sizes itself.
const SLOT: f32 = 12.;

/// The margin above and below a slot, so that it and the margin fill a
/// row: gpui-component's row height is 1.625 rem and forces its icon to
/// `size_3`, 0.75 rem. That is the height of gpui-component's default menu
/// size; a small menu's rows are shorter, and this margin would hold them
/// open past their height.
const SLOT_MARGIN: Rems = rems((1.625 - 0.75) / 2.);

/// How far a slot's glyph is shifted toward the menu's edge, so the label
/// keeps clear room beside the larger glyph.
const SHIFT: f32 = 2.;

/// `icon` for a menu's leading slot, drawn at [`ICON`], the sidebar's size.
/// gpui-component forces the slot to [`SLOT`] after any size set here, so
/// the glyph is scaled from the slot's centre (its stroke with it, as a
/// 14 px Lucide icon's is) and shifted [`SHIFT`] toward the edge. Nothing
/// moves sideways: a row whose icon skips this lines up the same.
///
/// The slot also holds a row open at gpui-component's 1.625 rem. A menu that
/// scrolls lets its items shrink, and gpui-component sets a plain row's
/// height as an ordinary flex item's, so the row shrinks to its content,
/// a line of text, while a submenu, a heading or any other element item
/// keeps the minimum it sets for itself. [`Row`], [`Menu::submenu`], a
/// [`Menu::heading`] and [`Menu::item`] all add this slot, so its vertical
/// margin ([`SLOT_MARGIN`]) makes their content as tall as a row and nothing
/// shrinks them. [`Menu::item_with_icon`] and [`Menu::tall_item`] forward the
/// caller's item as supplied, its icon included, and an element item holds
/// through its own minimum.
#[must_use]
pub fn slot(icon: Icon) -> Icon {
    let scale = ICON / SLOT;
    icon.transform(
        Transformation::scale(size(scale, scale)).with_translation(gpui::point(px(-SHIFT), px(0.))),
    )
    .my(SLOT_MARGIN)
}

/// What a row shows on its right besides its shortcut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mark {
    /// Nothing.
    #[default]
    None,
    /// The choice in use: a check, in the icon slot.
    Checked,
    /// Something that runs now, a script say: a dot in the accent.
    Running,
}

/// What a row does when picked.
type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One menu item.
#[expect(
    missing_debug_implementations,
    reason = "its action and click are closures"
)]
pub struct Row {
    label: SharedString,
    badge: Option<SharedString>,
    icon: Option<Icon>,
    shortcut: Option<Box<dyn Action>>,
    danger: bool,
    reason: Option<SharedString>,
    disabled: bool,
    mark: Mark,
    on_click: Option<Click>,
}

impl Row {
    /// A row labelled `label`, in Title Case for a command; a name the
    /// user gave (a Project, a script, a branch) keeps its own case.
    #[must_use]
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            badge: None,
            icon: None,
            shortcut: None,
            danger: false,
            reason: None,
            disabled: false,
            mark: Mark::None,
            on_click: None,
        }
    }

    /// A short code before its label, a commit's id say: mono, on the
    /// neutral pill's fill. Codes of one length line their labels up.
    #[must_use]
    pub fn badge(mut self, code: impl Into<SharedString>) -> Self {
        self.badge = Some(code.into());
        self
    }

    /// Its icon, in the leading slot.
    #[must_use]
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Its icon, when it has one.
    #[must_use]
    pub fn icon_opt(mut self, icon: Option<Icon>) -> Self {
        self.icon = icon;
        self
    }

    /// The action whose key binding the row shows on its right. With no
    /// [`Self::on_click`], picking the row dispatches it.
    #[must_use]
    pub fn shortcut(mut self, action: Box<dyn Action>) -> Self {
        self.shortcut = Some(action);
        self
    }

    /// Destroys something: the danger ink, and a separator above it.
    #[must_use]
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Can't be picked now, for `reason`, which the row says beside its
    /// label in the muted ink.
    #[must_use]
    pub fn unavailable(mut self, reason: impl Into<SharedString>) -> Self {
        self.disabled = true;
        self.reason = Some(reason.into());
        self
    }

    /// Can't be picked when `disabled`; its reason is plain from the menu.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Checked when `checked`.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        if checked {
            self.mark = Mark::Checked;
        }
        self
    }

    /// Its mark on the right.
    #[must_use]
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    /// What picking it does.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Its label.
    #[must_use]
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// The gpui-component item that draws it.
    #[must_use]
    pub fn into_item(self, cx: &App) -> PopupMenuItem {
        let plain = !self.danger
            && self.reason.is_none()
            && self.badge.is_none()
            && self.mark != Mark::Running;
        let item = if plain {
            PopupMenuItem::new(self.label.clone())
        } else {
            self.drawn()
        };
        let checked = self.mark == Mark::Checked;
        // A checked row's check takes the slot its icon would.
        let icon = match self.icon {
            _ if checked => slot(Icon::new(IconName::Check)).text_color(cx.theme().foreground),
            Some(icon) if self.danger => slot(icon).text_color(Ink::danger(cx)),
            Some(icon) => slot(icon).text_color(Ink::icon(cx)),
            None => slot(Icon::empty()),
        };
        item.icon(icon)
            .checked(checked)
            .disabled(self.disabled)
            .when_some(self.shortcut, PopupMenuItem::action)
            .when_some(self.on_click, |item, click| {
                item.on_click(move |event, window, cx| click(event, window, cx))
            })
    }

    /// The item for a row gpui-component's plain label can't draw: its
    /// badge, its label in the danger ink, its reason, its running dot.
    fn drawn(&self) -> PopupMenuItem {
        let (label, badge, reason, danger, mark) = (
            self.label.clone(),
            self.badge.clone(),
            self.reason.clone(),
            self.danger,
            self.mark,
        );
        PopupMenuItem::element(move |_, cx| {
            h_flex()
                .w_full()
                .min_w_0()
                .gap(px(space::STACK))
                .justify_between()
                .child(
                    h_flex()
                        .min_w_0()
                        .gap(px(space::INLINE))
                        .when_some(badge.clone(), |this, code| this.child(code_badge(code, cx)))
                        .child(
                            div()
                                .flex_none()
                                .when(danger, |this| this.text_color(Ink::danger(cx)))
                                .child(label.clone()),
                        )
                        .when_some(reason.clone(), |this, reason| {
                            this.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_small()
                                    .text_color(Ink::secondary(cx))
                                    .child(reason),
                            )
                        }),
                )
                .when(mark == Mark::Running, |this| {
                    this.child(
                        div()
                            .flex_none()
                            .size(px(DOT))
                            .rounded_full()
                            .bg(Ink::running(cx)),
                    )
                })
        })
    }
}

/// A row's badge: `code` in the mono face at the small step, in the
/// neutral pill's ink on its fill.
fn code_badge(code: SharedString, cx: &App) -> gpui::Div {
    let (fill, ink) = crate::pill::colors(crate::pill::Tone::Neutral, cx);
    div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(BADGE_HEIGHT))
        .px(px(BADGE_PAD))
        .rounded(px(BADGE_RADIUS))
        .bg(fill)
        .text_color(ink)
        .text_small()
        .font_family(cx.theme().mono_font_family.clone())
        .child(code)
}

/// One line of a [`Menu`].
enum Line {
    Row(Row),
    Heading(SharedString),
    Separator,
    /// An item drawn its own way, and the pixels it takes past a row.
    Item(PopupMenuItem, u32),
}

/// A menu's lines, laid out by [`Menu::build`].
#[derive(Default)]
#[expect(missing_debug_implementations, reason = "its rows hold closures")]
pub struct Menu {
    lines: Vec<Line>,
}

impl Menu {
    /// A menu with nothing in it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `row`, after the lines so far.
    #[must_use]
    pub fn row(mut self, row: Row) -> Self {
        self.lines.push(Line::Row(row));
        self
    }

    /// `rows`, in order.
    #[must_use]
    pub fn rows(mut self, rows: impl IntoIterator<Item = Row>) -> Self {
        self.lines.extend(rows.into_iter().map(Line::Row));
        self
    }

    /// A group's heading, in the caption style; a separator goes above it
    /// unless it opens the menu.
    #[must_use]
    pub fn heading(mut self, text: impl Into<SharedString>) -> Self {
        self.lines.push(Line::Heading(text.into()));
        self
    }

    /// A line between two groups.
    #[must_use]
    pub fn separator(mut self) -> Self {
        self.lines.push(Line::Separator);
        self
    }

    /// A submenu labelled `label`, its rows from `build`.
    #[must_use]
    pub fn submenu(
        mut self,
        label: impl Into<SharedString>,
        icon: Option<Icon>,
        window: &mut Window,
        cx: &mut App,
        build: impl FnOnce(Self) -> Self,
    ) -> Self {
        let rows = build(Self::new());
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            rows.build(menu, window, cx)
        });
        self.lines.push(Line::Item(
            PopupMenuItem::submenu(label, menu).icon(slot(icon.map_or_else(Icon::empty, |icon| {
                icon.text_color(cx.theme().muted_foreground)
            }))),
            0,
        ));
        self
    }

    /// An item drawn its own way, an avatar or a two-line choice say. It
    /// keeps the icon slot and the row height of the others.
    #[must_use]
    pub fn item(mut self, item: PopupMenuItem) -> Self {
        self.lines
            .push(Line::Item(item.icon(slot(Icon::empty())), 0));
        self
    }

    /// An item drawn its own way, with its own icon or none.
    #[must_use]
    pub fn item_with_icon(mut self, item: PopupMenuItem) -> Self {
        self.lines.push(Line::Item(item, 0));
        self
    }

    /// An item drawn its own way that is `extra` pixels taller than a row,
    /// a two-line choice say, so the menu scrolls only when it must. An
    /// overestimate errs toward scrolling, never off the window.
    #[must_use]
    pub fn tall_item(mut self, item: PopupMenuItem, extra: u32) -> Self {
        self.lines.push(Line::Item(item, extra));
        self
    }

    /// Whether it has no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self
            .lines
            .iter()
            .any(|line| matches!(line, Line::Row(_) | Line::Item(..)))
    }

    /// The lines as they are drawn: a separator above a destructive row and
    /// above a heading, none first, last or twice in a row.
    fn laid_out(self) -> Vec<Line> {
        let mut out: Vec<Line> = Vec::with_capacity(self.lines.len() + 2);
        for line in self.lines {
            let wants_separator = match &line {
                Line::Row(row) => {
                    row.danger
                        && !matches!(out.last(), Some(Line::Row(previous)) if previous.danger)
                }
                Line::Heading(_) => true,
                Line::Separator | Line::Item(..) => false,
            };
            let after_separator = matches!(out.last(), None | Some(Line::Separator));
            match line {
                Line::Separator if after_separator => {}
                line => {
                    if wants_separator && !after_separator {
                        out.push(Line::Separator);
                    }
                    out.push(line);
                }
            }
        }
        while matches!(out.last(), Some(Line::Separator)) {
            out.pop();
        }
        out
    }

    /// `menu` with these lines, scrolling only when they outgrow the
    /// window.
    #[must_use]
    pub fn build(self, menu: PopupMenu, window: &Window, cx: &App) -> PopupMenu {
        let lines = self.laid_out();
        let rows = Rows {
            items: lines
                .iter()
                .filter(|line| !matches!(line, Line::Separator))
                .count(),
            separators: lines
                .iter()
                .filter(|line| matches!(line, Line::Separator))
                .count(),
            extra: lines
                .iter()
                .map(|line| match line {
                    Line::Item(_, extra) => *extra,
                    _ => 0,
                })
                .sum(),
        };
        let menu = lines.into_iter().fold(menu, |menu, line| match line {
            Line::Row(row) => menu.item(row.into_item(cx)),
            Line::Heading(text) => menu.item(heading(text).icon(slot(Icon::empty()))),
            Line::Separator => menu.separator(),
            Line::Item(item, _) => menu.item(item),
        });
        menu_fit::fit(menu, rows, window)
    }
}

/// A group's heading: the caption style, never picked.
fn heading(text: SharedString) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        div()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(Ink::secondary(cx))
            .child(text.clone())
            .into_any_element()
    })
    .disabled(true)
}

/// Words a Title Case label leaves in lower case unless they open it.
const SMALL_WORDS: [&str; 17] = [
    "a", "an", "and", "as", "at", "but", "by", "for", "from", "in", "into", "of", "on", "or",
    "the", "to", "with",
];

/// Whether `label` is in Title Case: every word capitalised but the small
/// ones inside it. A word that doesn't open with a letter (`~/Work`,
/// `…`, a number) passes.
#[must_use]
pub fn is_title_case(label: &str) -> bool {
    label.split_whitespace().enumerate().all(|(at, word)| {
        let word = word.trim_start_matches(['(', '"', '“', '‘', '\'']);
        let Some(first) = word.chars().next() else {
            return true;
        };
        if !first.is_alphabetic() {
            return true;
        }
        let bare = word.trim_end_matches(|c: char| !c.is_alphanumeric());
        first.is_uppercase() || (at > 0 && SMALL_WORDS.contains(&bare))
    })
}

/// Whether `label` is in sentence case: only its first word capitalised,
/// with `proper` words (product and glossary terms, acronyms) kept as
/// they are spelled.
#[must_use]
pub fn is_sentence_case(label: &str, proper: &[&str]) -> bool {
    label
        .split_whitespace()
        .skip(1)
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
        .all(|word| {
            let mut chars = word.chars();
            let first = chars.next().unwrap_or_default();
            !first.is_uppercase()
                || proper.contains(&word)
                // An acronym or a name with inner capitals: GitHub, URL.
                || chars.any(char::is_uppercase)
        })
}

#[cfg(test)]
mod tests {
    use gpui::AppContext as _;

    use super::*;
    use crate::settings_parts::choices::{MENU_WIDTH, brief_choice, choice};

    fn kinds(menu: Menu) -> Vec<&'static str> {
        menu.laid_out()
            .iter()
            .map(|line| match line {
                Line::Row(row) if row.danger => "danger",
                Line::Row(_) => "row",
                Line::Heading(_) => "heading",
                Line::Separator => "separator",
                Line::Item(..) => "item",
            })
            .collect()
    }

    gpui::actions!(menu_height_test, [Noop]);

    /// The key the filler rows' action is bound to, so the menu draws a
    /// shortcut beside each.
    const NOOP_KEY: &str = "ctrl-shift-x";

    /// What a case adds to its menu before the filler rows.
    type Lines = Box<dyn FnOnce(Menu, &mut Window, &mut App) -> Menu>;

    /// What both looks set rem to, in px ([`crate::type_ramp`]).
    const REM: f32 = 15.;

    /// A row's height in rem, gpui-component's `PopupMenu::render_item`.
    const ROW_REMS: f32 = 1.625;

    /// How many plain rows follow a case's own lines, enough that the
    /// menu outgrows its cap and scrolls, which is when rows shrink.
    const FILLER: usize = 30;

    /// A custom element item of one line, as callers pass to
    /// [`Menu::item`] and [`Menu::item_with_icon`]. `text` is the one line
    /// it shows. Returns the item.
    fn custom_item(text: &'static str) -> PopupMenuItem {
        PopupMenuItem::element(move |_, _| div().child(text))
    }

    /// Lays out one scrolling menu in a test window and measures it.
    ///
    /// `lines` adds a case's own lines to a fresh [`Menu`]; [`FILLER`] plain
    /// rows that show a shortcut ([`NOOP_KEY`]) follow them, so the menu
    /// scrolls. `cx` is the test app the window opens in, with the
    /// Ensemblr theme and the key bound.
    ///
    /// Returns the height in px of every menu item the window drew,
    /// separators included, in no promised order.
    fn scrolling_item_heights(
        lines: impl FnOnce(Menu, &mut Window, &mut App) -> Menu + 'static,
        cx: &mut gpui::TestAppContext,
    ) -> Vec<f32> {
        cx.update(|cx| {
            crate::theme::init_with(crate::theme::Look::Ensemblr, cx);
            cx.bind_keys([gpui::KeyBinding::new(NOOP_KEY, Noop, None)]);
        });
        let (_, cx) = cx.add_window_view(|window, cx| {
            let menu = PopupMenu::build(window, cx, move |popup, window, cx| {
                let lines = lines(Menu::new(), window, cx);
                (0..FILLER)
                    .fold(lines, |lines, at| {
                        lines.row(Row::new(format!("Row {at}")).shortcut(Noop.boxed_clone()))
                    })
                    .build(popup, window, cx)
            });
            gpui_component::Root::new(cx.new(|_| Shown(menu)), window, cx)
        });
        cx.run_until_parked();
        cx.update(|window, _| {
            gpui::base::test_support::snapshots(window)
                .iter()
                .filter(|item| item.role() == Some(gpui::Role::MenuItem))
                .map(|item| f32::from(item.bounds().size.height))
                .collect()
        })
    }

    /// A view that is just `menu`.
    struct Shown(gpui::Entity<PopupMenu>);

    impl gpui::Render for Shown {
        /// Draws the menu alone.
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui::Context<'_, Self>,
        ) -> impl gpui::IntoElement {
            self.0.clone()
        }
    }

    #[gpui::test]
    fn every_row_kind_keeps_a_rows_height_in_a_menu_that_scrolls(cx: &mut gpui::TestAppContext) {
        let row = ROW_REMS * REM;
        let most = menu_fit::cap_for(f32::MAX);
        let cases: [(&str, usize, Lines); 6] = [
            (
                "submenus",
                2,
                Box::new(|menu, window, cx| {
                    menu.submenu("Pull Request", None, window, cx, |menu| {
                        menu.row(Row::new("Open"))
                    })
                    .submenu(
                        "Move To",
                        Some(Icon::new(IconName::Folder)),
                        window,
                        cx,
                        |menu| menu.row(Row::new("Open")),
                    )
                }),
            ),
            (
                "checked, unavailable and running",
                3,
                Box::new(|menu, _, _| {
                    menu.row(Row::new("Dark").checked(true))
                        .row(Row::new("Merge").unavailable("Checks are running"))
                        .row(Row::new("Run Script").mark(Mark::Running))
                }),
            ),
            (
                "a heading",
                1,
                Box::new(|menu, _, _| menu.heading("Sort By")),
            ),
            (
                "a danger row",
                1,
                Box::new(|menu, _, _| menu.row(Row::new("Delete").icon(IconName::Delete).danger())),
            ),
            (
                "an icon row",
                1,
                Box::new(|menu, _, _| menu.row(Row::new("Open").icon(IconName::Folder))),
            ),
            (
                "custom and one-line choice items",
                4,
                Box::new(|menu, _, _| {
                    menu.item(custom_item("Custom"))
                        .item_with_icon(custom_item("Custom with its own icon"))
                        .item_with_icon(brief_choice(MENU_WIDTH, "Medium", "default", true, false))
                        .item_with_icon(choice(MENU_WIDTH, "One Line", "", false, false))
                }),
            ),
        ];
        let mut failures = Vec::new();
        for (name, count, lines) in cases {
            let heights = scrolling_item_heights(lines, cx);
            let off: Vec<f32> = heights
                .iter()
                .copied()
                .filter(|height| (height - row).abs() > 0.6)
                .collect();
            let drawn = heights.len() == count + FILLER;
            let scrolls = heights.iter().sum::<f32>() > most;
            if !drawn || !scrolls || !off.is_empty() {
                failures.push(format!(
                    "{name}: {} items for {} lines, scrolls {scrolls}, off a row: {off:?}",
                    heights.len(),
                    count + FILLER
                ));
            }
        }
        assert!(failures.is_empty(), "rows are not {row} px: {failures:#?}");
    }

    #[test]
    fn a_destructive_row_gets_a_separator_above_it_once() {
        let menu = Menu::new()
            .row(Row::new("Open"))
            .row(Row::new("Delete").danger())
            .row(Row::new("Delete All").danger());
        assert_eq!(kinds(menu), ["row", "separator", "danger", "danger"]);
        let menu = Menu::new()
            .row(Row::new("Open"))
            .separator()
            .row(Row::new("Delete").danger());
        assert_eq!(kinds(menu), ["row", "separator", "danger"]);
    }

    #[test]
    fn no_separator_opens_closes_or_doubles() {
        let menu = Menu::new()
            .separator()
            .row(Row::new("Open"))
            .separator()
            .separator()
            .row(Row::new("Copy"))
            .separator();
        assert_eq!(kinds(menu), ["row", "separator", "row"]);
    }

    #[test]
    fn a_heading_starts_its_own_group() {
        let menu = Menu::new()
            .heading("Source")
            .row(Row::new("All Issues"))
            .heading("Sort By")
            .row(Row::new("Priority"));
        assert_eq!(
            kinds(menu),
            ["heading", "row", "separator", "heading", "row"]
        );
    }

    #[test]
    fn title_case_capitalises_every_word_but_the_small_ones_inside() {
        assert!(is_title_case("Open in Editor"));
        assert!(is_title_case("Discard All Uncommitted Changes…"));
        assert!(is_title_case("Copy Path"));
        assert!(is_title_case("Use ~/Work as Root"));
        assert!(!is_title_case("Copy path"));
        assert!(!is_title_case("in Editor"));
    }

    #[test]
    fn sentence_case_keeps_proper_words_and_acronyms() {
        let proper = ["Workspace", "Linear"];
        assert!(is_sentence_case("Add machine identity", &proper));
        assert!(is_sentence_case("Open in GitHub", &proper));
        assert!(is_sentence_case("Archive Workspace", &proper));
        assert!(is_sentence_case("Copy URL", &proper));
        assert!(!is_sentence_case("Add Machine Identity", &proper));
    }
}
