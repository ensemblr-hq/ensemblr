//! How the picker draws: the rail, the search over the list, the levels
//! column (a strip under the list where the picker is narrow), the
//! footer, and a footer control's list over the picker.

use std::ops::Range;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, px, uniform_list,
};
use gpui_component::input::Input;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{
    Column, DEFAULT, FAST, FAVORITES, ModelPicker, NO_FAVORITES, NO_FAVORITES_LINE, NO_LEVELS,
    PickRow1, PickRow2, PickRow3, PickRow4, PickRow5, PickRow6, PickRow7, PickRow8, PickRow9,
    SHORTCUTS, STANDARD, STAR, THINKING, Tab, UNSTAR, no_match, no_models, shortcut_label,
};
use crate::parts::{keycap, picked_segment};
use crate::row_fill::RowFill;
use crate::space::{self, rows};
use crate::state::Fill;
use crate::tooltip::Tipped;
use crate::type_ramp::TypeRamp as _;

/// The picker's width where the window has the room.
const WIDTH: f32 = 600.;
/// The narrowest it gets, inside a small window.
const MIN_WIDTH: f32 = 320.;
/// Below this the levels move under the list.
const COMPACT_BELOW: f32 = 520.;
/// The rail's width: a 32 px tab and its edges.
const RAIL: f32 = 48.;
/// A rail tab.
const TAB: f32 = 32.;
/// The levels column's width.
const LEVELS: f32 = 200.;
/// The search's band, and the levels column's heading beside it.
const HEADER: f32 = rows::TWO_LINE;
/// The footer's band.
const FOOTER: f32 = rows::TWO_LINE;
/// The most rows the list shows before it scrolls, and the fewest.
const MOST_ROWS: usize = 9;
const FEWEST_ROWS: usize = 4;
/// A footer control's list.
const FOOTER_LIST: f32 = 280.;
/// A rail tab's accent edge.
const EDGE: f32 = 2.;
const EDGE_HEIGHT: f32 = 16.;
/// How much of the window's height the list may take.
const LIST_SHARE: f32 = 0.4;

impl Render for ModelPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) - 2. * space::CARD).clamp(MIN_WIDTH, WIDTH);
        let compact = width < COMPACT_BELOW;
        let room = f32::from(viewport.height) * LIST_SHARE / rows::ROW;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a small, positive count of rows"
        )]
        let most = (room.floor() as usize).clamp(FEWEST_ROWS, MOST_ROWS);
        let visible = fitted_rows(self.data.longest_list(), most);
        let list = rows_height(visible);
        let body = HEADER + 1. + list;
        let border = cx.theme().border;
        let has_footer = self.data.fast.is_some() || !self.data.footer.is_empty();
        v_flex()
            .id("model-picker")
            .key_context(super::CONTEXT)
            .relative()
            .w(px(width))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_left))
            .capture_action(cx.listener(Self::on_right))
            .capture_action(cx.listener(Self::on_enter))
            .capture_action(cx.listener(Self::on_escape))
            .on_action(cx.listener(|this, _: &PickRow1, window, cx| this.shortcut(1, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow2, window, cx| this.shortcut(2, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow3, window, cx| this.shortcut(3, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow4, window, cx| this.shortcut(4, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow5, window, cx| this.shortcut(5, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow6, window, cx| this.shortcut(6, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow7, window, cx| this.shortcut(7, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow8, window, cx| this.shortcut(8, window, cx)))
            .on_action(cx.listener(|this, _: &PickRow9, window, cx| this.shortcut(9, window, cx)))
            .child(
                h_flex()
                    .items_start()
                    .h(px(body))
                    .child(self.rail(body, cx))
                    .child(div().w(px(1.)).h_full().bg(border))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(self.search_field(cx))
                            .child(div().h(px(1.)).w_full().bg(border))
                            .child(self.list(list, cx)),
                    )
                    .when(!compact, |body| {
                        body.child(div().w(px(1.)).h_full().bg(border))
                            .child(self.levels(cx))
                    }),
            )
            .when(compact, |picker| {
                picker
                    .child(div().h(px(1.)).w_full().bg(border))
                    .child(self.level_strip(cx))
            })
            .when(has_footer, |picker| {
                picker
                    .child(div().h(px(1.)).w_full().bg(border))
                    .child(self.footer(cx))
            })
            .children(self.footer_list(cx))
    }
}

/// How many rows the list stands: the longest list, never fewer than the
/// empty states need, never more than the window's `most`; past it the
/// list scrolls.
pub(super) fn fitted_rows(longest: usize, most: usize) -> usize {
    longest.max(FEWEST_ROWS).min(most)
}

/// How tall `count` rows and the list's edges are.
#[expect(clippy::cast_precision_loss, reason = "a handful of rows")]
fn rows_height(count: usize) -> f32 {
    count as f32 * rows::ROW + 2. * space::TIGHT
}

impl ModelPicker {
    /// Favorites, a rule, then a tab per Harness.
    fn rail(&self, height: f32, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut rail = v_flex()
            .flex_none()
            .w(px(RAIL))
            .h(px(height))
            .py_2()
            .gap_1()
            .items_center()
            .child(self.rail_tab(
                Tab::Favorites,
                Icon::default().path(if self.data.starred.is_empty() {
                    "icons/star.svg"
                } else {
                    "icons/star-fill.svg"
                }),
                FAVORITES.into(),
                false,
                cx,
            ))
            .child(
                div()
                    .my_1()
                    .h(px(1.))
                    .w(px(space::PAGE))
                    .bg(cx.theme().border),
            );
        for (at, harness) in self.data.harnesses.iter().enumerate() {
            let tip: SharedString = harness.held.as_ref().map_or_else(
                || harness.name.clone(),
                |held| format!("{} · {held}", harness.name).into(),
            );
            rail = rail.child(self.rail_tab(
                Tab::Harness(at),
                harness.mark.icon(),
                tip,
                harness.held.is_some(),
                cx,
            ));
        }
        rail
    }

    /// One rail tab: its icon on a fill when shown, with the accent edge;
    /// a held Harness's icon faded.
    fn rail_tab(
        &self,
        tab: Tab,
        icon: Icon,
        tip: SharedString,
        held: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let shown = self.tab == tab && self.query.read(cx).value().trim().is_empty();
        let keyboard = shown && self.column == Column::Rail;
        let id = match tab {
            Tab::Favorites => SharedString::from("model-picker-favorites"),
            Tab::Harness(at) => format!("model-picker-harness-{at}").into(),
        };
        let accent = crate::theme::accent(cx);
        div()
            .id(id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(TAB))
            .rounded(cx.theme().radius)
            .when(shown, |tab| tab.bg(RowFill::Selected.color(cx)))
            .when(!shown, |tab| {
                tab.hover(|style| style.bg(RowFill::Hover.color(cx)))
            })
            .when(keyboard, |tab| tab.border_1().border_color(accent))
            .child(
                icon.size(px(crate::icon_size::ROW))
                    .when(held, |icon| icon.opacity(HELD))
                    .when(!held && tab == Tab::Favorites, |icon| {
                        icon.text_color(cx.theme().foreground)
                    }),
            )
            .when(shown, |tab| {
                tab.child(
                    div()
                        .absolute()
                        .right(px(-(space::TIGHT + EDGE / 2.)))
                        .top(px((TAB - EDGE_HEIGHT) / 2.))
                        .w(px(EDGE))
                        .h(px(EDGE_HEIGHT))
                        .rounded_full()
                        .bg(accent),
                )
            })
            .tip(tip)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.column = Column::List;
                this.select_tab(tab, window, cx);
                this.query.focus_handle(cx).focus(window, cx);
            }))
            .into_any_element()
    }

    /// The search, its rule lit while it has the keyboard.
    fn search_field(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        h_flex()
            .h(px(HEADER))
            .px_3()
            .gap_2()
            .child(Icon::new(IconName::Search).small().text_color(muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.query).appearance(false).px_0().text_body()),
            )
    }

    /// The list, or what it says when it has no rows.
    fn list(&self, height: f32, cx: &mut Context<'_, Self>) -> AnyElement {
        let held_note = match self.tab {
            Tab::Harness(at) if self.query.read(cx).value().trim().is_empty() => self
                .data
                .harnesses
                .get(at)
                .and_then(|harness| harness.held.clone()),
            _ => None,
        };
        if self.rows.is_empty() {
            return self.empty(height, cx);
        }
        let count = self.rows.len();
        v_flex()
            .h(px(height))
            .px_1()
            .py_1()
            .when_some(held_note, |list, note| {
                list.child(
                    div()
                        .flex_none()
                        .px_2()
                        .pb_1()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(note),
                )
            })
            .child(
                uniform_list(
                    "model-picker-rows",
                    count,
                    cx.processor(|this, range: Range<usize>, _, cx| {
                        range.map(|row| this.row_view(row, cx)).collect::<Vec<_>>()
                    }),
                )
                .flex_1()
                .track_scroll(&self.scroll),
            )
            .into_any_element()
    }

    /// The list with no rows: Favorites' invitation, the search's miss,
    /// or the app's word for no models.
    fn empty(&self, height: f32, cx: &mut Context<'_, Self>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let query = self.query.read(cx).value().to_string();
        let (icon, title, line): (Option<Icon>, SharedString, Option<SharedString>) =
            if !query.trim().is_empty() {
                (None, no_match(&query).into(), None)
            } else if self.tab == Tab::Favorites {
                (
                    Some(Icon::default().path("icons/star.svg")),
                    NO_FAVORITES.into(),
                    Some(NO_FAVORITES_LINE.into()),
                )
            } else if let Some(harness) = match self.tab {
                Tab::Harness(at) => self.data.harnesses.get(at),
                Tab::Favorites => None,
            } {
                (None, no_models(&harness.name).into(), None)
            } else {
                (None, self.data.empty.clone().unwrap_or_default(), None)
            };
        v_flex()
            .h(px(height))
            .items_center()
            .justify_center()
            .gap_1()
            .px_4()
            .text_center()
            .children(icon.map(|icon| {
                icon.size(px(crate::icon_size::ROW))
                    .text_color(muted)
                    .mb_1()
            }))
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().foreground)
                    .child(title),
            )
            .children(line.map(|line| div().text_small().text_color(muted).child(line)))
            .into_any_element()
    }

    /// One model's row: its mark, name and detail, a check when current,
    /// its star and its shortcut.
    fn row_view(&self, row: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let Some(&model) = self.rows.get(row) else {
            return div().into_any_element();
        };
        let entry = &self.data.models[model];
        let theme = cx.theme();
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        let held = self.data.held(model).cloned();
        let highlighted = self.row == Some(row);
        let starred = self.data.is_starred(model);
        let current = self.data.current == Some(model);
        let marked = super::PickerData::rows_show_marks(self.tab, &self.query_text(cx));
        let mark = self
            .data
            .harnesses
            .get(entry.harness)
            .filter(|_| marked)
            .map(|harness| harness.mark);
        let fill = if self.column == Column::List {
            RowFill::Selected
        } else {
            RowFill::Hover
        };
        h_flex()
            .id(("model-picker-row", row))
            .w_full()
            .h(px(rows::ROW))
            .px_2()
            .gap_2()
            .rounded(theme.radius)
            .when(highlighted, |row| row.bg(fill.color(cx)))
            .children(mark.map(|mark| {
                mark.icon()
                    .size(px(crate::icon_size::INLINE))
                    .when(held.is_some(), |icon| icon.opacity(HELD))
            }))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .text_color(if held.is_some() { muted } else { foreground })
                            .child(entry.name.clone()),
                    )
                    .children(entry.detail.clone().map(|detail| {
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(muted)
                            .child(detail)
                    }))
                    .when(current, |name| {
                        name.child(
                            Icon::new(IconName::Check)
                                .xsmall()
                                .flex_none()
                                .text_color(muted),
                        )
                    }),
            )
            .when(starred || highlighted, |row_el| {
                row_el.child(Self::star(row, model, starred, cx))
            })
            .when(row < SHORTCUTS, |row_el| {
                row_el.child(keycap(shortcut_label(row + 1, cx), cx))
            })
            .when_some(held, Tipped::tip)
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.highlight(row, cx)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.choose(model, None, window, cx);
            }))
            .into_any_element()
    }

    /// A row's star: outlined to add, filled to take off.
    fn star(row: usize, model: usize, starred: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .id(("model-picker-star", row))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(rows::DENSE))
            .rounded(theme.radius)
            .hover(|style| style.bg(Fill::Hover.color(cx)))
            .child(
                Icon::default()
                    .path(if starred {
                        "icons/star-fill.svg"
                    } else {
                        "icons/star.svg"
                    })
                    .size(px(crate::icon_size::INLINE))
                    .text_color(if starred {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    }),
            )
            .tip(if starred { UNSTAR } else { STAR })
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.toggle_star(model, window, cx);
            }))
            .into_any_element()
    }

    /// The levels column: its heading with the model's name on the line
    /// under it, so a long name has the column's width, then its levels.
    fn levels(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let model = self.highlighted();
        let name = model.map(|model| self.data.models[model].name.clone());
        v_flex()
            .flex_none()
            .w(px(LEVELS))
            .h_full()
            .child(
                v_flex()
                    .debug_selector(|| "model-picker-levels-heading".to_owned())
                    .h(px(HEADER))
                    .px_3()
                    .justify_center()
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(muted)
                            .child(THINKING),
                    )
                    .children(name.map(|name| {
                        div()
                            .debug_selector(|| "model-picker-levels-model".to_owned())
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(muted)
                            .child(name)
                    })),
            )
            .child(div().h(px(1.)).w_full().bg(cx.theme().border))
            .child(v_flex().px_1().py_1().children(self.level_rows(cx)))
    }

    /// The highlighted model's levels as rows, or the note that it has
    /// none.
    fn level_rows(&self, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let Some(model) = self.highlighted() else {
            return Vec::new();
        };
        let entry = &self.data.models[model];
        let theme = cx.theme();
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        if entry.levels.is_empty() {
            return vec![
                div()
                    .px_2()
                    .py_2()
                    .text_small()
                    .text_color(muted)
                    .child(NO_LEVELS)
                    .into_any_element(),
            ];
        }
        let held = self.data.held(model).is_some();
        entry
            .levels
            .iter()
            .enumerate()
            .map(|(at, level)| {
                let current =
                    self.data.current == Some(model) && self.data.current_level == Some(at);
                let highlighted = self.column == Column::Levels && self.level == Some(at);
                h_flex()
                    .id(("model-picker-level", at))
                    .h(px(rows::ROW))
                    .px_2()
                    .gap_2()
                    .rounded(theme.radius)
                    .when(highlighted, |row| row.bg(RowFill::Selected.color(cx)))
                    .when(!highlighted && !held, |row| {
                        row.hover(|style| style.bg(RowFill::Hover.color(cx)))
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .text_color(if held { muted } else { foreground })
                            .child(level.label.clone()),
                    )
                    .when(level.default, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_small()
                                .text_color(muted)
                                .child(DEFAULT),
                        )
                    })
                    .when(current, |row| {
                        row.child(Icon::new(IconName::Check).small().text_color(foreground))
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose(model, Some(at), window, cx);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The levels under the list, where the picker is narrow: a row of
    /// segments.
    fn level_strip(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .min_h(px(HEADER))
            .px_3()
            .gap_2()
            .flex_wrap()
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().muted_foreground)
                    .child(THINKING),
            )
            .children(self.level_rows(cx))
    }

    /// Fast on the left where the Harness has it; the app's controls on
    /// the right.
    fn footer(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .h(px(FOOTER))
            .px_2()
            .gap_2()
            .justify_between()
            .child(h_flex().children(self.data.fast.map(|fast| Self::speed(fast, cx))))
            .child(
                h_flex()
                    .gap_1()
                    .children((0..self.data.footer.len()).map(|menu| self.footer_button(menu, cx))),
            )
    }

    /// Standard and Fast as two segments.
    fn speed(fast: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let (picked_fill, picked_ink) = picked_segment(cx);
        let segment =
            |id: &'static str, on: bool, icon: Option<&'static str>, label: &'static str| {
                h_flex()
                    .id(id)
                    .h(px(rows::DENSE))
                    .px_2()
                    .gap_1()
                    .rounded(theme.radius)
                    .text_body()
                    .when(on, |segment| segment.bg(picked_fill).text_color(picked_ink))
                    .when(!on, |segment| {
                        segment
                            .text_color(theme.muted_foreground)
                            .hover(|style| style.text_color(theme.foreground))
                    })
                    .children(icon.map(|path| Icon::default().path(path).xsmall()))
                    .child(label)
            };
        h_flex()
            .p_1()
            .gap_1()
            .rounded_lg()
            .bg(theme.muted)
            .child(
                segment("model-picker-standard", !fast, None, STANDARD)
                    .on_click(cx.listener(|this, _, window, cx| this.set_fast(false, window, cx))),
            )
            .child(
                segment("model-picker-fast", fast, Some("icons/zap.svg"), FAST)
                    .on_click(cx.listener(|this, _, window, cx| this.set_fast(true, window, cx))),
            )
            .into_any_element()
    }

    /// A footer control: its icon, the choice in effect and a caret up.
    fn footer_button(&self, menu: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let control = &self.data.footer[menu];
        let open = self.footer_open == Some(menu);
        h_flex()
            .id(("model-picker-footer", menu))
            .h(px(rows::DENSE))
            .px_2()
            .gap_1()
            .rounded(theme.radius)
            .text_body()
            .text_color(if open {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .when(open, |button| button.bg(RowFill::Selected.color(cx)))
            .hover(|style| {
                style
                    .text_color(theme.foreground)
                    .bg(RowFill::Hover.color(cx))
            })
            .child(Icon::default().path(control.icon.clone()).small())
            .child(control.label.clone())
            .child(Icon::new(IconName::ChevronUp).xsmall())
            .tip(control.heading.clone())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.keep_keys(window, cx);
                this.toggle_footer(menu, cx);
            }))
            .into_any_element()
    }

    /// The open footer control's list, over the picker's bottom right, no
    /// taller than the picker above the footer: it scrolls past that.
    fn footer_list(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let menu = self.footer_open?;
        let control = self.data.footer.get(menu)?;
        let theme = cx.theme();
        let (muted, foreground) = (theme.muted_foreground, theme.foreground);
        let options = control.options.iter().enumerate().map(|(at, option)| {
            let disabled = option.disabled.clone();
            let note = disabled.clone().or_else(|| option.detail.clone());
            h_flex()
                .id(("model-picker-footer-option", at))
                .items_start()
                .gap_2()
                .px_2()
                .py_1()
                .rounded(theme.radius)
                .when(disabled.is_none(), |row| {
                    row.hover(|style| style.bg(RowFill::Hover.color(cx)))
                })
                .child(
                    div()
                        .flex_none()
                        .pt(px(
                            (crate::type_ramp::BODY.line - crate::icon_size::INLINE) / 2.
                        ))
                        .w(px(crate::icon_size::INLINE))
                        .when(option.checked, |check| {
                            check.child(Icon::new(IconName::Check).small().text_color(foreground))
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_body()
                                .text_color(if disabled.is_some() {
                                    muted
                                } else {
                                    foreground
                                })
                                .child(option.label.clone()),
                        )
                        .children(
                            note.map(|note| div().text_small().text_color(muted).child(note)),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_footer(menu, at, window, cx);
                }))
        });
        Some(
            v_flex()
                .id("model-picker-footer-list")
                .absolute()
                .right(px(space::INLINE))
                // The picker's whole body, from its top edge to the footer:
                // the list covers the search and Thinking headings whole
                // instead of slicing them, and never leaves the picker.
                .top(px(space::TIGHT))
                .bottom(px(FOOTER + space::TIGHT))
                .w(px(FOOTER_LIST))
                .overflow_y_scroll()
                .p_1()
                .gap_1()
                .rounded(theme.radius_lg)
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .shadow_md()
                .occlude()
                .child(
                    div()
                        .px_2()
                        .pt_1()
                        .pb_1()
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(control.heading.clone()),
                )
                .children(options)
                .into_any_element(),
        )
    }
}

/// How faded a held Harness's marks and names are.
const HELD: f32 = 0.45;
