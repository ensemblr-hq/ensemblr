//! Blur behind a window's translucent parts, through the compositor's
//! ext-background-effect-v1.
//!
//! GPUI asks for blur only through KDE's older `org_kde_kwin_blur`, which
//! `KWin` 6.7 no longer offers, so the app asks itself: a second
//! `wayland-client` handle on GPUI's own `wl_display` binds the effect
//! manager and attaches the effect to GPUI's surface. The region is rounded
//! to the window's corners and applies on GPUI's next commit. The caller
//! places it: `KWin` reads it from the window geometry's corner rather than
//! the surface's.
//!
//! The compositor treats a blur region set on a destroyed surface as a
//! protocol error, which would end GPUI's connection too, so a [`Blur`] is
//! only ever updated while its window is drawing, and is dropped with it.

use gpui::{Bounds, Corners, Pixels, Window};
use raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use wayland_backend::client::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy as _, QueueHandle, delegate_noop};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1;
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;

/// A region's rectangles, as `[x, y, width, height]`.
type Region = Vec<[i32; 4]>;

/// The blur behind one window.
pub(crate) struct Blur {
    connection: Connection,
    queue: EventQueue<Handler>,
    compositor: WlCompositor,
    effect: ExtBackgroundEffectSurfaceV1,
    /// The region last set, so an unchanged frame sends nothing.
    region: Option<Region>,
}

impl Blur {
    /// Attaches the effect to `window`'s surface. `None` where the window
    /// isn't a Wayland surface or the compositor has no background effects.
    pub(crate) fn attach(window: &Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else {
            return None;
        };
        // GPUI's own `window_handle` names the window, not its surface.
        let RawWindowHandle::Wayland(surface) =
            HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        // SAFETY: GPUI's `wl_display` lives as long as the app, and so
        // outlives this window's Blur. The backend is a guest: dropping it
        // leaves GPUI's connection open.
        #[expect(
            unsafe_code,
            reason = "joins GPUI's Wayland connection; GPUI has no blur for this protocol"
        )]
        let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Handler>(&connection).ok()?;
        let handle = queue.handle();
        let Ok(manager) = globals.bind::<ExtBackgroundEffectManagerV1, _, _>(&handle, 1..=1, ())
        else {
            tracing::debug!("the compositor has no ext-background-effect-v1; no blur");
            return None;
        };
        let compositor = globals
            .bind::<WlCompositor, _, _>(&handle, 1..=6, ())
            .ok()?;
        // SAFETY: the pointer is GPUI's live `wl_surface` for this window,
        // and the id is only used here, while the window draws.
        #[expect(
            unsafe_code,
            reason = "names GPUI's wl_surface on the joined connection"
        )]
        let id =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()) }
                .ok()?;
        let surface = WlSurface::from_id(&connection, id).ok()?;
        let effect = manager.get_background_effect(&surface, &handle, ());
        manager.destroy();
        Some(Self {
            connection,
            queue,
            compositor,
            effect,
            region: None,
        })
    }

    /// Blurs behind `bounds` of the surface, its corners rounded to
    /// `radii`. Sends nothing when that hasn't changed.
    pub(crate) fn set(&mut self, bounds: Bounds<Pixels>, radii: Corners<Pixels>) {
        let region = rounded(bounds, radii);
        if self.region.as_ref() == Some(&region) {
            return;
        }
        let wl_region = self.compositor.create_region(&self.queue.handle(), ());
        for [x, y, width, height] in &region {
            wl_region.add(*x, *y, *width, *height);
        }
        self.effect.set_blur_region(Some(&wl_region));
        wl_region.destroy();
        self.region = Some(region);
        self.send();
    }

    fn send(&mut self) {
        if let Err(error) = self.connection.flush() {
            tracing::warn!(%error, "couldn't send the blur region");
        }
        if let Err(error) = self.queue.dispatch_pending(&mut Handler) {
            tracing::warn!(%error, "couldn't read the compositor's blur events");
        }
    }
}

impl Drop for Blur {
    fn drop(&mut self) {
        self.effect.destroy();
        self.send();
    }
}

/// Handles the joined connection's events, none of which matter here.
struct Handler;

impl Dispatch<WlRegistry, GlobalListContents> for Handler {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as wayland_client::Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Handler: WlCompositor);
delegate_noop!(Handler: WlRegion);
delegate_noop!(Handler: ExtBackgroundEffectSurfaceV1);
delegate_noop!(Handler: ignore ExtBackgroundEffectManagerV1);

/// `bounds` as whole-pixel rectangles, one per row where a corner bends.
fn rounded(bounds: Bounds<Pixels>, radii: Corners<Pixels>) -> Region {
    let (x, y) = (whole(bounds.origin.x), whole(bounds.origin.y));
    let (width, height) = (whole(bounds.size.width), whole(bounds.size.height));
    if width <= 0 || height <= 0 {
        return Vec::new();
    }
    let most = width.min(height) / 2;
    let radius = |corner: Pixels| whole(corner).clamp(0, most);
    let (top_left, top_right) = (radius(radii.top_left), radius(radii.top_right));
    let (bottom_left, bottom_right) = (radius(radii.bottom_left), radius(radii.bottom_right));
    let top = top_left.max(top_right);
    let bottom = bottom_left.max(bottom_right);
    let row = |at: i32, row: i32, left: i32, right: i32| {
        let (left, right) = (inset(left, row), inset(right, row));
        [x + left, at, width - left - right, 1]
    };
    let mut region: Region = (0..top)
        .map(|n| row(y + n, n, top_left, top_right))
        .collect();
    region.push([x, y + top, width, height - top - bottom]);
    region.extend((0..bottom).map(|n| row(y + height - 1 - n, n, bottom_left, bottom_right)));
    region
}

/// How far the `row`th row from a corner of `radius` stands in from its
/// side, so the whole row stays inside the curve. A row that reached past
/// it would blur a stair-step of the desktop outside the window's rounded,
/// antialiased corner.
fn inset(radius: i32, row: i32) -> i32 {
    if row >= radius {
        return 0;
    }
    // The row's outer edge is the narrowest part of the circle it spans.
    let from_centre = radius - row;
    radius - (radius * radius - from_centre * from_centre).isqrt()
}

/// `pixels`, rounded to a whole logical pixel.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a window's logical size fits an i32 many times over"
)]
fn whole(pixels: Pixels) -> i32 {
    f32::from(pixels).round() as i32
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, Corners, point, px, size};

    use super::{inset, rounded};

    #[test]
    fn a_corner_row_stands_in_most_at_the_edge_and_not_at_all_past_the_radius() {
        assert!(inset(12, 0) >= 6);
        assert!(inset(12, 0) > inset(12, 6));
        assert_eq!(inset(12, 12), 0);
        assert_eq!(inset(0, 0), 0);
    }

    #[test]
    fn the_region_covers_the_bounds_with_one_row_per_rounded_line() {
        let bounds = Bounds::new(point(px(20.), px(20.)), size(px(200.), px(100.)));
        let region = rounded(bounds, Corners::all(px(12.)));
        assert_eq!(region.len(), 12 + 1 + 12);
        let middle = region[12];
        assert_eq!(middle, [20, 32, 200, 76]);
        let rows: i32 = region.iter().map(|rect| rect[3]).sum();
        assert_eq!(rows, 100);
    }

    #[test]
    fn square_corners_make_one_rectangle() {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(80.), px(40.)));
        assert_eq!(rounded(bounds, Corners::all(px(0.))), vec![[0, 0, 80, 40]]);
    }
}
