//! A picture's zoom and pan in a file's preview. Fitted, it draws as the
//! surface always drew it: shrunk to fit its view, never grown. Zoomed, it
//! draws between that fit and [`MAX_ZOOM`] times it, its centre offset from
//! the view's, and a side it overflows never shows a gap. Zooming keeps the
//! spot under the pointer where it is; zooming out to the fit fits it again.

/// How far past its fitted size a picture zooms.
pub(crate) const MAX_ZOOM: f32 = 8.;

/// How much one pixel of wheel or trackpad scroll zooms, as a power of e.
const WHEEL_RATE: f32 = 0.008;

/// A pair along the two axes: a point, an offset or a size, in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Xy {
    pub(crate) x: f32,
    pub(crate) y: f32,
}

impl Xy {
    /// The pair `x`, `y`.
    pub(crate) const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Where a picture shows: its view's size and the picture's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stage {
    pub(crate) view: Xy,
    pub(crate) picture: Xy,
}

impl Stage {
    /// The scale that fits the picture in the view, never above 1; none
    /// while either has no size.
    fn fit(self) -> Option<f32> {
        let sized = |xy: Xy| xy.x > 0. && xy.y > 0.;
        (sized(self.view) && sized(self.picture)).then(|| {
            (self.view.x / self.picture.x)
                .min(self.view.y / self.picture.y)
                .min(1.)
        })
    }
}

/// A picture's zoom.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) enum Zoom {
    /// Fitted to its view and centred in it.
    #[default]
    Fitted,
    /// Drawn `scale` times its own size, its centre `offset` from the view's.
    Zoomed { scale: f32, offset: Xy },
}

impl Zoom {
    /// Whether it is zoomed past the fit, so a drag pans it.
    pub(crate) const fn is_zoomed(self) -> bool {
        matches!(self, Self::Zoomed { .. })
    }

    /// Scaled by `factor` about `at`, a point measured from the view's
    /// centre, which stays over the same spot of the picture.
    #[must_use]
    pub(crate) fn zoom_at(self, factor: f32, at: Xy, stage: Stage) -> Self {
        let Some(fit) = stage.fit() else { return self };
        if !factor.is_finite() || factor <= 0. {
            return self;
        }
        let (scale, offset) = match self {
            Self::Fitted => (fit, Xy::default()),
            Self::Zoomed { scale, offset } => (scale, offset),
        };
        let next = (scale * factor).min(fit * MAX_ZOOM);
        if next <= fit {
            return Self::Fitted;
        }
        let grow = next / scale;
        let offset = Xy::new(
            at.x - (at.x - offset.x) * grow,
            at.y - (at.y - offset.y) * grow,
        );
        Self::Zoomed {
            scale: next,
            offset,
        }
        .clamped(stage)
    }

    /// Moved by `by`; a fitted picture stays where it is.
    #[must_use]
    pub(crate) fn pan(self, by: Xy, stage: Stage) -> Self {
        match self {
            Self::Fitted => self,
            Self::Zoomed { scale, offset } => Self::Zoomed {
                scale,
                offset: Xy::new(offset.x + by.x, offset.y + by.y),
            }
            .clamped(stage),
        }
    }

    /// Carried onto `stage`, whose picture changed size under it: no further
    /// in than [`MAX_ZOOM`] times its fit, fitted once it is no larger than
    /// that, and panned back where it covers the view.
    #[must_use]
    pub(crate) fn onto(self, stage: Stage) -> Self {
        match (self, stage.fit()) {
            (Self::Zoomed { scale, offset }, Some(fit)) => {
                let scale = scale.min(fit * MAX_ZOOM);
                if scale <= fit {
                    Self::Fitted
                } else {
                    Self::Zoomed { scale, offset }.clamped(stage)
                }
            }
            _ => self,
        }
    }

    /// Where a zoomed picture `picture` big draws: its size, and its
    /// top-left corner measured from the view's centre. None when fitted.
    pub(crate) fn frame(self, picture: Xy) -> Option<(Xy, Xy)> {
        let Self::Zoomed { scale, offset } = self else {
            return None;
        };
        let size = Xy::new(picture.x * scale, picture.y * scale);
        Some((
            size,
            Xy::new(offset.x - size.x / 2., offset.y - size.y / 2.),
        ))
    }

    /// Kept so the picture covers the view along an axis it overflows,
    /// and centred along one it fits.
    fn clamped(self, stage: Stage) -> Self {
        let Self::Zoomed { scale, offset } = self else {
            return self;
        };
        let room = |view: f32, picture: f32| ((picture * scale - view) / 2.).max(0.);
        let (x, y) = (
            room(stage.view.x, stage.picture.x),
            room(stage.view.y, stage.picture.y),
        );
        Self::Zoomed {
            scale,
            offset: Xy::new(offset.x.clamp(-x, x), offset.y.clamp(-y, y)),
        }
    }
}

/// How much `pixels` of vertical scroll zoom: up zooms in, down out.
pub(crate) fn wheel_factor(pixels: f32) -> f32 {
    (pixels * WHEEL_RATE).exp()
}

#[cfg(test)]
mod tests {
    use super::{MAX_ZOOM, Stage, Xy, Zoom, wheel_factor};

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn stage(view: (f32, f32), picture: (f32, f32)) -> Stage {
        Stage {
            view: Xy::new(view.0, view.1),
            picture: Xy::new(picture.0, picture.1),
        }
    }

    fn zoomed(zoom: Zoom) -> (f32, Xy) {
        match zoom {
            Zoom::Zoomed { scale, offset } => (scale, offset),
            Zoom::Fitted => panic!("expected a zoomed picture, got a fitted one"),
        }
    }

    #[test]
    fn a_small_picture_fits_at_its_own_size_and_a_big_one_shrinks() {
        assert_eq!(stage((400., 300.), (100., 50.)).fit(), Some(1.));
        assert_eq!(stage((400., 300.), (800., 300.)).fit(), Some(0.5));
        assert_eq!(stage((0., 300.), (800., 300.)).fit(), None);
    }

    #[test]
    fn zooming_keeps_the_spot_under_the_pointer() {
        let stage = stage((400., 300.), (800., 600.));
        let at = Xy::new(50., -20.);
        let (before, start) = (0.5, Xy::default());
        let (scale, offset) = zoomed(Zoom::Fitted.zoom_at(2., at, stage));
        assert!(close(scale, 1.));
        // The picture's spot under the pointer, in its own pixels.
        let spot = |scale: f32, offset: Xy| ((at.x - offset.x) / scale, (at.y - offset.y) / scale);
        let (was, now) = (spot(before, start), spot(scale, offset));
        assert!(
            close(was.0, now.0) && close(was.1, now.1),
            "{was:?} {now:?}"
        );
    }

    #[test]
    fn zoom_stops_at_its_most_and_zooming_out_past_the_fit_fits_again() {
        let stage = stage((400., 300.), (800., 600.));
        let (scale, _) = zoomed(Zoom::Fitted.zoom_at(100., Xy::default(), stage));
        assert!(close(scale, 0.5 * MAX_ZOOM));
        let zoom = Zoom::Fitted.zoom_at(3., Xy::new(40., 40.), stage);
        assert_eq!(zoom.zoom_at(0.1, Xy::default(), stage), Zoom::Fitted);
    }

    #[test]
    fn a_pan_never_leaves_a_gap_and_an_axis_that_fits_stays_centred() {
        // Twice its size: 800 by 200 in a 400 by 400 view.
        let stage = stage((400., 400.), (400., 100.));
        let zoom = Zoom::Fitted.zoom_at(2., Xy::default(), stage);
        let (_, offset) = zoomed(zoom.pan(Xy::new(1000., -1000.), stage));
        assert_eq!(offset, Xy::new(200., 0.));
        let (_, offset) = zoomed(zoom.pan(Xy::new(-30., 25.), stage));
        assert_eq!(offset, Xy::new(-30., 0.));
    }

    #[test]
    fn a_fitted_picture_does_not_pan_and_has_no_frame() {
        let stage = stage((400., 300.), (800., 600.));
        assert_eq!(Zoom::Fitted.pan(Xy::new(10., 10.), stage), Zoom::Fitted);
        assert_eq!(Zoom::Fitted.frame(stage.picture), None);
    }

    #[test]
    fn a_zoomed_picture_draws_around_its_offset_centre() {
        let zoom = Zoom::Zoomed {
            scale: 2.,
            offset: Xy::new(10., 0.),
        };
        let (size, corner) = zoom.frame(Xy::new(100., 50.)).unwrap();
        assert_eq!(size, Xy::new(200., 100.));
        assert_eq!(corner, Xy::new(-90., -50.));
    }

    #[test]
    fn a_picture_with_no_view_or_a_bad_factor_keeps_its_zoom() {
        let none = stage((0., 0.), (800., 600.));
        assert_eq!(Zoom::Fitted.zoom_at(2., Xy::default(), none), Zoom::Fitted);
        let stage = stage((400., 300.), (800., 600.));
        for factor in [0., -1., f32::NAN] {
            assert_eq!(
                Zoom::Fitted.zoom_at(factor, Xy::default(), stage),
                Zoom::Fitted
            );
        }
    }

    #[test]
    fn scrolling_up_zooms_in_and_down_zooms_out() {
        assert!(wheel_factor(40.) > 1.);
        assert!(wheel_factor(-40.) < 1.);
        assert!(close(wheel_factor(0.), 1.));
    }
}
