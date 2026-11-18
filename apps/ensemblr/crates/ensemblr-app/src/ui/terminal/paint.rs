//! Drawing a terminal's visible grid (plan §5.2): backgrounds merged per
//! run on whole device pixels, each run's text shaped at a fixed advance
//! per cell through GPUI's line layout cache (an unchanged row shapes
//! nothing new), the selection, the cursor, the input method's text and a
//! hovered link. Nothing outside the grid on screen is drawn.

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_core::terminal::{
    CellPx, CursorShape, DEFAULT_FONT, GridSize, Palette, Style, TermColor, TerminalFont, Underline,
};
use gpui::{
    App, Bounds, ContentMask, Font, FontStyle, FontWeight, Hitbox, HitboxBehavior, Hsla, Pixels,
    ShapedLine, SharedString, StrikethroughStyle, TextAlign, TextRun, UnderlineStyle, Window, fill,
    outline, point, px, size,
};

use super::palette::{hsla, resolve};
use crate::model::terminal::{Cells, Screen, grid_size};

/// The pane's padding around the grid: its left edge is the dock's.
pub(super) const PAD_X: f32 = crate::ui::dock::EDGE;
pub(super) const PAD_Y: f32 = 6.;

/// A faint run's alpha (the plan's two thirds).
const DIM: f32 = 0.66;

/// Where the grid sits and how big its cells are: what the mouse and the
/// input method map points with, kept from the last prepaint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Geometry {
    /// The grid's top left.
    pub(super) origin: gpui::Point<Pixels>,
    /// One cell.
    pub(super) cell: gpui::Size<Pixels>,
    /// The grid.
    pub(super) grid: GridSize,
}

impl Geometry {
    /// The cell size in whole pixels, for the daemon.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a cell is a few pixels, and a float cast saturates"
    )]
    pub(super) fn cell_px(&self) -> CellPx {
        let whole = |length: Pixels| length.as_f32().ceil() as u16;
        CellPx {
            width: whole(self.cell.width),
            height: whole(self.cell.height),
        }
    }

    /// The bounds of the cells `col..col + width` on `line`.
    pub(super) fn cells(&self, line: u16, col: u16, width: u16) -> Bounds<Pixels> {
        Bounds {
            origin: point(
                self.origin.x + self.cell.width * f32::from(col),
                self.origin.y + self.cell.height * f32::from(line),
            ),
            size: size(self.cell.width * f32::from(width), self.cell.height),
        }
    }
}

/// The font a terminal draws in.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Face {
    /// Regular.
    pub(super) font: Font,
    /// Its size.
    pub(super) size: Pixels,
}

/// `font` with a family the system has: one that isn't installed, or is
/// blank, is the bundled default, never GPUI's proportional fallback. Lists
/// the installed fonts, so call it once per font change, never per view.
pub(crate) fn resolve_font(font: &TerminalFont, text: &gpui::TextSystem) -> TerminalFont {
    let family = font.family.trim();
    // The bundled default needs no lookup: listing the fonts asks the system.
    let installed = family == DEFAULT_FONT
        || (!family.is_empty() && text.all_font_names().iter().any(|n| n == family));
    TerminalFont {
        family: if installed { family } else { DEFAULT_FONT }.to_owned(),
        ..font.clone()
    }
}

impl Face {
    /// `font`'s family at its size in points, as [`resolve_font`] left it: a blank
    /// one is the bundled default. Looks nothing up.
    pub(super) fn new(font: &TerminalFont) -> Self {
        let family = font.family.trim();
        let family = if family.is_empty() {
            DEFAULT_FONT
        } else {
            family
        };
        Self {
            font: gpui::font(SharedString::from(family.to_owned())),
            size: px(f32::from(font.size)),
        }
    }

    /// The cell `window`'s text system gives it: the font's advance wide,
    /// 1.32 of its size tall (the design language, §2.7).
    pub(super) fn cell(&self, window: &Window) -> gpui::Size<Pixels> {
        let text = window.text_system();
        let id = text.resolve_font(&self.font);
        let width = text.em_advance(id, self.size).unwrap_or(self.size * 0.6);
        size(width, (self.size * 1.32).ceil())
    }

    fn styled(&self, style: &Style) -> Font {
        let mut font = self.font.clone();
        if style.bold {
            font.weight = FontWeight::SEMIBOLD;
        }
        if style.italic {
            font.style = FontStyle::Italic;
        }
        font
    }
}

/// How a frame draws: the font, the colours, and the cursor and overlays.
#[derive(Debug, Clone)]
pub(super) struct Look {
    /// The font.
    pub(super) face: Face,
    /// The colours.
    pub(super) palette: Palette,
    /// The view has the keyboard: a solid cursor.
    pub(super) focused: bool,
    /// The user types into it: a script's pane draws no cursor.
    pub(super) cursor: bool,
    /// An input method's text, at the cursor.
    pub(super) marked: Option<String>,
    /// A link under the pointer with the link key held: `(line, start, end)`.
    pub(super) link: Option<(u16, u16, u16)>,
    /// The selection's colour.
    pub(super) selection: Option<Hsla>,
}

/// What prepaint hands paint.
pub(super) struct Prepared {
    geometry: Geometry,
    quads: Vec<(Bounds<Pixels>, Hsla)>,
    text: Vec<(gpui::Point<Pixels>, ShapedLine)>,
    cursor: Vec<gpui::PaintQuad>,
    hitbox: Hitbox,
    pointer: bool,
}

/// The grid `bounds` holds for `face`.
pub(super) fn geometry(bounds: Bounds<Pixels>, face: &Face, window: &Window) -> Geometry {
    let cell = face.cell(window);
    let grid = grid_size(
        bounds.size.width.as_f32() - 2. * PAD_X,
        bounds.size.height.as_f32() - 2. * PAD_Y,
        cell.width.as_f32(),
        cell.height.as_f32(),
    );
    Geometry {
        origin: point(bounds.origin.x + px(PAD_X), bounds.origin.y + px(PAD_Y)),
        cell,
        grid,
    }
}

/// Lays out `screen` in `geometry`, which it keeps in `shared` for the
/// mouse.
pub(super) fn prepare(
    bounds: Bounds<Pixels>,
    geometry: Geometry,
    screen: Option<&Screen>,
    look: &Look,
    window: &mut Window,
    shared: &Rc<Cell<Option<Geometry>>>,
) -> Prepared {
    shared.set(Some(geometry));
    let palette = &look.palette;
    let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
    let mut prepared = Prepared {
        geometry,
        quads: Vec::new(),
        text: Vec::new(),
        cursor: Vec::new(),
        hitbox,
        pointer: look.link.is_some(),
    };
    let Some(screen) = screen else {
        return prepared;
    };
    let rows = geometry.grid.rows.min(screen.size().rows);
    for (line, row) in (0..rows).zip(screen.lines()) {
        for cells in row
            .runs
            .iter()
            .filter(|cells| cells.col < geometry.grid.cols)
        {
            run(&mut prepared, line, cells, look, window);
        }
    }
    if let Some(color) = look.selection {
        for (line, start, end) in screen.selection_spans() {
            if line < rows {
                let bounds = snap(geometry.cells(line, start, end - start), window);
                prepared.quads.push((bounds, color));
            }
        }
    }
    if let Some((line, start, end)) = look.link {
        let span = geometry.cells(line, start, end.saturating_sub(start));
        let underline = Bounds {
            origin: point(span.origin.x, span.origin.y + span.size.height - px(2.)),
            size: size(span.size.width, px(1.)),
        };
        prepared.quads.push((underline, hsla(palette.fg, 1.)));
    }
    cursor(&mut prepared, screen, look, window);
    prepared
}

/// One run: its cells' ground, then its text.
fn run(prepared: &mut Prepared, line: u16, cells: &Cells, look: &Look, window: &mut Window) {
    let (geometry, palette) = (prepared.geometry, &look.palette);
    let bounds = geometry.cells(line, cells.col, cells.width);
    if cells.style.bg != TermColor::Default {
        let ground = hsla(resolve(cells.style.bg, palette.bg, palette), 1.);
        prepared.quads.push((snap(bounds, window), ground));
    }
    if cells.text.trim().is_empty() {
        return;
    }
    let alpha = if cells.style.dim { DIM } else { 1. };
    let color = hsla(resolve(cells.style.fg, palette.fg, palette), alpha);
    let advance = geometry.cell.width * if cells.wide { 2. } else { 1. };
    let shaped = shape(
        &cells.text,
        &cells.style,
        color,
        advance,
        &look.face,
        window,
    );
    prepared.text.push((bounds.origin, shaped));
}

/// `text` shaped in `style` at a fixed `advance` per glyph.
fn shape(
    text: &SharedString,
    style: &Style,
    color: Hsla,
    advance: Pixels,
    face: &Face,
    window: &Window,
) -> ShapedLine {
    let underline = (style.underline != Underline::None).then_some(UnderlineStyle {
        thickness: px(1.),
        color: Some(color),
        wavy: style.underline == Underline::Curly,
    });
    let strikethrough = style.strike.then_some(StrikethroughStyle {
        thickness: px(1.),
        color: Some(color),
    });
    let runs = [TextRun {
        len: text.len(),
        font: face.styled(style),
        color,
        background_color: None,
        underline,
        strikethrough,
    }];
    window
        .text_system()
        .shape_line(text.clone(), face.size, &runs, Some(advance))
}

/// The cursor: a block with the glyph under it in the ground's colour, a
/// bar, an underline, or an outline while the view hasn't the keyboard;
/// an input method's text at it.
fn cursor(prepared: &mut Prepared, screen: &Screen, look: &Look, window: &mut Window) {
    let Some(at) = screen.cursor().filter(|_| look.cursor) else {
        return;
    };
    let geometry = prepared.geometry;
    if at.line >= geometry.grid.rows || at.col >= geometry.grid.cols {
        return;
    }
    let color = hsla(look.palette.cursor, 1.);
    let width = if at.wide { 2 } else { 1 };
    let cell = geometry.cells(at.line, at.col, width);
    if let Some(marked) = look.marked.as_ref().filter(|marked| !marked.is_empty()) {
        let style = Style {
            underline: Underline::Single,
            ..Style::default()
        };
        let text = SharedString::from(marked.clone());
        let shaped = shape(
            &text,
            &style,
            color,
            geometry.cell.width,
            &look.face,
            window,
        );
        prepared.text.push((cell.origin, shaped));
        return;
    }
    let shape = if look.focused {
        at.shape
    } else {
        CursorShape::HollowBlock
    };
    let quad = match shape {
        CursorShape::Block => {
            prepared.cursor.push(fill(snap(cell, window), color));
            under_cursor(prepared, screen, (at.line, at.col), look, window);
            return;
        }
        CursorShape::HollowBlock => outline(snap(cell, window), color, gpui::BorderStyle::Solid),
        CursorShape::Beam => fill(
            Bounds {
                origin: cell.origin,
                size: size(px(2.), cell.size.height),
            },
            color,
        ),
        CursorShape::Underline => fill(
            Bounds {
                origin: point(cell.origin.x, cell.origin.y + cell.size.height - px(2.)),
                size: size(cell.size.width, px(2.)),
            },
            color,
        ),
    };
    prepared.cursor.push(quad);
}

/// The glyph a block cursor covers, again, in the ground's colour.
fn under_cursor(
    prepared: &mut Prepared,
    screen: &Screen,
    (line, col): (u16, u16),
    look: &Look,
    window: &mut Window,
) {
    let Some(cells) = screen.lines().get(usize::from(line)).and_then(|row| {
        row.runs
            .iter()
            .find(|cells| (cells.col..cells.col + cells.width).contains(&col))
    }) else {
        return;
    };
    let glyph = if cells.wide {
        Some(cells.text.to_string())
    } else {
        cells
            .text
            .chars()
            .nth(usize::from(col - cells.col))
            .map(String::from)
    };
    let Some(glyph) = glyph.filter(|glyph| !glyph.trim().is_empty()) else {
        return;
    };
    let geometry = prepared.geometry;
    let advance = geometry.cell.width * if cells.wide { 2. } else { 1. };
    let text = SharedString::from(glyph);
    let ground = hsla(look.palette.bg, 1.);
    let shaped = shape(&text, &cells.style, ground, advance, &look.face, window);
    let at = if cells.wide { cells.col } else { col };
    prepared
        .text
        .push((geometry.cells(line, at, 1).origin, shaped));
}

/// `bounds` with its edges on whole device pixels, so neighbouring
/// grounds meet with no seam.
fn snap(bounds: Bounds<Pixels>, window: &Window) -> Bounds<Pixels> {
    let scale = window.scale_factor();
    let edge = |value: Pixels| px((value.as_f32() * scale).round() / scale);
    let (left, top) = (edge(bounds.origin.x), edge(bounds.origin.y));
    let right = edge(bounds.origin.x + bounds.size.width);
    let bottom = edge(bounds.origin.y + bounds.size.height);
    Bounds {
        origin: point(left, top),
        size: size(right - left, bottom - top),
    }
}

/// Paints what [`prepare`] laid out, clipped to `bounds`.
pub(super) fn paint(
    bounds: Bounds<Pixels>,
    prepared: Prepared,
    line_height: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    if prepared.pointer {
        window.set_cursor_style(gpui::CursorStyle::PointingHand, &prepared.hitbox);
    } else {
        window.set_cursor_style(gpui::CursorStyle::IBeam, &prepared.hitbox);
    }
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for (bounds, color) in prepared.quads {
            window.paint_quad(fill(bounds, color));
        }
        for quad in prepared.cursor {
            window.paint_quad(quad);
        }
        for (origin, line) in prepared.text {
            if let Err(error) = line.paint(origin, line_height, TextAlign::Left, None, window, cx) {
                tracing::debug!(%error, "a terminal row didn't paint");
            }
        }
    });
}
