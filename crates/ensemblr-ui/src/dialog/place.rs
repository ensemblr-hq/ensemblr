//! Where a dialog sits: centred in the window, top to bottom.
//!
//! gpui-component takes a dialog's top as a fixed offset and lays out its
//! height itself, so a dialog can't be centred before it is drawn. Each
//! open dialog has a [`Spot`]: zero-height marks at the end of its body and
//! in its footer record how far down it reaches as it is laid out, and the
//! next frame sets its top from that height. The first frame guesses, but
//! draws the dialog still transparent as its fade begins, so the guess
//! never shows; a changed height asks for one more frame. The marks measure
//! the dialog where it rests, which holds only while it never slides, and
//! the same height wherever it rests only while its top is on the device's
//! pixel grid, where layout snaps what the marks see.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{
    App, Bounds, Div, ParentElement as _, Pixels, Styled as _, Window, WindowId, canvas, div,
    point, px, size,
};

/// Room a dialog keeps from the window's top and bottom, at least: half of
/// the 96 px a dialog leaves the window.
pub const EDGE: f32 = 48.;

/// The room under the last mark of a dialog whose footer isn't marked (an
/// alert's own buttons): the gap above the footer, a button's height and
/// the dialog's bottom inset.
pub(super) const UNMARKED_FOOT: f32 = super::PADDING + 30. + super::PADDING;

/// How far a measured height may move before the dialog moves with it, so
/// rounding never keeps it redrawing.
const SETTLED: f32 = 0.5;

/// One open dialog's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Spot(u64);

/// What a [`Spot`] has measured.
#[derive(Debug, Clone, Copy, Default)]
struct Measure {
    /// The top it was given last frame, from the window's top.
    top: Option<Pixels>,
    /// The bottom of its body's last mark.
    body: Option<Pixels>,
    /// The bottom of its footer, when the footer is marked.
    footer: Option<Pixels>,
    /// Its bottom inset under the lowest mark.
    foot: Pixels,
    /// Its width and left edge, as it was given them last frame.
    across: Option<(Pixels, Pixels)>,
    /// It keeps a top of its own (a search, whose results change its
    /// height), so it is neither centred nor shadowed here.
    fixed: bool,
}

thread_local! {
    static NEXT: Cell<u64> = const { Cell::new(0) };
    static MEASURES: RefCell<HashMap<Spot, Measure>> = RefCell::new(HashMap::new());
    /// The dialog being built now, for [`footer_mark`] to find.
    static BUILDING: Cell<Option<Spot>> = const { Cell::new(None) };
    /// Where each window's newest measured dialog is, for its shadow.
    static SHOWN: RefCell<HashMap<WindowId, Shown>> = RefCell::new(HashMap::new());
}

/// The box a window's shadow follows, and the dialog that owns it.
#[derive(Debug, Clone, Copy)]
struct Shown {
    /// The newest dialog that measured itself: an older one stacked under
    /// it never takes the box back, so two dialogs can't redraw each other
    /// every frame.
    spot: Spot,
    bounds: Bounds<Pixels>,
    /// Its dialog drew since the frame began; a box nobody confirms for a
    /// whole frame belongs to a dialog that closed.
    confirmed: bool,
}

/// Records `bounds` as `spot`'s box in `id`, unless a newer dialog owns the
/// box; true when the box moved.
fn claim(id: WindowId, spot: Spot, bounds: Bounds<Pixels>) -> bool {
    SHOWN.with_borrow_mut(|all| match all.get(&id) {
        Some(shown) if shown.spot > spot => false,
        before => {
            let moved = before.is_none_or(|shown| shown.bounds != bounds);
            all.insert(
                id,
                Shown {
                    spot,
                    bounds,
                    confirmed: true,
                },
            );
            moved
        }
    })
}

impl Spot {
    /// A new dialog's spot, its bottom inset `foot` under its lowest mark.
    pub(super) fn new(foot: f32) -> Self {
        let spot = Self(NEXT.get());
        NEXT.set(spot.0 + 1);
        MEASURES.with_borrow_mut(|all| {
            all.insert(
                spot,
                Measure {
                    foot: px(foot),
                    ..Measure::default()
                },
            )
        });
        spot
    }

    /// The spot [`Self::new`] made last.
    pub(super) fn newest() -> Self {
        Self(NEXT.get().saturating_sub(1))
    }

    /// Runs `build` with this spot as the one a footer marks.
    pub(super) fn building<T>(self, build: impl FnOnce() -> T) -> T {
        let outer = BUILDING.replace(Some(self));
        let result = build();
        BUILDING.set(outer);
        result
    }

    /// Sets the bottom inset under the lowest mark, for a dialog that runs
    /// a list to its foot.
    pub(super) fn set_foot(self, foot: f32) {
        update(self, |measure| measure.foot = px(foot));
    }

    /// Keeps the top the dialog sets itself: a search's field stays put as
    /// its results grow and shrink.
    pub(super) fn set_fixed(self) {
        update(self, |measure| measure.fixed = true);
    }

    /// The top this dialog, `width` wide, takes in `window`: centred on its
    /// last measured height, a tenth down before it has one, and on the
    /// window's pixel grid either way.
    pub(super) fn top(self, width: Pixels, window: &Window) -> Pixels {
        let room = room(window);
        let top = MEASURES
            .with_borrow(|all| all.get(&self).and_then(height))
            .map_or(room / 10., |height| centred(room, height));
        let top = on_pixel_grid(top, window.scale_factor());
        let paddings = gpui_component::window_paddings(window);
        let inside = window.viewport_size().width - paddings.left - paddings.right;
        let left = paddings.left + (inside - width) / 2.;
        update(self, |measure| {
            measure.top = Some(top + paddings.top);
            measure.across = Some((width, left));
        });
        // The shadow follows the new top at once, not a frame later.
        let shown =
            MEASURES.with_borrow(|all| all.get(&self).filter(|m| !m.fixed).and_then(laid_box));
        if let Some(shown) = shown {
            claim(window.window_handle().window_id(), self, shown);
        }
        top
    }

    /// Where gpui-component puts a dialog given no top: a tenth down.
    #[expect(
        clippy::unused_self,
        reason = "asked of the dialog's spot, as its top is"
    )]
    pub(super) fn default_top(self, window: &Window) -> Pixels {
        room(window) / 10.
    }

    /// The mark at the end of the body.
    pub(super) fn body_mark(self) -> Div {
        mark(self, |measure, bottom| measure.body = Some(bottom))
    }

    /// The mark in the footer.
    pub(super) fn footer_mark(self) -> Div {
        mark(self, |measure, bottom| measure.footer = Some(bottom))
    }
}

/// Forgets what `spot` measured: its dialog is gone.
pub(super) fn forget(spot: Spot) {
    let _torn_down = MEASURES.try_with(|all| all.borrow_mut().remove(&spot));
}

/// The mark in a footer, when one is being built; nothing otherwise.
pub(super) fn footer_mark() -> Option<Div> {
    BUILDING.get().map(Spot::footer_mark)
}

/// The spot being built, for a dialog that sets its own foot.
pub(super) fn building() -> Option<Spot> {
    BUILDING.get()
}

/// A zero-height mark recording its bottom into `spot` with `set`, and
/// asking for another frame when the dialog's height changed.
fn mark(spot: Spot, set: fn(&mut Measure, Pixels)) -> Div {
    // Laid over its parent's bottom edge, so it takes no room in a row.
    div()
        .absolute()
        .left_0()
        .bottom_0()
        .w_full()
        .h(px(0.))
        .child(
            canvas(
                move |bounds, window, _: &mut App| {
                    let id = window.window_handle().window_id();
                    if MEASURES.with_borrow(|all| all.get(&spot).is_some_and(|m| m.fixed)) {
                        // A search keeps no shadow of its own, and drops the
                        // box only when it owns it: a dialog under it keeps
                        // its own.
                        SHOWN.with_borrow_mut(|all| {
                            if all.get(&id).is_some_and(|shown| shown.spot == spot) {
                                all.remove(&id);
                            }
                        });
                        return;
                    }
                    let before = MEASURES.with_borrow(|all| all.get(&spot).and_then(height));
                    update(spot, |measure| set(measure, bounds.bottom()));
                    let after = MEASURES.with_borrow(|all| all.get(&spot).and_then(height));
                    let moved = match (before, after) {
                        (Some(before), Some(after)) => (before - after).abs() > px(SETTLED),
                        (None, Some(_)) => true,
                        _ => false,
                    };
                    if moved {
                        window.refresh();
                    }
                    let shown = MEASURES.with_borrow(|all| all.get(&spot).and_then(laid_box));
                    if let Some(shown) = shown {
                        // The frame lays the shadow before the dialog draws,
                        // from the box it last saw: a box that moved needs
                        // one more frame for its shadow to follow.
                        if claim(id, spot, shown) {
                            window.refresh();
                        }
                    }
                },
                |_, (), _, _| {},
            )
            .size_full(),
        )
}

/// The box the dialog of `measure` takes in the window.
fn laid_box(measure: &Measure) -> Option<Bounds<Pixels>> {
    let (width, left) = measure.across?;
    let top = measure.top?;
    Some(Bounds::new(point(left, top), size(width, height(measure)?)))
}

/// Forgets `window`'s last dialog box, as another dialog opens, so its
/// shadow never shows under the new one.
pub(super) fn clear_shown(window: &Window) {
    let id = window.window_handle().window_id();
    SHOWN.with_borrow_mut(|all| all.remove(&id));
}

/// Where `window`'s open dialog was last laid out, for a shadow under it.
pub(super) fn shown(window: &Window) -> Option<Bounds<Pixels>> {
    let id = window.window_handle().window_id();
    SHOWN.with_borrow(|all| all.get(&id).map(|shown| shown.bounds))
}

/// Starts a frame of `window` with a dialog open, before its dialogs draw:
/// a box its dialog didn't confirm through the whole last frame belonged
/// to one that closed, so it goes, and the dialog under it takes the box
/// on this frame. Returns where the shadow goes this frame.
pub(super) fn begin_frame(window: &mut Window) -> Option<Bounds<Pixels>> {
    let id = window.window_handle().window_id();
    let (shown, stale) = SHOWN.with_borrow_mut(|all| match all.get_mut(&id) {
        Some(shown) if shown.confirmed => {
            shown.confirmed = false;
            (Some(shown.bounds), false)
        }
        Some(_) => {
            all.remove(&id);
            (None, true)
        }
        None => (None, false),
    });
    if stale {
        window.refresh();
    }
    shown
}

/// The dialog's height from what it measured: from its top to its lowest
/// mark, and its inset under that; with no marked footer, an alert's.
fn height(measure: &Measure) -> Option<Pixels> {
    let top = measure.top?;
    let lowest = match (measure.body, measure.footer) {
        (_, Some(footer)) => measure.body.map_or(footer, |body| body.max(footer)) + measure.foot,
        (Some(body), None) if measure.foot > px(0.) => body + measure.foot,
        (Some(body), None) => body,
        (None, None) => return None,
    };
    Some((lowest - top).max(px(0.)))
}

/// `top` on the device's pixel grid at `scale`. Layout snaps what it draws
/// to that grid, so a dialog placed between two pixels measured a pixel
/// taller or shorter by turns, and re-centred itself on every redraw.
fn on_pixel_grid(top: Pixels, scale: f32) -> Pixels {
    px((f32::from(top) * scale).round() / scale)
}

/// The top that centres `height` in `room`, at least [`EDGE`] down; a
/// dialog taller than the room keeps [`EDGE`] and gpui-component clamps it.
fn centred(room: Pixels, height: Pixels) -> Pixels {
    ((room - height) / 2.).max(px(EDGE))
}

/// The window's height inside its frame, as gpui-component lays dialogs
/// out in it.
fn room(window: &Window) -> Pixels {
    let paddings = gpui_component::window_paddings(window);
    window.viewport_size().height - paddings.top - paddings.bottom
}

fn update(spot: Spot, change: impl FnOnce(&mut Measure)) {
    MEASURES.with_borrow_mut(|all| {
        if let Some(measure) = all.get_mut(&spot) {
            change(measure);
        }
    });
}

#[cfg(test)]
mod tests {
    use gpui::px;

    use super::{EDGE, Measure, centred, height, on_pixel_grid};

    #[test]
    fn a_dialog_is_centred_in_the_room_it_has() {
        assert_eq!(centred(px(900.), px(200.)), px(350.));
        assert_eq!(centred(px(600.), px(580.)), px(EDGE));
    }

    #[test]
    fn a_dialog_top_lands_on_a_device_pixel() {
        assert_eq!(on_pixel_grid(px(487.25), 2.), px(487.5));
        assert_eq!(on_pixel_grid(px(486.875), 2.), px(487.));
        assert_eq!(on_pixel_grid(px(487.25), 1.), px(487.));
        assert_eq!(on_pixel_grid(px(350.), 1.5), px(350.));
    }

    #[test]
    fn a_dialog_reaches_from_its_top_to_its_lowest_mark_and_its_inset() {
        let measure = Measure {
            top: Some(px(100.)),
            body: Some(px(260.)),
            footer: Some(px(300.)),
            foot: px(20.),
            across: None,
            fixed: false,
        };
        assert_eq!(height(&measure), Some(px(220.)));
        let alert = Measure {
            footer: None,
            foot: px(70.),
            ..measure
        };
        assert_eq!(height(&alert), Some(px(230.)));
        assert_eq!(height(&Measure::default()), None);
    }
}
