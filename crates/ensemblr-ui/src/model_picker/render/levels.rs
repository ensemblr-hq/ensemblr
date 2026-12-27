//! The levels column, and the strip it becomes where the picker is narrow.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::{HEADER, LEVELS};
use crate::model_picker::{Column, DEFAULT, ModelPicker, NO_LEVELS, THINKING};
use crate::space::rows;
use crate::state::Fill;
use crate::type_ramp::TypeRamp as _;

impl ModelPicker {
    /// The levels column: its heading with the model's name on the line
    /// under it, so a long name has the column's width, then its levels.
    pub(super) fn levels(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let name = self.highlighted_model().map(|model| model.name.clone());
        v_flex()
            .relative()
            .flex_none()
            .w(px(LEVELS))
            .h_full()
            .child(self.aim.probe())
            // Arrived: the row last crossed on the way stays unhighlighted.
            .on_mouse_move(cx.listener(|this, _, _, _| this.aim.left_list()))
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
    /// none; empty while no model is highlighted. `cx` supplies the theme and
    /// the rows' listeners.
    pub(super) fn level_rows(&self, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let Some((model, entry)) = self
            .highlighted()
            .and_then(|model| Some((model, self.data.models.get(model)?)))
        else {
            return Vec::new();
        };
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
                    .when(highlighted, |row| row.bg(Fill::Selected.color(cx)))
                    .when(!highlighted && !held, |row| {
                        row.hover(|style| style.bg(Fill::Hover.color(cx)))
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
    pub(super) fn level_strip(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
}
