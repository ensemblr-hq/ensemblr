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

use gpui::{AppContext as _, Context, DevicePixels, RenderImage, SharedString, SvgRenderer, Task};
use image::{Frame, ImageReader, Limits};

use super::model::{ImageShown, Picture};
use crate::markdown::{Media, Resolver};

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
pub const NO_FILE: &str = "There's no such file.";
/// What a placeholder says for a picture past the caps.
pub const TOO_LARGE: &str = "It's too large to preview.";
/// What a placeholder says for a file that doesn't decode.
pub const UNREADABLE: &str = "Couldn't read it as a picture.";
/// What a placeholder says when the resolver answered with a link.
const NOT_A_PICTURE: &str = "It isn't a picture.";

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
                if let ImageShown::Picture { picture, .. } = slot.shown {
                    cx.drop_image(picture, None);
                }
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
    let metadata = std::fs::metadata(path).map_err(|_| NO_FILE)?;
    if !metadata.is_file() {
        return Err(NO_FILE);
    }
    if metadata.len() > LARGEST {
        return Err(TOO_LARGE);
    }
    let bytes = crate::bounded_image::read_file(path).map_err(|_| NO_FILE)?;
    let is_svg = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        if !crate::bounded_image::fits(&bytes) {
            return Err(TOO_LARGE);
        }
        return drawn_svg(&bytes, svg);
    }
    let reader = || {
        let mut reader = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|_| UNREADABLE)?;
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
        return Err(TOO_LARGE);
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

/// An SVG drawn at its own size, or [`DRAWN`] at most.
fn drawn_svg(bytes: &[u8], svg: &SvgRenderer) -> Result<(Picture, (u32, u32)), &'static str> {
    let parsed = svg.parse_svg(bytes).map_err(|_| UNREADABLE)?;
    let natural = svg
        .render_parsed(&parsed, gpui::SvgSize::ScaleFactor(1.))
        .map_err(|_| UNREADABLE)?;
    // GPUI rasterises a scale factor at twice it, for smooth edges: the
    // SVG's own size is half the raster's.
    let size = natural.size(0);
    let own = (smoothed(size.width), smoothed(size.height));
    if own.0 <= DRAWN.0 && own.1 <= DRAWN.1 {
        return Ok((natural, own));
    }
    let (width, height) = fitted_within(own, DRAWN);
    let fitted = svg
        .render_parsed(
            &parsed,
            gpui::SvgSize::ExactSize(gpui::size(DevicePixels(width), DevicePixels(height))),
        )
        .map_err(|_| UNREADABLE)?;
    Ok((fitted, own))
}

/// A side of a raster GPUI smoothed, as the picture's own side.
fn smoothed(pixels: DevicePixels) -> u32 {
    side(pixels) / 2
}

/// `own` scaled down to fit `within` on both axes, its shape kept, each
/// side at least one pixel.
fn fitted_within(own: (u32, u32), within: (u32, u32)) -> (i32, i32) {
    let scale = (f64::from(within.0) / f64::from(own.0.max(1)))
        .min(f64::from(within.1) / f64::from(own.1.max(1)));
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a fitted side is at most `within`'s, far inside i32"
    )]
    let fit = |side: u32| (f64::from(side) * scale).round().max(1.) as i32;
    (fit(own.0), fit(own.1))
}

/// A side in device pixels, as a count.
fn side(pixels: DevicePixels) -> u32 {
    u32::try_from(pixels.0).unwrap_or(0)
}

/// Why `error` stopped a picture: past a cap, or not readable.
fn too_large_or_unreadable(error: &image::ImageError) -> &'static str {
    match *error {
        image::ImageError::Limits(_) => TOO_LARGE,
        _ => UNREADABLE,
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
/// `pictures`, for the app's mapping: `None` for a read the line doesn't
/// open, so nothing is read until it does.
pub fn shown_when_open(
    pictures: &gpui::Entity<ReadPictures>,
    (call, path): (&str, &PathBuf),
    open: bool,
    cx: &mut gpui::App,
) -> ImageShown {
    if !open {
        return ImageShown::Loading;
    }
    let path = path.to_string_lossy().into_owned();
    pictures.update(cx, |pictures, cx| pictures.shown(call, &path, cx))
}

#[cfg(test)]
mod tests;
