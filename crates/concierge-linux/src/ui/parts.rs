//! Small pieces the views share: the brand mark, headings, muted text, the
//! icon for each tool, Trigger and kind of file, a path's file name, the
//! time now, and chrome that keeps its presses from selecting text.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::assets::IconName as Lucide;
use gpui::{
    App, Bounds, FontWeight, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement as _, PathBuilder, Pixels, SharedString, Styled as _, canvas, div, hsla, point,
    px,
};
use gpui_component::{ActiveTheme as _, GlobalState, Icon, IconName};

use crate::mark;
use crate::model::automations::TriggerKind;
use crate::model::files::FileKind;

/// Concierge's accent: the warm orange of the mark's amber disc.
pub(crate) fn brand() -> Hsla {
    hsla(28. / 360., 0.79, 0.57, 1.)
}

/// The brand's orange for text: [`brand`] in dark mode, and a darker burnt
/// orange in light mode, where the bright one is too faint to read.
pub(crate) fn brand_text(cx: &App) -> Hsla {
    if cx.theme().is_dark() {
        brand()
    } else {
        gpui::rgb(0x009a_5218).into()
    }
}

/// The frame of a card that asks the user for something, above the
/// composer: a permission request or Claude's Questions. It is the
/// composer's neutral surface, so the two read as one place to answer in;
/// the accent is left to what the user acts on inside it.
pub(crate) fn attention_card(cx: &App) -> gpui::Div {
    gpui_component::v_flex()
        .gap_3()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .shadow_sm()
}

/// A key as a small keycap, for the hints that say which keys do what.
pub(crate) fn keycap(key: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .px_1()
        .rounded_md()
        .border_1()
        .border_color(cx.theme().border)
        .font_family(cx.theme().mono_font_family.clone())
        .text_xs()
        .text_color(cx.theme().foreground)
        .child(key.into())
}

/// A Question left unanswered: plain italic text behind a warning sign.
pub(crate) fn no_answer(cx: &App) -> gpui::AnyElement {
    gpui_component::h_flex()
        .gap_1p5()
        .text_sm()
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(px(13.))
                .text_color(cx.theme().warning),
        )
        .child(
            div()
                .italic()
                .text_color(cx.theme().foreground)
                .child("No answer"),
        )
        .into_any_element()
}

/// The light where the mark's discs overlap.
fn brand_glow() -> Hsla {
    hsla(36. / 360., 1., 0.74, 1.)
}

/// The mark, drawn at `size`: a neutral disc and an amber one, lit where
/// they overlap, as in the app icon.
pub(crate) fn brand_mark(size: Pixels) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |bounds, (), window, cx| {
            let neutral = cx.theme().foreground.opacity(0.7);
            for (outline, color) in [
                (mark::FIRST_ALONE, neutral),
                (mark::SECOND_ALONE, brand()),
                (mark::LENS, brand_glow()),
            ] {
                match mark_path(outline, bounds) {
                    Ok(path) => window.paint_path(path, color),
                    Err(error) => tracing::warn!(%error, "couldn't draw the mark"),
                }
            }
        },
    )
    .size(size)
    .flex_none()
}

/// One region of the mark, scaled into `bounds`.
fn mark_path(
    outline: mark::Outline,
    bounds: Bounds<Pixels>,
) -> Result<gpui::Path<Pixels>, impl std::fmt::Display> {
    let side = bounds.size.width.min(bounds.size.height);
    let at = |(x, y): mark::Point| bounds.origin + point(side * x, side * y);
    let radius = side * mark::RADIUS;
    let mut path = PathBuilder::fill();
    path.move_to(at(outline.from));
    for arc in outline.arcs {
        path.arc_to(
            point(radius, radius),
            px(0.),
            arc.large,
            arc.clockwise,
            at(arc.to),
        );
    }
    path.close();
    path.build()
}

/// A small label over a group of rows.
pub(crate) fn heading(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// Secondary text.
pub(crate) fn muted(text: impl Into<SharedString>, cx: &App) -> impl IntoElement {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

/// The icon a tool call shows.
pub(crate) fn tool_icon(tool: &str) -> IconName {
    match tool {
        "Bash" | "BashOutput" | "KillShell" => IconName::SquareTerminal,
        "Read" | "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => IconName::FileText,
        "Glob" | "Grep" => IconName::Search,
        "WebFetch" | "WebSearch" => IconName::Globe,
        "Task" | "Agent" => IconName::Bot,
        "TodoWrite" => IconName::CircleCheck,
        tool if tool.starts_with("mcp__") => IconName::Cpu,
        _ => IconName::Asterisk,
    }
}

/// The glyph of the button that shows or hides the Main window's sidebar.
/// Its SVG must be one `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) const SIDEBAR_GLYPH: Lucide = Lucide::PanelLeft;

/// The glyph of the button that shows or hides a Task's Outputs panel. Its
/// SVG must be one `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) const OUTPUTS_GLYPH: Lucide = Lucide::PanelRight;

/// The icon for the file at `path`: one glyph per kind of file, as Zed's
/// file icons have, drawn from the Lucide set Zed's icons come from.
pub(crate) fn file_icon(path: &Path) -> Icon {
    Icon::new(file_glyph(FileKind::of(path)))
}

/// The glyph for `kind`. Its SVG must be one `crate::ui::assets` serves, or
/// the icon draws nothing.
const fn file_glyph(kind: FileKind) -> Lucide {
    match kind {
        FileKind::Image => Lucide::FileImage,
        FileKind::Audio => Lucide::FileMusic,
        FileKind::Video => Lucide::FileVideoCamera,
        FileKind::Pdf => Lucide::FileScan,
        FileKind::Document => Lucide::FilePen,
        FileKind::Spreadsheet => Lucide::FileSpreadsheet,
        FileKind::Presentation => Lucide::Presentation,
        FileKind::Archive => Lucide::FileArchive,
        FileKind::Code => Lucide::FileCode,
        FileKind::Data => Lucide::FileBraces,
        FileKind::Font => Lucide::FileType,
        FileKind::Text => Lucide::FileText,
        FileKind::Other => Lucide::File,
    }
}

/// The last part of `path`, or all of it when it has none, as `/` has.
pub(crate) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The icon an Automation shows for what starts its Runs.
pub(crate) const fn trigger_icon(kind: TriggerKind) -> IconName {
    match kind {
        TriggerKind::Schedule => IconName::Calendar,
        TriggerKind::WatchedFolder => IconName::FolderOpen,
        TriggerKind::LocalWebhook => IconName::Globe,
        TriggerKind::LoginOrWake => IconName::Sun,
        TriggerKind::TerminalCommand => IconName::SquareTerminal,
    }
}

/// The time now, in milliseconds since the Unix epoch, as the daemon counts
/// it.
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// `element`, its presses kept from selecting text, as gpui-component's
/// buttons and inputs keep theirs.
///
/// A window selects text the way a web page does: a press no control claims
/// starts a selection, and moving the pointer carries it to the nearest
/// text, which is the Task's history. Chrome claims its presses, so a click
/// in the sidebar that moves a pixel, or a window move whose release the
/// compositor keeps, leaves the history alone.
pub(crate) fn no_text_selection<E: InteractiveElement>(element: E) -> E {
    element.on_mouse_down(MouseButton::Left, |_, _, cx| {
        GlobalState::suppress_text_selection(cx);
    })
}

#[cfg(test)]
mod tests {
    use gpui::base::{Root, TextSelection};
    use gpui::{
        AppContext as _, AssetSource as _, Context, Entity, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, TestAppContext, Window, div, point, px,
    };
    use gpui_component::text::{TextView, TextViewState};
    use gpui_component::v_flex;

    use super::{OUTPUTS_GLYPH, SIDEBAR_GLYPH, file_glyph, no_text_selection};
    use crate::model::files::FileKind;
    use crate::ui::assets::Assets;

    #[test]
    fn the_panel_toggles_have_icons_the_app_serves() {
        for glyph in [SIDEBAR_GLYPH, OUTPUTS_GLYPH] {
            let path = glyph.path();
            assert!(Assets.load(&path).is_ok_and(|svg| svg.is_some()), "{path}");
        }
    }

    #[test]
    fn every_kind_of_file_has_an_icon_the_app_serves() {
        for kind in [
            FileKind::Image,
            FileKind::Audio,
            FileKind::Video,
            FileKind::Pdf,
            FileKind::Document,
            FileKind::Spreadsheet,
            FileKind::Presentation,
            FileKind::Archive,
            FileKind::Code,
            FileKind::Data,
            FileKind::Font,
            FileKind::Text,
            FileKind::Other,
        ] {
            let path = file_glyph(kind).path();
            assert!(
                Assets.load(&path).is_ok_and(|svg| svg.is_some()),
                "{kind:?}: {path}"
            );
        }
    }

    /// A strip of chrome over a line of selectable text, as the Task's
    /// header sits over its history.
    struct Chrome {
        claims_presses: bool,
        history: Entity<TextViewState>,
    }

    impl Render for Chrome {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let strip = div().h(px(40.)).w_full();
            let strip = if self.claims_presses {
                no_text_selection(strip)
            } else {
                strip
            };
            v_flex().size_full().child(strip).child(
                div()
                    .h(px(40.))
                    .child(TextView::new(&self.history).selectable(true)),
            )
        }
    }

    /// Presses the strip, drags past the end of the text and lets go, then
    /// returns what the window has selected.
    fn drag_from_the_strip_into_the_text(claims_presses: bool, cx: &mut TestAppContext) -> String {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let history = cx.new(|cx| TextViewState::markdown("Hello from the history", cx));
            let view = cx.new(|_| Chrome {
                claims_presses,
                history,
            });
            Root::new(view, window, cx)
        });
        let draw = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        };
        cx.run_until_parked();
        draw(cx);
        cx.simulate_mouse_down(
            point(px(10.), px(10.)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        // Into the text, then past its end.
        let end = point(px(300.), px(60.));
        for to in [point(px(20.), px(60.)), end] {
            cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
            draw(cx);
        }
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
        draw(cx);
        cx.update(TextSelection::selected_text)
    }

    #[gpui::test]
    fn a_drag_from_unclaimed_space_selects_the_text_below(cx: &mut TestAppContext) {
        let selected = drag_from_the_strip_into_the_text(false, cx);
        assert!(selected.contains("Hello"), "selected {selected:?}");
    }

    #[gpui::test]
    fn a_drag_from_chrome_that_claims_its_presses_selects_nothing(cx: &mut TestAppContext) {
        assert_eq!(drag_from_the_strip_into_the_text(true, cx), "");
    }
}
