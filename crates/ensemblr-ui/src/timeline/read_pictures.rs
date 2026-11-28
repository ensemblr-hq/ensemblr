//! The pictures image reads show ([`super::image_read`]), made off the main
//! thread as their lines open. The UI reads nothing it wasn't handed: it
//! asks the app's [`Resolver`] what a read shows as (ADR 0132), and the
//! daemon behind it answers with the image the call's result returned, or
//! the file it read, or why neither can show. What it hands back is read
//! here with caps on its bytes and its sides, so a huge picture shows a
//! placeholder rather than stalling the UI.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ensemblr_lang::Msg;
use gpui::{AppContext as _, Context, DevicePixels, RenderImage, SharedString, SvgRenderer, Task};
use image::{Frame, ImageReader, Limits};

use super::model::{ImageShown, Picture};
use crate::markdown::{Media, Resolver};
use crate::words::msg;

/// The largest file read, in bytes.
pub const LARGEST: u64 = 32 * 1024 * 1024;
/// The longest side of a picture read, in pixels.
pub const LONGEST_SIDE: u32 = 16_384;
/// The most memory decoding one picture may take, in bytes.
const DECODING: u64 = 256 * 1024 * 1024;
/// The size a picture is made down to: twice the preview's room, so it is
/// sharp on a dense screen.
const DRAWN: (u32, u32) = (1_440, 640);
/// How long a pending answer waits before it is asked again.
const RETRY: Duration = Duration::from_millis(500);

/// What a placeholder says for a file that is gone.
pub const NO_FILE: Msg = msg("ui-timeline-picture-no-file");
/// What a placeholder says for a picture past the caps.
pub const TOO_LARGE: Msg = msg("ui-timeline-picture-too-large");
/// What a placeholder says for a file that doesn't decode.
pub const UNREADABLE: Msg = msg("ui-timeline-picture-unreadable");
/// What a placeholder says when the resolver answered with a link.
const NOT_A_PICTURE: Msg = msg("ui-timeline-picture-not-a-picture");

/// The pictures of one chat's image reads, by call.
pub struct ReadPictures {
    resolver: Arc<dyn Resolver>,
    slots: HashMap<SharedString, Slot>,
}

impl std::fmt::Debug for ReadPictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadPictures")
            .field("resolver", &self.resolver)
            .field("reads", &self.slots.len())
            .finish()
    }
}

/// One read's picture.
struct Slot {
    shown: ImageShown,
    _making: Task<()>,
}

impl ReadPictures {
    /// The pictures `resolver` hands back.
    pub fn new(resolver: Arc<dyn Resolver>, cx: &mut Context<'_, Self>) -> Self {
        // GPUI keeps a picture it drew until it's told to drop it.
        cx.on_release(|pictures, cx| {
            for (_, slot) in pictures.slots.drain() {
                free(slot, cx);
            }
        })
        .detach();
        Self {
            resolver,
            slots: HashMap::new(),
        }
    }

    /// What the read `call` of `path` shows, starting to find it the first
    /// time; [`ImageShown::Loading`] until it is.
    pub fn shown(&mut self, call: &str, path: &str, cx: &mut Context<'_, Self>) -> ImageShown {
        if let Some(slot) = self.slots.get(call) {
            return slot.shown.clone();
        }
        let key = SharedString::from(call.to_owned());
        let making = self.make(key.clone(), path.to_owned(), cx);
        self.slots.insert(
            key,
            Slot {
                shown: ImageShown::Loading,
                _making: making,
            },
        );
        ImageShown::Loading
    }

    /// Lets the read `call`'s picture go, as its line folds: kept for every
    /// line ever opened, a long chat's pictures would add up to gigabytes.
    /// Opening the line again reads it again.
    pub fn forget(&mut self, call: &str, cx: &mut gpui::App) {
        if let Some(slot) = self.slots.remove(call) {
            free(slot, cx);
        }
    }

    fn make(&self, call: SharedString, path: String, cx: &mut Context<'_, Self>) -> Task<()> {
        let first = self.resolver.resolve_read(&call, &path, cx);
        let svg = cx.svg_renderer();
        cx.spawn(async move |this, cx| {
            let mut asked = first;
            let media = loop {
                match asked.await {
                    Media::Pending => {
                        cx.background_executor().timer(RETRY).await;
                        let Ok(again) = this
                            .update(cx, |this, cx| this.resolver.resolve_read(&call, &path, cx))
                        else {
                            return;
                        };
                        asked = again;
                    }
                    media => break media,
                }
            };
            let shown = match media {
                Media::File { path, .. } => {
                    cx.background_spawn(async move { read(&path, &svg) }).await
                }
                Media::Blocked { reason, .. } => ImageShown::Unshown { reason },
                Media::Pending | Media::Link | Media::LinkCard { .. } => ImageShown::Unshown {
                    reason: NOT_A_PICTURE.into(),
                },
            };
            let _gone = this.update(cx, |this, cx| {
                if let Some(slot) = this.slots.get_mut(&call) {
                    slot.shown = shown;
                    cx.notify();
                }
            });
        })
    }
}

/// Drops `slot`'s picture from every window's atlas: GPUI keeps a picture
/// it drew until it's told to. Deferred: a line folds while its window
/// draws, when GPUI holds that window outside the App's list that
/// `drop_image` walks.
fn free(slot: Slot, cx: &mut gpui::App) {
    if let ImageShown::Picture { picture, .. } = slot.shown {
        cx.defer(move |cx| cx.drop_image(picture, None));
    }
}

/// The picture at `path`, made small enough to draw, or why it can't show.
#[must_use]
pub fn read(path: &Path, svg: &SvgRenderer) -> ImageShown {
    match decode(path, svg) {
        Ok((picture, size)) => ImageShown::Picture {
            picture,
            path: path.to_path_buf(),
            size,
        },
        Err(reason) => ImageShown::Unshown {
            reason: reason.into(),
        },
    }
}

/// The picture at `path` and its own size, or why it can't show.
fn decode(path: &Path, svg: &SvgRenderer) -> Result<(Picture, (u32, u32)), &'static str> {
    let metadata = std::fs::metadata(path).map_err(|_| NO_FILE.get())?;
    if !metadata.is_file() {
        return Err(NO_FILE.get());
    }
    if metadata.len() > LARGEST {
        return Err(TOO_LARGE.get());
    }
    let bytes = crate::bounded_image::read_file(path).map_err(|_| NO_FILE.get())?;
    let is_svg = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        if !crate::bounded_image::fits(&bytes) {
            return Err(TOO_LARGE.get());
        }
        return drawn_svg(&bytes, svg);
    }
    let reader = || {
        let mut reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| UNREADABLE.get())?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(LONGEST_SIDE);
        limits.max_image_height = Some(LONGEST_SIDE);
        limits.max_alloc = Some(DECODING);
        reader.limits(limits);
        Ok::<_, &'static str>(reader)
    };
    let (width, height) = reader()?
        .into_dimensions()
        .map_err(|error| too_large_or_unreadable(&error))?;
    if width > LONGEST_SIDE || height > LONGEST_SIDE {
        return Err(TOO_LARGE.get());
    }
    let picture = reader()?
        .decode()
        .map_err(|error| too_large_or_unreadable(&error))?;
    let picture = if width > DRAWN.0 || height > DRAWN.1 {
        picture.thumbnail(DRAWN.0, DRAWN.1)
    } else {
        picture
    };
    let mut pixels = picture.into_rgba8();
    // GPUI draws BGRA.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let picture = Arc::new(RenderImage::new(vec![Frame::new(pixels)]));
    Ok((picture, (width, height)))
}

/// An SVG drawn at twice its own size for a dense screen, fitted within
/// [`DRAWN`]. Its own size comes from the parse, never from a raster:
/// GPUI caps a raster at 8,192 pixels a side, and a raster made only to be
/// measured would cost its whole size for a small preview.
fn drawn_svg(bytes: &[u8], svg: &SvgRenderer) -> Result<(Picture, (u32, u32)), &'static str> {
    let tree =
        usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|_| UNREADABLE.get())?;
    let own = (whole(tree.size().width()), whole(tree.size().height()));
    let sharp = (own.0.saturating_mul(2), own.1.saturating_mul(2));
    let (width, height) = fitted_within(sharp, DRAWN);
    let parsed = svg.parse_svg(bytes).map_err(|_| UNREADABLE.get())?;
    let drawn = svg
        .render_parsed(
            &parsed,
            gpui::SvgSize::ExactSize(gpui::size(DevicePixels(width), DevicePixels(height))),
        )
        .map_err(|_| UNREADABLE.get())?;
    Ok((drawn, own))
}

/// An SVG's side in whole pixels, at least one.
fn whole(side: f32) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "usvg's sides are positive and finite; `as` saturates past u32"
    )]
    let pixels = side.round().max(1.) as u32;
    pixels
}

/// `own` scaled down to fit `within` on both axes, its shape kept, each
/// side at least one pixel; `own` itself when it fits.
fn fitted_within(own: (u32, u32), within: (u32, u32)) -> (i32, i32) {
    let scale = (f64::from(within.0) / f64::from(own.0.max(1)))
        .min(f64::from(within.1) / f64::from(own.1.max(1)))
        .min(1.);
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fitted side is at most `within`'s, far inside i32"
    )]
    let fit = |side: u32| (f64::from(side) * scale).round().max(1.) as i32;
    (fit(own.0), fit(own.1))
}

/// Why `error` stopped a picture: past a cap, or not readable.
fn too_large_or_unreadable(error: &image::ImageError) -> &'static str {
    match *error {
        image::ImageError::Limits(_) => TOO_LARGE.get(),
        _ => UNREADABLE.get(),
    }
}

/// The file `path` names, for the line under the picture.
#[must_use]
pub fn file_name(path: &str) -> SharedString {
    Path::new(path)
        .file_name()
        .map_or_else(
            || path.to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
        .into()
}

/// What a read whose call is `call` and file `path` shows through
/// `pictures`, for the app's mapping: [`ImageShown::Loading`] for a read
/// the line doesn't open, so nothing is read until it does, and a folded
/// line's picture is let go.
pub fn shown_when_open(
    pictures: &gpui::Entity<ReadPictures>,
    (call, path): (&str, &PathBuf),
    open: bool,
    cx: &mut gpui::App,
) -> ImageShown {
    if !open {
        if pictures.read(cx).slots.contains_key(call) {
            pictures.update(cx, |pictures, cx| pictures.forget(call, cx));
        }
        return ImageShown::Loading;
    }
    let path = path.to_string_lossy().into_owned();
    pictures.update(cx, |pictures, cx| pictures.shown(call, &path, cx))
}

#[cfg(test)]
mod tests;
