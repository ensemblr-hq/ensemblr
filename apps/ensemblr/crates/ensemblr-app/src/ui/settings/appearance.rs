//! Appearance: the theme, the colour-blind palette, increased contrast,
//! reduced motion, the code theme with its preview, fonts, Markdown, the
//! title bar and the terminal (phase 15 §1.2, §1.9, Builder C).

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeSet;

use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::timeline::TurnFailure;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::section;
use ensemblr_ui::theme::CodeTheme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};
use serde_json::json;

use super::pane::{Blank, PaneContext};
use super::row::form::{Form, config_of, stack};
use super::row::setting_row;
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::strings::appearance as words;
use crate::strings::settings_rows as rows;
use crate::ui::status_mark::status_mark;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    let Some(config) = config_of(cx) else {
        return Blank::view(cx);
    };
    // Read once for the visit: listing the fonts asks the system.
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
        let mut sections = Vec::new();
        for id in [GroupId::Theme, GroupId::Colour, GroupId::Motion] {
            sections.push(match id {
                GroupId::Colour => self.colour(window, cx),
                _ => self.form.group(id, window, cx),
            });
        }
        sections.push(self.code(window, cx));
        sections.push(self.form.group(GroupId::Timeline, window, cx));
        sections.push(self.terminal(window, cx));
        // The system's title bar is a Linux choice: macOS always has its own.
        if !cfg!(target_os = "macos") {
            sections.push(self.form.group(GroupId::Window, window, cx));
        }
        stack(sections)
    }
}

impl AppearancePane {
    /// Colour: the palettes with the status colours as they look now right
    /// under them, then contrast.
    fn colour(&self, window: &Window, cx: &App) -> AnyElement {
        let body = v_flex()
            .gap_3()
            .child(
                self.form
                    .body(&[SettingId::AccessibleColors], Vec::new(), window, cx),
            )
            .child(ensemblr_ui::settings_parts::group(vec![swatches(cx)], cx))
            .child(
                self.form
                    .body(&[SettingId::IncreaseContrast], Vec::new(), window, cx),
            );
        section(
            rows::group(GroupId::Colour),
            rows::group_line(GroupId::Colour),
            body,
            cx,
        )
        .into_any_element()
    }

    /// Code: the theme with its preview, then the font and ligatures.
    fn code(&self, window: &Window, cx: &App) -> AnyElement {
        let extra = self
            .font_warning(SettingId::MonoFont, cx)
            .into_iter()
            .collect();
        let body = v_flex()
            .gap_3()
            .child(ensemblr_ui::settings_parts::group(
                vec![self.code_theme(cx)],
                cx,
            ))
            .child(preview(self.family(cx), cx))
            .child(self.form.body(
                &[SettingId::MonoFont, SettingId::CodeLigatures],
                extra,
                window,
                cx,
            ));
        section(rows::group(GroupId::Code), None, body, cx).into_any_element()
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
        setting_row(
            rows::label(SettingId::CodeTheme),
            Some(words::CODE_THEME_LINE.into()),
            control,
            &self.form.state(&row, cx),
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
        h_flex().gap_1p5().child(status_mark(mark, cx)).child(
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
        .flex_wrap()
        .gap_x_4()
        .gap_y_2()
        .px_4()
        .py_2p5()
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
            words::NEEDS_YOU,
        ))
        .child(mark(
            Mark::Failed {
                failure: TurnFailure::Refusal,
            },
            words::FAILED,
        ))
        .child(mark(Mark::Finished, words::FINISHED))
        .child(
            h_flex()
                .gap_1p5()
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

/// The preview: the sample in the family's dark and light cuts side by
/// side, so both are seen whatever the mode.
fn preview(family: CodeTheme, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_3()
        .child(cut(family, true, cx))
        .child(cut(family, false, cx))
        .into_any_element()
}

/// One cut of the preview.
fn cut(family: CodeTheme, dark: bool, cx: &App) -> AnyElement {
    let color = |key: &str| family.color(dark, key);
    let foreground = color("editor.foreground").unwrap_or(cx.theme().foreground);
    let numbers = color("editor.line_number").unwrap_or(cx.theme().muted_foreground);
    let lines = SAMPLE.iter().enumerate().map(|(index, tokens)| {
        h_flex()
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
                div().text_color(tint).child(*text)
            }))
    });
    v_flex()
        .flex_1()
        .min_w(px(280.))
        .gap_0p5()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(color("editor.background").unwrap_or(cx.theme().muted))
        .font_family(cx.theme().mono_font_family.clone())
        .text_small()
        .child(
            div()
                .pb_1()
                .text_color(numbers)
                .child(words::cut_name(family, dark)),
        )
        .children(lines)
        .when(dark, |cut| {
            cut.debug_selector(|| "code-preview-dark".to_owned())
        })
        .into_any_element()
}
