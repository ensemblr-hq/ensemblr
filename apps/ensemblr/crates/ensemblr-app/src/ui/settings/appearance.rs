//! Appearance: the theme, the colour-blind palette, increased contrast,
//! reduced motion, the code theme with its preview, fonts, Markdown, the
//! title bar and the terminal (phase 15 §1.2, §1.9, Builder C).

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeSet;

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{group, section};
use ensemblr_ui::theme::CodeTheme;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
    linear_color_stop, linear_gradient, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use serde_json::json;

use super::pane::{PaneContext, blank};
use super::row::form::{Form, stack};
use super::row::setting_row_over;
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::strings::appearance as words;
use crate::strings::settings_rows as rows;
use crate::ui::status_mark::status_mark;

/// The pane, built for `context` in `window` through `cx`. It reads the
/// installed fonts once for the visit: listing them asks the system.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let Some(config) = context.config.clone() else {
        return blank(cx);
    };
    let fonts: BTreeSet<String> = cx.text_system().all_font_names().into_iter().collect();
    cx.new(|cx| AppearancePane {
        form: Form::new(Pane::Appearance, config, window, cx),
        fonts,
    })
    .into()
}

/// Appearance, while it shows.
struct AppearancePane {
    form: Form,
    /// The fonts installed, for the font fields' warning.
    fonts: BTreeSet<String>,
}

impl std::fmt::Debug for AppearancePane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppearancePane")
            .field("fonts", &self.fonts.len())
            .finish_non_exhaustive()
    }
}

impl Render for AppearancePane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut sections = vec![self.interface(window, cx), self.code(window, cx)];
        // Probed, so a snapshot scrolls until the group shows.
        let timeline = self.form.group(GroupId::Timeline, window, cx);
        sections.push(
            div()
                .child(timeline)
                .probe("settings-timeline")
                .into_any_element(),
        );
        sections.push(self.terminal(window, cx));
        stack(sections)
    }
}

impl AppearancePane {
    /// The interface: the theme, the status colours with how they look
    /// now under their picker, contrast and motion, one short row each, so
    /// the whole card shows in the first screen.
    fn interface(&self, window: &Window, cx: &App) -> AnyElement {
        let rows = [
            SettingId::Theme,
            SettingId::AccessibleColors,
            SettingId::IncreaseContrast,
            SettingId::ReduceMotion,
        ]
        .into_iter()
        .filter_map(|id| self.form.row(id, cx))
        .map(|row| {
            let extra = (row.id == SettingId::AccessibleColors).then(|| swatches(cx));
            self.form.setting_over(&row, extra, window, cx)
        })
        .collect();
        section(rows::group(GroupId::Theme), None, group(rows, cx), cx).into_any_element()
    }

    /// Code: the theme with its preview under its picker, then the font,
    /// its warning, and ligatures, in one card.
    fn code(&self, window: &Window, cx: &App) -> AnyElement {
        let font = |id| {
            self.form
                .row(id, cx)
                .map(|row| self.form.setting(&row, window, cx))
        };
        let rows = std::iter::once(self.code_theme(cx))
            .chain(font(SettingId::MonoFont))
            .chain(self.font_warning(SettingId::MonoFont, cx))
            .chain(font(SettingId::CodeLigatures))
            .collect();
        section(rows::group(GroupId::Code), None, group(rows, cx), cx).into_any_element()
    }

    /// The terminal's font, size and scrollback, with the font's warning.
    fn terminal(&self, window: &Window, cx: &App) -> AnyElement {
        let settings = [
            SettingId::TerminalFont,
            SettingId::TerminalFontSize,
            SettingId::TerminalScrollbackMb,
        ];
        let extra = self
            .font_warning(SettingId::TerminalFont, cx)
            .into_iter()
            .collect();
        let body = self.form.body(&settings, extra, window, cx);
        section(rows::group(GroupId::Terminal), None, body, cx).into_any_element()
    }

    /// The code theme's family now: an id the schema doesn't have falls
    /// back to the default (its row says so).
    fn family(&self, cx: &App) -> CodeTheme {
        self.form
            .row(SettingId::CodeTheme, cx)
            .and_then(|row| row.text().and_then(CodeTheme::from_id))
            .unwrap_or_default()
    }

    /// The code theme's row: a picker of the four families.
    fn code_theme(&self, cx: &App) -> AnyElement {
        let Some(row) = self.form.row(SettingId::CodeTheme, cx) else {
            return div().into_any_element();
        };
        let family = self.family(cx);
        let stored = row.text().map(str::to_owned);
        let picks = CodeTheme::ALL
            .iter()
            .map(|theme| Pick {
                label: words::code_theme(*theme).into(),
                detail: words::code_cuts(*theme).into(),
                checked: *theme == family,
            })
            .collect();
        let config = self.form.config().clone();
        let control = picker(
            SettingId::CodeTheme.key(),
            words::code_theme(family),
            row.off.is_some(),
            picks,
            move |index, _, cx| {
                let Some(theme) = CodeTheme::ALL.get(index).copied() else {
                    return;
                };
                // A light id stands for its dark sibling: keep the one stored.
                let same = stored.as_deref().and_then(CodeTheme::from_id) == Some(theme);
                if !same {
                    let value = Some(json!(words::code_id(theme)));
                    config.update(cx, |config, cx| config.set(SettingId::CodeTheme, value, cx));
                }
            },
        )
        .into_any_element();
        setting_row_over(
            rows::label(SettingId::CodeTheme),
            Some(words::CODE_THEME_LINE.into()),
            control,
            &self.form.state(&row, cx),
            Some(preview(family, cx)),
            cx,
        )
    }

    /// A warning row under a font field whose family isn't installed.
    fn font_warning(&self, id: SettingId, cx: &App) -> Option<AnyElement> {
        let row = self.form.row(id, cx)?;
        let family = row.text()?.trim();
        if family.is_empty() || self.fonts.contains(family) {
            return None;
        }
        Some(
            h_flex()
                .px_4()
                .py_2()
                .gap_2()
                .child(
                    Icon::new(IconName::TriangleAlert)
                        .xsmall()
                        .text_color(cx.theme().muted_foreground),
                )
                .child(
                    div()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::font_missing(family)),
                )
                .into_any_element(),
        )
    }
}

/// The status colours as the palette paints them: each mark, then a diff's
/// counts, so a palette is chosen by what it looks like.
fn swatches(cx: &App) -> AnyElement {
    let hues = ensemblr_ui::theme::hues(cx);
    let mark = |mark: Mark, name: &'static str| {
        h_flex().gap_2().child(status_mark(mark, cx)).child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(name),
        )
    };
    let count = |text: &'static str, color: Hsla| {
        div()
            .text_small()
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .child(text)
    };
    h_flex()
        .debug_selector(|| "status-swatches".to_owned())
        .flex_wrap()
        .gap_x_4()
        .gap_y_2()
        .pt_1()
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .child(words::PREVIEW),
        )
        .child(mark(
            Mark::NeedsYou {
                why: NeedsYou::Approval,
            },
            words::NEEDS_YOU.get(),
        ))
        .child(mark(
            Mark::Failed {
                failure: TurnFailure::Refusal,
            },
            words::FAILED.get(),
        ))
        .child(mark(Mark::Finished, words::FINISHED.get()))
        .child(
            h_flex()
                .gap_2()
                .child(count("+412", hues.diff_add))
                .child(count("−38", hues.diff_remove)),
        )
        .into_any_element()
}

/// One token of the preview: its text and the scope that colours it.
type Token = (&'static str, &'static str);

/// Eight lines of Rust, scope by scope.
const SAMPLE: [&[Token]; 8] = [
    &[("// Every agent gets a branch of its own.", "comment")],
    &[
        ("fn", "keyword"),
        (" ", ""),
        ("spawn", "function"),
        ("(", "punctuation"),
        ("count", "variable"),
        (": ", "punctuation"),
        ("u32", "type"),
        (") {", "punctuation"),
    ],
    &[
        ("    ", ""),
        ("let", "keyword"),
        (" base ", "variable"),
        ("=", "operator"),
        (" ", ""),
        ("\"main\"", "string"),
        (";", "punctuation"),
    ],
    &[
        ("    ", ""),
        ("for", "keyword"),
        (" n ", "variable"),
        ("in", "keyword"),
        (" ", ""),
        ("1", "number"),
        ("..=", "operator"),
        ("count", "variable"),
        (" {", "punctuation"),
    ],
    &[
        ("        ", ""),
        ("let", "keyword"),
        (" name ", "variable"),
        ("=", "operator"),
        (" ", ""),
        ("format!", "function"),
        ("(", "punctuation"),
        ("\"agent-{n}\"", "string"),
        (");", "punctuation"),
    ],
    &[
        ("        ", ""),
        ("Workspace", "type"),
        ("::", "punctuation"),
        ("cut", "function"),
        ("(", "punctuation"),
        ("base", "variable"),
        (", ", "punctuation"),
        ("&", "operator"),
        ("name", "variable"),
        (")?;", "punctuation"),
    ],
    &[("    }", "punctuation")],
    &[("}", "punctuation")],
];

/// How narrow a cut of the preview gets beside the other before the two
/// stack, each the row's full width: the sample's longest line, 40
/// characters of a 12 px code font at 0.6 em, with the line numbers, the
/// padding and the edge. A wider code font is clipped under the fade.
const CUT_MIN_WIDTH: f32 = 344.;

/// The fade at a cut's right edge, over a line too long for the cut.
const CUT_FADE: f32 = 24.;

/// The preview: the sample in the family's light and dark cuts side by
/// side, light first in either mode, so the two read the same way round
/// in both. They stack when the row is too narrow for both.
fn preview(family: CodeTheme, cx: &App) -> AnyElement {
    h_flex()
        .debug_selector(|| "code-preview".to_owned())
        .w_full()
        .flex_wrap()
        .gap_3()
        .pt_2()
        .child(cut(family, false, cx))
        .child(cut(family, true, cx))
        .into_any_element()
}

/// One cut of the preview. Its lines never cross its edge: a line longer
/// than the cut, in a wide code font or a narrow window, is clipped under
/// a fade into the cut's background, inside its padding.
fn cut(family: CodeTheme, dark: bool, cx: &App) -> AnyElement {
    let color = |key: &str| family.color(dark, key);
    let foreground = color("editor.foreground").unwrap_or(cx.theme().foreground);
    let numbers = color("editor.line_number").unwrap_or(cx.theme().muted_foreground);
    let ground = color("editor.background").unwrap_or(cx.theme().muted);
    let lines = SAMPLE.iter().enumerate().map(|(index, tokens)| {
        h_flex()
            .flex_none()
            .whitespace_nowrap()
            .child(
                div()
                    .w(px(24.))
                    .flex_none()
                    .text_color(numbers)
                    .child(SharedString::from((index + 1).to_string())),
            )
            .children(tokens.iter().map(|(text, scope)| {
                let tint = if scope.is_empty() {
                    foreground
                } else {
                    color(scope).unwrap_or(foreground)
                };
                div().flex_none().text_color(tint).child(*text)
            }))
    });
    let code = div()
        .debug_selector(move || {
            format!("code-preview-lines-{}", if dark { "dark" } else { "light" })
        })
        .relative()
        .w_full()
        .min_w_0()
        .overflow_hidden()
        .child(v_flex().gap_1().children(lines))
        .child(
            div()
                .debug_selector(move || {
                    format!("code-preview-fade-{}", if dark { "dark" } else { "light" })
                })
                .absolute()
                .top_0()
                .right_0()
                .h_full()
                .w(px(CUT_FADE))
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(ground.opacity(0.), 0.),
                    linear_color_stop(ground, 1.),
                )),
        );
    v_flex()
        .debug_selector(move || format!("code-preview-cut-{}", if dark { "dark" } else { "light" }))
        .flex_1()
        // Two cuts sit side by side down to this width, then stack; one
        // alone still shrinks with a narrower column.
        .flex_basis(px(CUT_MIN_WIDTH))
        .min_w_0()
        .overflow_hidden()
        .gap_1()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(ground)
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(
            div()
                .pb_1()
                .text_color(numbers)
                .child(words::cut_name(family, dark)),
        )
        .child(code)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::theme::CodeTheme;
    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
        Styled as _, TestAppContext, Window, div, px,
    };
    use gpui_component::Root;

    /// The preview in a column `width` wide.
    struct Column {
        width: f32,
    }

    impl Render for Column {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            div()
                .debug_selector(|| "column".to_owned())
                .w(px(self.width))
                .child(super::preview(CodeTheme::default(), cx))
        }
    }

    /// Every cut and its clipped lines sit inside the column, the lines
    /// inside the cut's padding with the fade at their right edge, whatever
    /// the column's width.
    #[gpui::test]
    fn a_code_preview_never_runs_past_its_cut_at_any_width(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        for width in [300., 420., 560., 728., 1100.] {
            let (_, cx) = cx.add_window_view(|window, cx| {
                let view = cx.new(|_| Column { width });
                Root::new(view, window, cx)
            });
            cx.run_until_parked();
            let column = cx.debug_bounds("column").expect("the column draws");
            for (mode, cut, lines, fade) in [
                (
                    "dark",
                    "code-preview-cut-dark",
                    "code-preview-lines-dark",
                    "code-preview-fade-dark",
                ),
                (
                    "light",
                    "code-preview-cut-light",
                    "code-preview-lines-light",
                    "code-preview-fade-light",
                ),
            ] {
                let cut = cx.debug_bounds(cut).expect("the cut draws");
                let lines = cx.debug_bounds(lines).expect("the lines draw");
                let fade = cx.debug_bounds(fade).expect("the fade draws");
                assert!(cut.right() <= column.right(), "{mode} cut at {width}");
                assert!(
                    lines.right() <= cut.right() - px(12.),
                    "{mode} lines at {width}: {lines:?} in {cut:?}"
                );
                assert_eq!(fade.right(), lines.right(), "{mode} fade at {width}");
            }
        }
    }
}
