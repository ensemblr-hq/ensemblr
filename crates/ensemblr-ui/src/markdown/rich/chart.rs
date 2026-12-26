//! A fenced `chart` block, drawn natively: its title, the plot at the
//! column's width and [`plot::HEIGHT`] tall, a legend under it for more
//! than one series, and two actions. *View data* swaps the chart for its
//! data as a table, drawn by the shared table renderer, and back; *Copy*
//! copies the data as tab-separated text. A spec that doesn't parse shows
//! as the code block it is, with "Couldn't draw this chart." under it.

use crate::tooltip::Tipped as _;
use ensemblr_chart::{ChartError, ChartSpec, Mark as SpecMark, Marker, to_tsv};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{MarkdownNode, TextView};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::parse;
use super::plot::{self, Colors};
use crate::parts::Dense as _;
use crate::type_ramp::TypeRamp as _;
use crate::words::msg;
use ensemblr_lang::Msg;

/// What a chart that doesn't parse says under its code block.
pub const UNDRAWN: Msg = msg("ui-markdown-chart-undrawn");
/// *View data*'s label, and its tooltip.
pub(crate) const VIEW_DATA: Msg = msg("ui-markdown-chart-view-data");
const VIEW_DATA_TIP: Msg = msg("ui-markdown-chart-view-data-tip");
/// What *View data* says while the table shows.
pub(crate) const VIEW_CHART: Msg = msg("ui-markdown-chart-view-chart");
const VIEW_CHART_TIP: Msg = msg("ui-markdown-chart-view-chart-tip");
/// *Copy*'s tooltips.
const COPY_DATA: Msg = msg("ui-markdown-chart-copy-data");
const COPIED: Msg = msg("ui-markdown-chart-copied");

/// What a chart keeps between frames.
struct ChartState {
    /// Whether it shows its data instead.
    data: bool,
    /// Whether *Copy* copied a moment ago.
    copied: bool,
}

/// Draws the chart `node` holds.
pub(super) fn render(node: &MarkdownNode, window: &mut Window, cx: &mut App) -> AnyElement {
    let Some(chart) = node.data::<parse::Chart>() else {
        return node.as_text().to_owned().into_any_element();
    };
    let key = node.source_range().map_or(0, |range| range.start);
    match &chart.spec {
        Ok(spec) => drawn(spec, key, window, cx),
        // A block still being written shows as code until it closes.
        Err(ChartError::Unfinished) if !closed(&chart.source) => {
            undrawn(&chart.source, key, false, cx)
        }
        Err(_) => undrawn(&chart.source, key, true, cx),
    }
}

/// Whether the fenced block `source` has its closing fence: one whose spec
/// is cut short then will never finish.
pub(super) fn closed(source: &str) -> bool {
    source
        .trim_end()
        .lines()
        .skip(1)
        .last()
        .is_some_and(|line| {
            line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~")
        })
}

/// The spec that didn't parse: its code block, and a muted line under it
/// when it is `wrong` rather than unfinished.
fn undrawn(source: &str, key: usize, wrong: bool, cx: &App) -> AnyElement {
    v_flex()
        .debug_selector(move || format!("chart-failed-{key}"))
        .w_full()
        .gap_1()
        .child(
            TextView::markdown(
                SharedString::from(format!("chart-source-{key}")),
                source.to_owned(),
            )
            .selectable(true)
            .plugin(super::Plain),
        )
        .when(wrong, |block| {
            block.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(UNDRAWN),
            )
        })
        .into_any_element()
}

/// The chart of `spec`, or its data while *View data* is on.
fn drawn(spec: &ChartSpec, key: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let state = window.use_keyed_state(
        SharedString::from(format!("chart-state-{key}")),
        cx,
        |_, _| ChartState {
            data: false,
            copied: false,
        },
    );
    let (data, copied) = {
        let state = state.read(cx);
        (state.data, state.copied)
    };
    let title = spec.title.clone().map(|title| {
        div()
            .text_body()
            .font_weight(gpui::FontWeight::MEDIUM)
            .min_w_0()
            .truncate()
            .child(title)
    });
    let header = h_flex()
        .w_full()
        .gap_2()
        .justify_between()
        .child(title.unwrap_or_else(div))
        .child(actions(spec, key, &state, (data, copied)));
    let body = if data {
        table(spec, key)
    } else {
        v_flex()
            .w_full()
            .gap_2()
            .child(picture(spec, cx))
            .children(legend(spec, cx))
            .into_any_element()
    };
    let leaving = state.clone();
    v_flex()
        .id(SharedString::from(format!("chart-{key}")))
        .on_hover(move |hovered, _, cx| {
            if !hovered {
                leaving.update(cx, |state, cx| {
                    if state.copied {
                        state.copied = false;
                        cx.notify();
                    }
                });
            }
        })
        .debug_selector(move || format!("chart-{key}"))
        .w_full()
        .gap_2()
        .child(header)
        .child(body)
        .into_any_element()
}

/// *View data* and *Copy*, both in the tab order and with tooltips.
fn actions(
    spec: &ChartSpec,
    key: usize,
    state: &Entity<ChartState>,
    (data, copied): (bool, bool),
) -> impl IntoElement {
    let toggle = state.clone();
    let copying = state.clone();
    let tsv = to_tsv(spec);
    h_flex()
        .flex_none()
        .gap_1()
        .child(
            div()
                .debug_selector(move || format!("chart-data-{key}"))
                .child(
                    Button::new(SharedString::from(format!("chart-data-{key}")))
                        .ghost()
                        .dense()
                        .icon(if data {
                            gpui::assets::IconName::ChartColumn
                        } else {
                            gpui::assets::IconName::Table
                        })
                        .label(if data { VIEW_CHART } else { VIEW_DATA })
                        .tip(if data { VIEW_CHART_TIP } else { VIEW_DATA_TIP })
                        .on_click(move |_, _, cx| {
                            toggle.update(cx, |state, cx| {
                                state.data = !state.data;
                                cx.notify();
                            });
                        }),
                ),
        )
        .child(
            div()
                .debug_selector(move || {
                    let verb = if copied { "copied" } else { "copy" };
                    format!("chart-{verb}-{key}")
                })
                .child(
                    Button::new(SharedString::from(format!("chart-copy-{key}")))
                        .ghost()
                        .dense()
                        .icon(if copied {
                            IconName::Check
                        } else {
                            IconName::Copy
                        })
                        .tip(if copied { COPIED } else { COPY_DATA })
                        .on_click(move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(tsv.clone()));
                            copying.update(cx, |state, cx| {
                                state.copied = true;
                                cx.notify();
                            });
                        }),
                ),
        )
}

/// The chart itself, painted at the column's width.
fn picture(spec: &ChartSpec, cx: &App) -> impl IntoElement {
    let colors = colors(cx);
    let font = gpui::font(cx.theme().font_family.clone());
    let spec = spec.clone();
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let measure_font = font.clone();
            let system = window.text_system().clone();
            let measure = move |text: &str| {
                let run = gpui::TextRun {
                    len: text.len(),
                    font: measure_font.clone(),
                    color: colors.text,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                f32::from(
                    system
                        .shape_line(
                            SharedString::from(text.to_owned()),
                            px(crate::type_ramp::SMALL.size),
                            &[run],
                            None,
                        )
                        .width,
                )
            };
            let drawing = plot::draw(&spec, plot::frame(bounds), &measure);
            plot::paint(&drawing, &colors, &font, window, cx);
        },
    )
    .w_full()
    .h(px(plot::HEIGHT))
}

/// The chart's colours, from the theme.
fn colors(cx: &App) -> Colors {
    let theme = cx.theme();
    Colors {
        text: theme.muted_foreground,
        grid: theme.border,
        axis: theme.muted_foreground.opacity(0.6),
        surface: theme.background,
        series: [
            theme.chart_1,
            theme.chart_2,
            theme.chart_3,
            theme.chart_4,
            theme.chart_5,
        ],
    }
}

/// The legend under a chart of more than one series: each series' colour,
/// with its marker on a line or point chart, and its name.
fn legend(spec: &ChartSpec, cx: &App) -> Option<impl IntoElement> {
    let names = spec.series_names();
    if names.len() < 2 {
        return None;
    }
    let colors = colors(cx);
    let lined = matches!(spec.mark, SpecMark::Line | SpecMark::Point);
    Some(
        h_flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_1()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .children(names.into_iter().enumerate().map(move |(index, name)| {
                let color = colors.series(index);
                let marker = if lined {
                    Marker::of(index)
                } else {
                    Marker::Square
                };
                let surface = colors.surface;
                h_flex()
                    .gap_2()
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |bounds, (), window, _| {
                                let center = bounds.center();
                                plot::paint_marker(
                                    marker,
                                    (f32::from(center.x), f32::from(center.y)),
                                    color,
                                    surface,
                                    window,
                                );
                            },
                        )
                        .size(px(2. * plot::MARKER + 4.)),
                    )
                    .child(name.unwrap_or_default())
            })),
    )
}

/// `text` as one table cell: its pipes escaped, and every line break,
/// which would end the row and let the rest read as Markdown of its own, a
/// space.
fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace(['\r', '\n'], " ")
}

/// The chart's data as a table, drawn by the shared table renderer.
fn table(spec: &ChartSpec, key: usize) -> AnyElement {
    let table = spec.table();
    let row = |cells: &[String]| {
        format!(
            "| {} |",
            cells
                .iter()
                .map(|text| cell(text))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    };
    let mut markdown = vec![
        row(&table.header),
        // The values, second, line up on the right.
        format!(
            "|{}",
            (0..table.header.len())
                .map(|column| if column == 1 { " ---: |" } else { " --- |" })
                .collect::<String>()
        ),
    ];
    markdown.extend(table.rows.iter().map(|cells| row(cells)));
    div()
        .debug_selector(move || format!("chart-table-{key}"))
        .w_full()
        .child(
            TextView::markdown(
                SharedString::from(format!("chart-table-{key}")),
                markdown.join("\n"),
            )
            .selectable(true)
            .plugin(super::Plain)
            .on_link_click(crate::markdown::open_address),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_label_stays_inside_its_cell_whatever_breaks_its_lines() {
        assert_eq!(
            super::cell("a|b\r\r[x](file:///run.command)\nc"),
            "a\\|b  [x](file:///run.command) c"
        );
    }
}
