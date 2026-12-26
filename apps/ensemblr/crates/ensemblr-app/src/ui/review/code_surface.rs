//! The code surface (plan §3.2; DL §2.4): one component that shows a
//! diff, a conflict or a file, read-only. Its rows are a GPUI `list` with
//! a uniform height hint, so only the rows on screen are built and the
//! scrollbar, on the pane's right edge with the rows' text kept clear of
//! it, is right from the first frame; threads, the composer and
//! wrapped pieces replace the hint once measured. The gutter stays put
//! while the text scrolls sideways, each split column on its own; split pairs
//! old and new from 900 px; wrap cuts by columns; File mode is the whole
//! file. A Markdown file shows its preview unless Source is on; a picture
//! file shows its picture, which zooms and pans ([`picture`]), an SVG's
//! text with Source on, and a binary picture's diff the worktree's picture.
//!
//! Phase 8's tab strip hosts one for each preview tab
//! ([`CodeSurface::new`]); the snapshots build one from a fixture document.

pub(crate) mod header;
mod picture;
mod row;
mod runs;
mod thread;

use ensemblr_core::review::anchor::Side;
use ensemblr_lang::Msg;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Font,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Point, Render, ScrollDelta, ScrollEvent, ScrollHandle, Styled as _,
    Subscription, Window, canvas, div, list, px, relative,
};
use gpui_component::ActiveTheme as _;
use gpui_component::{Icon, IconName, h_flex, v_flex};

use super::{markdown_preview, menus, parts};
use crate::command::review::{CODE_SURFACE_CONTEXT, ReviewCommand};
use crate::model::review::diff_rows::DiffRow;
use crate::model::review::text::MAX_COLUMNS;
use crate::state::review::code_doc::{COMPOSER_LINE, CodeDoc, Content};
use crate::state::review::{Prefs, Preview, ReviewState, ThreadRef};
use crate::strings::review::surface as words;
use crate::ui::fixed_top::FixedTop;
use crate::ui::sidebar::menu::OpenMenu;
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::scrollbars::{self, GUTTER};
use row::{NUMBER, PAD, Paint, SIGN};

/// The code surface.
pub(crate) struct CodeSurface {
    review: Entity<ReviewState>,
    doc: Entity<CodeDoc>,
    menu: Option<OpenMenu>,
    /// The most lines the comment composer grows to, from the window.
    grow: GrowCap,
    /// The body's left edge in the window, measured each frame: which
    /// split column the wheel is over.
    left: std::rc::Rc<std::cell::Cell<f32>>,
    /// Where a Markdown preview is scrolled to.
    markdown: ScrollHandle,
    /// A picture file's zoom.
    picture: picture::Viewer,
    /// The header and the notices under it.
    top: FixedTop,
    _subscriptions: Vec<Subscription>,
}

impl CodeSurface {
    /// The surface for `preview`, read through `review`.
    pub(crate) fn new(
        review: Entity<ReviewState>,
        preview: Preview,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let doc = cx.new(|cx| CodeDoc::new(review.clone(), preview, cx));
        Self::showing(review, doc, cx)
    }

    /// The surface showing `doc`.
    ///
    /// The ask for a scrolled range's words waits in the scroll handler, not in
    /// the document, so the wheel leaves it be; a newer scroll drops the last
    /// one before it asks.
    pub(crate) fn showing(
        review: Entity<ReviewState>,
        doc: Entity<CodeDoc>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.observe(&doc, |_, _, cx| cx.notify()),
            cx.observe(&review, |_, _, cx| cx.notify()),
        ];
        let weak = doc.downgrade();
        let mut words: Option<gpui::Task<()>> = None;
        doc.read(cx).list().set_scroll_handler(move |event, _, cx| {
            if let Some(doc) = weak.upgrade()
                && let Some(task) = CodeDoc::scrolled(&doc, event.visible_range.clone(), cx)
            {
                let _dropped = words.replace(task);
            }
        });
        review.update(cx, |review, _| review.set_active(&doc));
        Self {
            review,
            doc,
            menu: None,
            grow: GrowCap::new(1),
            left: std::rc::Rc::default(),
            markdown: ScrollHandle::new(),
            picture: picture::Viewer::default(),
            top: FixedTop::default(),
            _subscriptions: subscriptions,
        }
    }

    /// How far down the surface's fixed top reaches: its header and the
    /// notices under it, once drawn. A toast floats below it.
    pub(crate) fn top_height(&self) -> Option<f32> {
        self.top.height()
    }

    /// Its document.
    #[cfg(any(test, feature = "bench"))]
    pub(crate) const fn doc(&self) -> &Entity<CodeDoc> {
        &self.doc
    }

    /// Opens the composer on `at`.
    pub(crate) fn comment_at(
        &mut self,
        at: Option<(Side, u32)>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.review
            .update(cx, |review, _| review.set_active(&self.doc));
        self.doc
            .update(cx, |doc, cx| doc.start_comment(at, window, cx));
    }

    /// Closes the composer.
    pub(crate) fn cancel_comment(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.doc
            .update(cx, |doc, cx| doc.cancel_comment(window, cx));
    }

    /// Posts the comment.
    pub(crate) fn submit_comment(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.doc
            .update(cx, |doc, cx| doc.submit_comment(window, cx));
    }

    /// Opens `thread`'s menu at `at`.
    pub(crate) fn open_thread_menu(
        &mut self,
        thread: ThreadRef,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let review = self.review.clone();
        review.update(cx, |review, _| review.set_thread(thread.clone()));
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |menu, window, cx| menus::thread(menu, &review, thread, window, cx),
            close_menu,
        ));
        cx.notify();
    }

    /// Opens row `row`'s menu: comment on its line, copy it, copy its hunk.
    fn open_row_menu(
        &mut self,
        row: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let doc = self.doc.read(cx);
        let (line, hunk, place) = (doc.line_text(row), doc.hunk_text(row), doc.line_of(row));
        let surface = cx.entity().downgrade();
        self.menu = Some(OpenMenu::open(
            at,
            window,
            cx,
            move |menu, window, cx| {
                let surface = surface.clone();
                let add = crate::command::CommandId::Review(ReviewCommand::AddComment);
                Menu::new()
                    .row(
                        Row::new(words::COMMENT_HERE)
                            .icon(Icon::default().path("icons/message-square.svg"))
                            .shortcut(crate::command::action(add))
                            .disabled(place.is_none())
                            .on_click(move |_, window, cx| {
                                let _gone = surface.update(cx, |surface, cx| {
                                    surface.comment_at(place, window, cx);
                                });
                            }),
                    )
                    .separator()
                    .row(
                        Row::new(words::COPY_LINE)
                            .icon(IconName::Copy)
                            .disabled(line.is_none())
                            .on_click({
                                let line = line.clone();
                                move |_, window, cx| copy(line.clone(), window, cx)
                            }),
                    )
                    .row(
                        Row::new(words::COPY_HUNK)
                            .disabled(hunk.is_none())
                            .on_click({
                                let hunk = hunk.clone();
                                move |_, window, cx| copy(hunk.clone(), window, cx)
                            }),
                    )
                    .build(menu, window, cx)
            },
            close_menu,
        ));
        cx.notify();
    }

    /// Keys the rows answer while the surface has the keyboard: ↑ and ↓
    /// move the row the keyboard is on.
    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<'_, Self>) {
        if parts::menu_key(&event.keystroke) {
            // The row menu (Copy Line, Copy Hunk) from the keyboard, at the
            // cursor's row, with the Board's chord (ADR 0116).
            let doc = self.doc.read(cx);
            let row = doc.cursor();
            let at = doc
                .rows()
                .get(row)
                .filter(|shown| has_line_menu(shown))
                .and_then(|_| doc.list().bounds_for_item(row));
            if let Some(bounds) = at {
                self.open_row_menu(row, bounds.bottom_left(), window, cx);
                cx.stop_propagation();
            }
            return;
        }
        let step: isize = match event.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            "pageup" => -20,
            "pagedown" => 20,
            _ => return,
        };
        self.doc.update(cx, |doc, cx| {
            let row = doc.cursor().saturating_add_signed(step);
            doc.set_cursor(row, cx);
        });
        cx.stop_propagation();
    }

    /// Where threads and the composer line up in `doc`'s rows.
    fn under(doc: &CodeDoc, split: bool) -> Under {
        let unified = if doc.content_is_diff() {
            2. * NUMBER + SIGN + PAD
        } else {
            NUMBER + PAD
        };
        Under {
            split: split && doc.content_is_diff() && doc.can_split(),
            unified,
        }
    }

    /// The rows' list, across the whole pane, and its scrollbar on the
    /// right edge, on the code theme's surface: only a text file or a diff
    /// draws on it, never a picture or a Markdown preview. Each row keeps
    /// its text [`GUTTER`] clear of that edge while its tint runs under
    /// the bar, so no bare strip shows beside the rows.
    fn rows(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let state = self.doc.read(cx).list().clone();
        let ground = ensemblr_ui::theme::code_surface(cx)
            .map_or(cx.theme().background, |(background, _)| background);
        div()
            .relative()
            .size_full()
            .bg(ground)
            .child(div().absolute().inset_0().child(self.row_list(window, cx)))
            .child(scrollbars::pane_edge(&state))
            .into_any_element()
    }

    /// The rows, built only while on screen.
    fn row_list(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let (surface, doc, review) = (cx.entity(), self.doc.clone(), self.review.clone());
        let mono = cx.theme().mono_font_family.clone();
        let code = ensemblr_ui::theme::code_surface(cx);
        let surface_bg = code.map_or(cx.theme().background, |(background, _)| background);
        let ink = code.map(|(_, foreground)| foreground);
        let features = ensemblr_ui::theme::code_features();
        let number_ink = ensemblr_ui::highlight::readable(cx.theme().muted_foreground, surface_bg);
        let focused = self.doc.read(cx).focus().is_focused(window);
        list(self.doc.read(cx).list().clone(), move |index, _, cx| {
            let cx: &App = cx;
            let state = doc.read(cx);
            let Some(row) = state.rows().get(index).cloned() else {
                return gpui::Empty.into_any_element();
            };
            let paint = Paint {
                doc: state,
                prefs: review.read(cx).prefs(),
                colors: super::palette::colors(cx),
                mono: mono.clone(),
                ground: surface_bg,
                ink,
                features: features.clone(),
                number_ink,
            };
            let under = Self::under(state, paint.prefs.split);
            let cursor = focused && state.cursor() == index;
            let element = match &row {
                DiffRow::Line { old, new, piece } => {
                    row::unified(&paint, &surface, *old, *new, piece, cx)
                }
                DiffRow::Split { left, right } => {
                    row::split(&paint, &surface, left.as_ref(), right.as_ref(), cx)
                }
                DiffRow::Gap { key, old, .. } => row::gap(&doc, *key, old, cx),
                DiffRow::Thread(note) => thread::thread(&surface, &review, *note, under, cx),
                DiffRow::Composer { .. } => match state.composer() {
                    Some(composer) => thread::composer(&surface, composer, under, cx),
                    None => gpui::Empty.into_any_element(),
                },
            };
            let pressed = surface.clone();
            let clicked = doc.clone();
            let ring = ring(cx);
            let code = has_line_menu(&row);
            div()
                .w_full()
                .when(cursor, |row| row.shadow(vec![ring]))
                .child(element)
                .when(code, |row| {
                    // The keyboard goes to the row clicked, not where it was.
                    row.on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        clicked.update(cx, |doc, cx| doc.set_cursor(index, cx));
                    })
                    .on_mouse_down(
                        MouseButton::Right,
                        move |event: &MouseDownEvent, window, cx| {
                            let at = event.position;
                            pressed.update(cx, |surface, cx| {
                                surface.open_row_menu(index, at, window, cx);
                            });
                        },
                    )
                })
                .into_any_element()
        })
        .size_full()
        .into_any_element()
    }

    /// Measures the surface: its rows' width, the body less the
    /// scrollbar's [`GUTTER`], and the columns a side holds, for split and
    /// wrap.
    fn measure(&self, cx: &Context<'_, Self>) -> AnyElement {
        let doc = self.doc.downgrade();
        let mono = cx.theme().mono_font_family.clone();
        let left = self.left.clone();
        canvas(
            move |bounds, window, cx| {
                left.set(bounds.origin.x.as_f32());
                let font = Font {
                    family: mono,
                    ..Font::default()
                };
                let id = window.text_system().resolve_font(&font);
                let advance = window
                    .text_system()
                    .advance(id, px(13.), 'm')
                    .map_or(8., |size| size.width.as_f32())
                    .max(1.);
                let width = bounds.size.width.as_f32();
                let columns = |text: f32| {
                    let fits = ((text - PAD) / advance).floor().max(1.);
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "a column count, floored and at least one"
                    )]
                    let fits = fits.min(f32::from(u16::MAX)) as u32;
                    fits.min(MAX_COLUMNS)
                };
                let unified = columns(width - 2. * NUMBER - SIGN);
                let split = columns((width - 1.) / 2. - NUMBER - SIGN);
                // Updated only when it changed: gpui-fast draws every view
                // that read the doc again after it is updated.
                if let Some(doc) = doc.upgrade()
                    && doc
                        .read(cx)
                        .geometry_differs(width, advance, (unified, split))
                {
                    doc.update(cx, |doc, cx| {
                        doc.set_geometry(width, advance, (unified, split), cx);
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right(px(GUTTER))
        .into_any_element()
    }

    /// The body under the header.
    fn body(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let doc = self.doc.read(cx);
        let prefs = self.review.read(cx).prefs();
        match doc.content() {
            Content::Loading => return parts::quiet(words::LOADING, cx).pt_3().into_any_element(),
            Content::Failed(why) => return parts::quiet(why.clone(), cx).pt_3().into_any_element(),
            _ => {}
        }
        if let Some(path) = doc
            .shown_picture(prefs.source)
            .map(std::path::Path::to_path_buf)
        {
            return picture::picture(&self.picture, &path, cx);
        }
        if doc.renders_markdown(prefs.source) {
            return markdown_preview::preview(&self.review, doc, &self.markdown, cx);
        }
        if doc.rows().is_empty() {
            return match no_rows(doc.content(), doc.picture_unfetched()) {
                Some(why) => parts::quiet(why, cx).pt_3().into_any_element(),
                None => div().into_any_element(),
            };
        }
        self.rows(window, cx)
    }
}

/// What a body with no rows says of `content`, `unfetched` when its picture
/// couldn't be brought here; `None` for a binary file, which the notice
/// under the header names already.
pub(super) fn no_rows(content: &Content, unfetched: bool) -> Option<Msg> {
    let (binary, otherwise) = match content {
        Content::Diff { old, new, .. } => (old.meta.binary || new.meta.binary, words::NO_DIFF),
        Content::File { answer, .. } => (answer.text.is_none(), words::EMPTY_FILE),
        Content::Loading | Content::Failed(_) => return None,
    };
    if unfetched {
        Some(words::PICTURE_UNFETCHED)
    } else {
        (!binary).then_some(otherwise)
    }
}

/// How wide one side's text area is.
fn text_area(doc: &CodeDoc, split: bool) -> f32 {
    if split {
        (doc.width() - 1.) / 2. - NUMBER - SIGN - PAD
    } else {
        doc.width() - CodeSurface::under(doc, false).unified
    }
}

/// The ring on the row the keyboard is on: inside it, so neighbours can't
/// clip it (DL §4.2).
fn ring(cx: &App) -> gpui::BoxShadow {
    gpui::BoxShadow {
        color: cx.theme().ring,
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(2.),
        inset: true,
    }
}

/// Copies `text`, when there is any, and says so.
fn copy(text: Option<String>, window: &mut Window, cx: &mut App) {
    if let Some(text) = text {
        crate::state::toast::copy(window.window_handle(), text, cx);
    }
}

/// Forgets a closed menu.
fn close_menu(surface: &mut CodeSurface, cx: &mut Context<'_, CodeSurface>) {
    surface.menu = None;
    cx.notify();
}

impl Focusable for CodeSurface {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.doc.read(cx).focus().clone()
    }
}

/// Where a thread or the composer sits: under its line's text column,
/// and in split view under its own side's half.
#[derive(Clone, Copy)]
pub(super) struct Under {
    split: bool,
    /// The text column's indent in a unified row.
    unified: f32,
}

impl Under {
    /// `card`, about a line on `side`, in its frame. In split view the
    /// other half takes the tint of a side with no line, so the band
    /// across from a card never reads as missing lines. The card keeps
    /// clear of the scrollbar's [`GUTTER`]; a filler on the right runs on
    /// under it, as the split rows' tints do.
    pub(super) fn frame(self, side: Side, card: impl IntoElement, cx: &App) -> gpui::Div {
        let edge = if self.split && side == Side::Old {
            row::empty_side(cx)
        } else {
            div()
        };
        h_flex()
            .w_full()
            .items_stretch()
            .child(self.halves(side, card, cx).flex_1().min_w_0())
            .child(edge.w(px(GUTTER)).flex_none())
    }

    /// The frame left of the scrollbar's strip.
    fn halves(self, side: Side, card: impl IntoElement, cx: &App) -> gpui::Div {
        if !self.split {
            return div().pr_3().py_1().pl(px(self.unified)).child(card);
        }
        let half = div()
            .w(relative(0.5))
            .pr_3()
            .py_1()
            .pl(px(NUMBER + SIGN + PAD))
            .child(card);
        let filler = row::empty_side(cx).w(relative(0.5));
        let rule = div().w(px(1.)).flex_none().bg(cx.theme().border);
        match side {
            Side::Old => h_flex()
                .items_stretch()
                .child(half)
                .child(rule)
                .child(filler),
            Side::New => h_flex()
                .items_stretch()
                .child(filler)
                .child(rule)
                .child(half),
        }
    }
}

impl Render for CodeSurface {
    /// Draws the document in `window`, taking the keyboard after a changed-file step.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if let Some(input) = self.doc.read(cx).composer().map(|c| c.input.clone()) {
            self.grow.fit(&input, COMPOSER_LINE, window, cx);
        }
        let focus = self.doc.read(cx).focus().clone();
        if self
            .review
            .read(cx)
            .wants_diff_focus(self.doc.read(cx).preview())
        {
            self.review
                .update(cx, |review, _| review.clear_diff_focus());
            window.focus(&focus, cx);
        }
        let doc = self.doc.read(cx);
        let header = header::header(doc, &self.review, window, cx);
        let notices = header::notices(doc, &self.review, cx);
        let (review, active) = (self.review.clone(), self.doc.clone());
        let (scrolled, scroll_review) = (self.doc.clone(), self.review.clone());
        let left = self.left.clone();
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .key_context(CODE_SURFACE_CONTEXT)
            .probe("code-surface")
            .track_focus(&focus)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus, cx);
                review.update(cx, |review, _| review.set_active(&active));
            })
            .on_key_down(cx.listener(Self::key))
            .on_scroll(move |event: &ScrollEvent, _, cx| {
                let pointer = event.position.x.as_f32() - left.get();
                let delta = sideways_delta(event);
                if delta.abs() > f32::EPSILON {
                    let prefs = scroll_review.read(cx).prefs();
                    scrolled.update(cx, |doc, cx| {
                        scroll_sideways(doc, prefs, pointer, delta, cx);
                    });
                }
            })
            .child(
                self.top
                    .measure(v_flex().child(header).children(notices), cx),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.body(window, cx))
                    .child(self.measure(cx)),
            )
            .children(self.menu.as_ref().map(OpenMenu::render))
    }
}

/// How far a wheel `event` scrolls the code sideways: its sideways part,
/// else, with Shift held, its vertical part.
fn sideways_delta(event: &ScrollEvent) -> f32 {
    let (x, y) = match event.delta {
        ScrollDelta::Pixels(delta) => (delta.x.as_f32(), delta.y.as_f32()),
        ScrollDelta::Lines(lines) => (lines.x * 20., lines.y * 20.),
    };
    if x.abs() > f32::EPSILON {
        x
    } else if event.modifiers.shift {
        y
    } else {
        0.
    }
}

/// Scrolls `doc`'s text sideways by `delta` unless it wraps; a split diff
/// scrolls the column under `pointer`.
fn scroll_sideways(
    doc: &mut CodeDoc,
    prefs: Prefs,
    pointer: f32,
    delta: f32,
    cx: &mut Context<'_, CodeDoc>,
) {
    if prefs.wrap {
        return;
    }
    let split = prefs.split && doc.can_split();
    let side = if split && pointer > doc.width() / 2. {
        Side::New
    } else {
        Side::Old
    };
    let area = text_area(doc, split);
    let widest = doc.widest_px(side, split) + row::RIGHT_GUTTER;
    let slot = crate::state::review::code_doc::scroll_slot(side, split);
    doc.scroll_x(slot, delta, widest, area, cx);
}

/// Whether a right click on `row` opens the line menu: a thread has its own
/// menu and the composer its text's, so the line menu is the code's alone.
fn has_line_menu(row: &DiffRow) -> bool {
    !matches!(row, DiffRow::Thread(_) | DiffRow::Composer { .. })
}

#[cfg(test)]
mod menu_tests {
    use ensemblr_core::review::anchor::Side;

    use super::{DiffRow, has_line_menu};

    #[test]
    fn a_right_click_on_a_thread_or_the_composer_never_opens_the_line_menu() {
        let composer = DiffRow::Composer {
            side: Side::New,
            line: Some(3),
        };
        let gap = DiffRow::Gap {
            old: 0..4,
            new: 0..4,
            key: 0,
        };
        assert!(!has_line_menu(&composer));
        assert!(has_line_menu(&gap));
    }
}
