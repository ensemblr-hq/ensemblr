//! Small pieces the views share: the brand mark, the icon for each Trigger
//! and kind of file, the time now, and the shared parts from `ensemblr-ui`:
//! headings, muted text, the icon for each tool, a path's file name, and
//! chrome that keeps its presses from selecting text.

use std::path::Path;

pub(crate) use ensemblr_ui::parts::{
    attention_card, file_name, heading, keycap, muted, no_answer, no_text_selection,
};
use ensemblr_ui::state::Fill;
use gpui::assets::IconName as Lucide;
use gpui::{
    App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled as _, canvas, hsla, point, px,
};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::mark;
use crate::model::automations::TriggerKind;
use crate::model::files::FileKind;

/// Concierge's accent: the warm orange of the mark's amber disc.
pub(crate) fn brand(cx: &App) -> Hsla {
    ensemblr_ui::theme::accent(cx)
}

/// The brand's orange for text: [`brand`] in dark mode, and a darker burnt
/// orange in light mode, where the bright one is too faint to read.
pub(crate) fn brand_text(cx: &App) -> Hsla {
    ensemblr_ui::theme::accent_text(cx)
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
                (mark::SECOND_ALONE, brand(cx)),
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

/// How strong a card's accent edge is while it asks the user something: a
/// permission request or Claude's Questions.
pub(crate) const NEEDS_YOU_EDGE: f32 = 0.55;

/// The time now, as the daemon counts it (`crate::state::now_ms`), for the
/// schedule lines' "Next Run in…".
pub(crate) fn utc_now() -> chrono::DateTime<chrono::Utc> {
    let ms = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default()
}

/// How far gpui-component draws a focus ring outside its control: what a
/// scroll box that clips needs inside its edge to keep the ring whole.
pub(crate) const RING_ROOM: f32 = 3.;

/// `button` as a ghost in muted ink, for a quiet line such as the Task's
/// context under its composer: it reads as the line's text until the
/// pointer is on it.
pub(crate) fn quiet(button: Button, cx: &App) -> Button {
    let theme = cx.theme();
    button.custom(
        ButtonCustomVariant::new(cx)
            .foreground(theme.muted_foreground)
            .hover(Fill::Quiet.color(cx))
            .active(Fill::QuietPressed.color(cx)),
    )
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
    Icon::new(file_glyph_of(path))
}

/// The glyph of the file at `path`'s kind.
pub(crate) fn file_glyph_of(path: &Path) -> Lucide {
    file_glyph(FileKind::of(path))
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

/// The icon an Automation shows for what starts its Runs.
pub(crate) fn trigger_icon(kind: TriggerKind) -> Icon {
    match kind {
        TriggerKind::Schedule => Icon::new(IconName::Calendar),
        TriggerKind::WatchedFolder => Icon::new(Lucide::FolderSync),
        TriggerKind::LocalWebhook => Icon::new(Lucide::Webhook),
        TriggerKind::LoginOrWake => Icon::new(Lucide::Sunrise),
        TriggerKind::TerminalCommand => Icon::new(IconName::SquareTerminal),
    }
}

pub(crate) use crate::state::now_ms;

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    use super::{OUTPUTS_GLYPH, SIDEBAR_GLYPH, file_glyph};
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
}
