//! A picture file in the code surface: centred in the body, shrunk to fit
//! it and never grown, as it opens. The secondary modifier (⌘ on macOS,
//! Ctrl elsewhere) with the wheel, or a pinch, zooms it about the pointer;
//! zoomed, a drag or a plain scroll pans it, and a double click fits it
//! again. The arithmetic is `model::review::zoom`'s.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Bounds, Context, CursorStyle, Div, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _,
    PinchEvent, Pixels, Point, ScrollEvent, Styled as _, StyledImage as _, canvas, div, img, px,
    relative,
};

use ensemblr_ui::bounded_image::{self, Bounded};

use super::CodeSurface;
use crate::model::review::zoom::{Stage, Xy, Zoom, wheel_factor};

/// How many pixels a wheel's line scrolls.
const LINE: f32 = 20.;

/// The picture's zoom, and what its gestures need between frames.
#[derive(Default)]
pub(super) struct Viewer {
    zoom: Cell<Zoom>,
    /// The picture's own size, read when the zoom began and again at each
    /// draw after it.
    picture: Cell<Option<Xy>>,
    /// The box the picture fits in, in the window, measured each frame.
    view: Rc<Cell<Bounds<Pixels>>>,
    /// Where the pointer was at the last step of a drag that pans.
    grab: Option<Point<Pixels>>,
}

impl Viewer {
    /// Zooms by `factor` about the window point `at`, `picture` being the
    /// picture's own size.
    fn zoom_by(&mut self, factor: f32, at: Point<Pixels>, picture: Xy) {
        let Some(stage) = self.stage(picture) else {
            return;
        };
        let centre = self.view.get().center();
        let at = Xy::new((at.x - centre.x).as_f32(), (at.y - centre.y).as_f32());
        self.picture.set(Some(picture));
        self.zoom.set(self.zoom.get().zoom_at(factor, at, stage));
        if !self.zoom.get().is_zoomed() {
            self.grab = None;
        }
    }

    /// Pans by `by` when zoomed.
    fn pan_by(&mut self, by: Point<Pixels>) {
        let Some(stage) = self.picture.get().and_then(|picture| self.stage(picture)) else {
            return;
        };
        let by = Xy::new(by.x.as_f32(), by.y.as_f32());
        self.zoom.set(self.zoom.get().pan(by, stage));
    }

    /// Fits the picture again.
    fn fit(&mut self) {
        self.zoom.set(Zoom::Fitted);
        self.grab = None;
    }

    /// The view, as last measured, with `picture` in it.
    fn stage(&self, picture: Xy) -> Option<Stage> {
        let size = self.view.get().size;
        let view = Xy::new(size.width.as_f32(), size.height.as_f32());
        (view.x > 0. && view.y > 0.).then_some(Stage { view, picture })
    }
}

/// The picture at `path`, as `viewer` has it zoomed, at the size the file has
/// now: one drawn again mustn't be stretched to the old one, and its zoom and
/// pan are carried onto the new size. Placed absolutely, so the box is the
/// body's whatever the picture's shape: in the flow taffy would make it at
/// least its width over the picture's ratio tall (`docs/gpui.md` §Images).
/// Its gestures are heard through `cx`.
pub(super) fn picture(
    viewer: &Viewer,
    path: &Path,
    cx: &mut Context<'_, CodeSurface>,
) -> AnyElement {
    let source: Arc<Path> = Arc::from(path);
    let grabbing = viewer.grab.is_some();
    let image = img(bounded_image::source(source.clone())).absolute();
    let mut size = viewer.picture.get();
    if size.is_some() {
        let now = natural_size(&source, cx).or(size);
        if let Some(stage) = now
            .filter(|_| now != size)
            .and_then(|picture| viewer.stage(picture))
        {
            viewer.zoom.set(viewer.zoom.get().onto(stage));
        }
        size = now;
        viewer.picture.set(size);
    }
    let zoom = viewer.zoom.get();
    let zoomed = zoom.is_zoomed();
    let image = match size.and_then(|picture| zoom.frame(picture)) {
        Some((size, corner)) => image
            .left(relative(0.5))
            .top(relative(0.5))
            .ml(px(corner.x))
            .mt(px(corner.y))
            .w(px(size.x))
            .h(px(size.y))
            .object_fit(ObjectFit::Fill),
        None => image
            .top_0()
            .left_0()
            .size_full()
            .object_fit(ObjectFit::ScaleDown),
    };
    let view = viewer.view.clone();
    let body = div()
        .debug_selector(|| "surface-picture".to_owned())
        .flex_1()
        .min_h_0()
        .size_full()
        .p_4()
        .overflow_hidden()
        .when(zoomed, |this| {
            this.cursor(if grabbing {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
        })
        .child(
            div().relative().size_full().child(image).child(
                canvas(move |bounds, _, _| view.set(bounds), |_, (), _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            ),
        );
    gestures(body, source, cx).into_any_element()
}

/// `body` answering the zoom's gestures, for the picture at `source`.
fn gestures(body: Div, source: Arc<Path>, cx: &mut Context<'_, CodeSurface>) -> Div {
    body.on_scroll(cx.listener({
        let source = source.clone();
        move |surface, event: &ScrollEvent, _, cx| {
            let delta = event.delta.pixel_delta(px(LINE));
            let viewer = &mut surface.picture;
            if event.modifiers.secondary(cx) {
                let Some(picture) = natural_size(&source, cx) else {
                    return;
                };
                viewer.zoom_by(wheel_factor(delta.y.as_f32()), event.position, picture);
            } else if viewer.zoom.get().is_zoomed() {
                viewer.pan_by(delta);
            } else {
                return;
            }
            cx.stop_propagation();
            cx.notify();
        }
    }))
    .on_pinch(cx.listener(move |surface, event: &PinchEvent, _, cx| {
        let Some(picture) = natural_size(&source, cx) else {
            return;
        };
        surface
            .picture
            .zoom_by(1. + event.delta, event.position, picture);
        cx.stop_propagation();
        cx.notify();
    }))
    .on_mouse_down(
        MouseButton::Left,
        cx.listener(|surface, event: &MouseDownEvent, _, cx| {
            let viewer = &mut surface.picture;
            if event.click_count == 2 {
                viewer.fit();
            } else if viewer.zoom.get().is_zoomed() {
                viewer.grab = Some(event.position);
            } else {
                return;
            }
            cx.notify();
        }),
    )
    .on_mouse_move(cx.listener(|surface, event: &MouseMoveEvent, _, cx| {
        let viewer = &mut surface.picture;
        let Some(grab) = viewer.grab else { return };
        if event.pressed_button == Some(MouseButton::Left) {
            viewer.grab = Some(event.position);
            viewer.pan_by(event.position - grab);
        } else {
            viewer.grab = None;
        }
        cx.notify();
    }))
    .on_mouse_up(MouseButton::Left, cx.listener(let_go))
    .on_mouse_up_out(MouseButton::Left, cx.listener(let_go))
}

/// Ends a drag that pans.
fn let_go(
    surface: &mut CodeSurface,
    _: &MouseUpEvent,
    _: &mut gpui::Window,
    cx: &mut Context<'_, CodeSurface>,
) {
    if surface.picture.grab.take().is_some() {
        cx.notify();
    }
}

/// The picture's own size, once `img` has loaded it, in the units its
/// fit uses.
fn natural_size(source: &Arc<Path>, cx: &mut App) -> Option<Xy> {
    let image = cx.fetch_asset::<Bounded>(source)?.ok()?;
    let size = image.size(0);
    let length = |pixels| Pixels::from(u32::from(pixels)).as_f32();
    Some(Xy::new(length(size.width), length(size.height)))
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use ensemblr_client::{FileRef, TextAnswer};
    use ensemblr_core::RepoPath;
    use ensemblr_core::review::ContentHash;
    use ensemblr_ui::bounded_image::Bounded;
    use gpui::{AppContext as _, TestAppContext, point, px};

    use super::{CodeSurface, Xy, natural_size};
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::fake_daemon::wait_until;
    use crate::state::review::Preview;
    use crate::state::review::code_doc::{CodeDoc, Content};
    use crate::ui::review::tests::offline;

    #[gpui::test]
    fn a_picture_drawn_again_narrower_keeps_its_shape_and_stays_in_view(cx: &mut TestAppContext) {
        let (_, review) = offline(cx);
        let dir = tempfile::tempdir().expect("a temporary folder");
        let path = dir.path().join("shot.png");
        let draw = |width| {
            image::RgbaImage::new(width, 400)
                .save(&path)
                .expect("the picture saves");
        };
        draw(4000);
        let doc = cx.new(|cx| {
            let preview = Preview::File {
                worktree: None,
                workspace: workspace_id(1),
                file: FileRef::Workspace {
                    path: RepoPath::parse("shot.png").expect("a path"),
                },
            };
            let content = Content::File {
                answer: Box::new(TextAnswer {
                    hash: ContentHash::from_bytes([0x42; 20]),
                    text: None,
                    bytes: 2048,
                    lines: 1,
                    truncated: false,
                    outside: false,
                    resolved: None,
                }),
                lines: None,
                root: None,
            };
            let mut doc = CodeDoc::offline(review.clone(), preview, content, cx);
            doc.set_picture(path.clone());
            doc
        });
        let (surface, window) = cx.add_window_view(|_, cx| CodeSurface::showing(review, doc, cx));
        let source: Arc<Path> = Arc::from(path.as_path());
        wait_until(window, |cx| {
            cx.update(|cx| natural_size(&source, cx).is_some())
        });
        window.run_until_parked();
        surface.update(window, |surface, cx| {
            let centre = surface.picture.view.get().center();
            surface.picture.zoom_by(4., centre, Xy::new(4000., 400.));
            surface.picture.pan_by(point(px(100_000.), px(0.)));
            cx.notify();
        });
        window.run_until_parked();

        draw(40);
        window.update(|_, cx| cx.remove_asset::<Bounded>(&source));
        surface.update(window, |_, cx| cx.notify());
        wait_until(window, |cx| {
            cx.update(|cx| natural_size(&source, cx) == Some(Xy::new(40., 400.)))
        });
        surface.update(window, |_, cx| cx.notify());
        window.run_until_parked();

        surface.read_with(window, |surface, _| {
            let picture = Xy::new(40., 400.);
            assert_eq!(surface.picture.picture.get(), Some(picture));
            let half = surface.picture.view.get().size.width.as_f32() / 2.;
            if let Some((size, corner)) = surface.picture.zoom.get().frame(picture) {
                assert!(corner.x < half && corner.x + size.x > -half);
            }
        });
    }
}
