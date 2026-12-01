//! Every picture file the apps draw, read and decoded with one budget.
//! GPUI keeps every frame of an animation as full RGBA, so a few megabytes
//! of GIF can unpack into gigabytes: a fetch's byte limit alone doesn't
//! bound it. [`Bounded`] reads the file once, checks those bytes against
//! [`MAX_DECODED`] and decodes the same bytes, so a file swapped after a
//! check is never drawn unchecked.

use std::fs::OpenOptions;
use std::future::Future;
use std::io::{self, Cursor, Read as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gpui::{App, Asset, Image, ImageCacheError, ImageSource, RenderImage, SvgRenderer, Window};
use image::codecs::gif::GifDecoder;
use image::codecs::webp::WebPDecoder;
use image::{AnimationDecoder, ImageDecoder as _, ImageFormat, ImageReader, Limits};

use crate::timeline::read_pictures::{LARGEST, TOO_LARGE, UNREADABLE};

/// The most a picture's frames may take decoded, all of them together.
pub const MAX_DECODED: u64 = 256 * 1024 * 1024;

/// GPUI's loader for a picture file within the budget: an error whose
/// [`ImageCacheError::Asset`] says why it doesn't show.
#[derive(Debug)]
pub enum Bounded {}

impl Asset for Bounded {
    type Source = Arc<Path>;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(path: Arc<Path>, cx: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        let svg = cx.svg_renderer();
        async move {
            let loaded = decode(&path, svg);
            // Counted as it lands: a load whose view left before it ended
            // is never asked for again, yet the asset cache keeps it.
            if let Ok(image) = &loaded {
                note(&path, image);
            }
            loaded
        }
    }
}

/// The picture at `path` for `img(..)`, through [`Bounded`].
#[must_use]
pub fn source(path: impl Into<Arc<Path>>) -> ImageSource {
    let path = path.into();
    ImageSource::Custom(Arc::new(move |window, cx| use_picture(&path, window, cx)))
}

/// What decoded pictures may take together before the least recently used
/// ones are dropped from GPUI's app-wide asset cache, which never evicts.
const KEPT: u64 = 1024 * 1024 * 1024;

static PICTURES: Mutex<Kept<Arc<RenderImage>>> = Mutex::new(Kept::new());

/// What [`note`] pushed out, for the next draw to free: the path whose
/// asset goes too, or none for a decode a newer one of its path replaced.
static FREED: Mutex<Vec<Freed>> = Mutex::new(Vec::new());

/// A picture to free: its path when its asset goes too.
type Freed = (Option<Arc<Path>>, Arc<RenderImage>);

/// The picture at `path` through [`Bounded`], noted in a byte-budgeted LRU:
/// past [`KEPT`] the least recently used pictures leave the asset cache and
/// the atlas. A plain static, not a GPUI global: writing a global redraws
/// every view that read it.
// shortcut: pictures on screen together past the budget reload each frame;
// upgrade to a per-window budget if that shows.
pub fn use_picture(
    path: &Arc<Path>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    let loaded = window.use_asset::<Bounded>(path, cx)?;
    if let Ok(image) = &loaded {
        note(path, image);
    }
    let freed = std::mem::take(&mut *FREED.lock().unwrap_or_else(PoisonError::into_inner));
    for (old_path, old_image) in freed {
        // A replaced decode's path already holds the new one.
        if let Some(old_path) = old_path {
            cx.remove_asset::<Bounded>(&old_path);
        }
        cx.drop_image(old_image, Some(window));
    }
    Some(loaded)
}

/// Forgets the decoded picture of `path`, so the next draw reads the file
/// again. GPUI caches pictures by path, so a file replaced under the same
/// path keeps showing its old picture until this runs. A path that was never
/// drawn is a no-op.
///
/// # Parameters
/// - `path`: the picture file whose cached decode goes.
/// - `cx`: the app, whose asset cache and every window's atlas drop it.
pub fn evict(path: &Arc<Path>, cx: &mut App) {
    let kept = PICTURES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .forget(path);
    cx.remove_asset::<Bounded>(path);
    if let Some(image) = kept {
        cx.drop_image(image, None);
    }
}

/// Notes a use of `image`, decoded from `path`, and queues in [`FREED`]
/// what that pushes out.
fn note(path: &Arc<Path>, image: &Arc<RenderImage>) {
    let bytes = (0..image.frame_count())
        .map(|frame| {
            let size = image.size(frame);
            u64::from(size.width.0.unsigned_abs()) * u64::from(size.height.0.unsigned_abs()) * 4
        })
        .sum();
    let (evicted, replaced) = PICTURES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .keep(path, image.id.0, bytes, image.clone(), KEPT);
    let mut freed = FREED.lock().unwrap_or_else(PoisonError::into_inner);
    freed.extend(evicted.into_iter().map(|(path, image)| (Some(path), image)));
    freed.extend(replaced.map(|image| (None, image)));
}

/// One kept picture: where it came from, which decode, how big, when last used.
struct Entry<T> {
    path: Arc<Path>,
    id: usize,
    bytes: u64,
    used: u64,
    payload: T,
}

/// The pictures kept, least recently used first to go. Pure bookkeeping:
/// `T` is what the caller needs back to free one.
struct Kept<T> {
    entries: Vec<Entry<T>>,
    tick: u64,
}

impl<T> Kept<T> {
    const fn new() -> Self {
        Self {
            entries: Vec::new(),
            tick: 0,
        }
    }

    /// Drops `path`'s entry, answering its payload when there was one.
    ///
    /// # Parameters
    /// - `path`: the entry's path.
    ///
    /// # Returns
    /// The dropped entry's payload, or `None` when the path held none.
    fn forget(&mut self, path: &Arc<Path>) -> Option<T> {
        let at = self.entries.iter().position(|entry| entry.path == *path)?;
        Some(self.entries.swap_remove(at).payload)
    }

    /// Notes a use of `path`'s picture, decode `id`, `bytes` big. Returns
    /// the least recently used others to free until the total fits in
    /// `budget`, `path` itself never among them, and the payload of an
    /// older decode of `path` this one replaced.
    fn keep(
        &mut self,
        path: &Arc<Path>,
        id: usize,
        bytes: u64,
        payload: T,
        budget: u64,
    ) -> (Vec<(Arc<Path>, T)>, Option<T>) {
        self.tick += 1;
        let mut replaced = None;
        match self.entries.iter_mut().find(|entry| entry.path == *path) {
            Some(entry) if entry.id == id => entry.used = self.tick,
            Some(entry) => {
                let new = Entry {
                    path: path.clone(),
                    id,
                    bytes,
                    used: self.tick,
                    payload,
                };
                replaced = Some(std::mem::replace(entry, new).payload);
            }
            None => self.entries.push(Entry {
                path: path.clone(),
                id,
                bytes,
                used: self.tick,
                payload,
            }),
        }
        let mut evicted = Vec::new();
        while self.entries.iter().map(|entry| entry.bytes).sum::<u64>() > budget {
            let Some(oldest) = self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, entry)| entry.path != *path)
                .min_by_key(|(_, entry)| entry.used)
                .map(|(at, _)| at)
            else {
                break;
            };
            let entry = self.entries.swap_remove(oldest);
            evicted.push((entry.path, entry.payload));
        }
        (evicted, replaced)
    }
}

/// Why a [`Bounded`] load failed, as a placeholder says it.
#[must_use]
pub fn reason(error: &ImageCacheError) -> &str {
    match error {
        ImageCacheError::Asset(reason) => reason,
        _ => UNREADABLE.get(),
    }
}

fn decode(path: &Path, svg: SvgRenderer) -> Result<Arc<RenderImage>, ImageCacheError> {
    let bytes = read_file(path)?;
    if u64::try_from(bytes.len()).map_or(true, |read| read > LARGEST) || !fits(&bytes) {
        return Err(ImageCacheError::Asset(TOO_LARGE.into()));
    }
    match gpui_format(&bytes) {
        Some(format) => Ok(Image::from_bytes(format, bytes).to_image_data(svg)?),
        None => still(&bytes),
    }
}

/// At most [`LARGEST`] and one more byte of the file at `path`. It opens
/// without blocking and must be a regular file, so a named pipe swapped in
/// after the daemon's check can't hold a loader in `open` for ever.
pub(crate) fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a regular file",
        ));
    }
    let mut bytes = Vec::new();
    file.take(LARGEST + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// A still picture `image` reads in a format GPUI's own list leaves out
/// (QOI, DDS, HDR, `OpenEXR`, Farbfeld), decoded as GPUI's file loader did:
/// RGBA with red and blue swapped, the order GPUI draws.
fn still(bytes: &[u8]) -> Result<Arc<RenderImage>, ImageCacheError> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(limits());
    let mut pixels = reader
        .decode()
        .map_err(|_: image::ImageError| ImageCacheError::Asset(UNREADABLE.into()))?
        .into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// The format GPUI decodes `bytes` as: what `image` recognises, else an SVG,
/// as GPUI's own loader guesses; `None` for one `image` reads but GPUI's
/// list lacks, which [`still`] decodes.
fn gpui_format(bytes: &[u8]) -> Option<gpui::ImageFormat> {
    let Ok(format) = image::guess_format(bytes) else {
        return Some(gpui::ImageFormat::Svg);
    };
    Some(match format {
        ImageFormat::Png => gpui::ImageFormat::Png,
        ImageFormat::Jpeg => gpui::ImageFormat::Jpeg,
        ImageFormat::WebP => gpui::ImageFormat::Webp,
        ImageFormat::Gif => gpui::ImageFormat::Gif,
        ImageFormat::Bmp => gpui::ImageFormat::Bmp,
        ImageFormat::Tiff => gpui::ImageFormat::Tiff,
        ImageFormat::Ico => gpui::ImageFormat::Ico,
        ImageFormat::Pnm => gpui::ImageFormat::Pnm,
        _ => return None,
    })
}

/// Whether the picture in `bytes` fits in [`MAX_DECODED`] once decoded,
/// every frame of an animation counted. A gzip stream, a compressed SVG,
/// doesn't: usvg would expand it with no limit. An SVG fits unless a
/// picture it embeds doesn't or it names an outside file ([`svg_fits`]).
/// Another file `image` can't read fits: GPUI's decoder refuses it.
#[must_use]
pub fn fits(bytes: &[u8]) -> bool {
    if gzipped(bytes) {
        return false;
    }
    let Ok(reader) = ImageReader::new(Cursor::new(bytes)).with_guessed_format() else {
        return true;
    };
    let format = reader.format();
    if format.is_none() {
        return svg_fits(bytes);
    }
    let Ok((width, height)) = reader.into_dimensions() else {
        return true;
    };
    // Saturating: a TIFF header's two u32 sides times four bytes pass u64.
    let frame = (u64::from(width) * u64::from(height)).saturating_mul(4);
    if frame > MAX_DECODED {
        return false;
    }
    let frames = match format {
        Some(ImageFormat::Gif) => {
            GifDecoder::new(Cursor::new(bytes))
                .ok()
                .and_then(|mut decoder| {
                    decoder.set_limits(limits()).ok()?;
                    frames(decoder, frame)
                })
        }
        Some(ImageFormat::WebP) => WebPDecoder::new(Cursor::new(bytes))
            .ok()
            .and_then(|decoder| {
                if decoder.has_animation() {
                    frames(decoder, frame)
                } else {
                    Some(1)
                }
            }),
        _ => Some(1),
    };
    frames.is_some_and(|frames| frames.saturating_mul(frame) <= MAX_DECODED)
}

/// Whether every picture the SVG in `bytes` embeds in a `data:` URL, nested
/// SVGs' included, [`fits`]. usvg 0.46 expands a compressed SVG embedded in
/// a plain one with no limit, and GPUI's renderer keeps its default
/// resolvers, so the embedded pictures are checked here with the same
/// parser. An SVG that names any outside file doesn't fit: usvg's default
/// resolver would read it unbounded (`/dev/zero`) and unchecked if swapped.
/// A file that isn't an SVG fits.
fn svg_fits(bytes: &[u8]) -> bool {
    let refused = AtomicBool::new(false);
    let check = |data: &[u8], options: &usvg::Options<'_>| {
        if !fits_nested(data) {
            refused.store(true, Ordering::Relaxed);
        } else if image::guess_format(data).is_err() {
            // An SVG inside: its own pictures come back through `check`.
            let _ = usvg::Tree::from_data_nested(data, options);
        }
    };
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_: &str, data: Arc<Vec<u8>>, options: &usvg::Options<'_>| {
                check(&data, options);
                None
            }),
            resolve_string: Box::new(|_: &str, _: &usvg::Options<'_>| {
                refused.store(true, Ordering::Relaxed);
                None
            }),
        },
        ..usvg::Options::default()
    };
    let _ = usvg::Tree::from_data(bytes, &options);
    !refused.load(Ordering::Relaxed)
}

/// [`fits`] for a picture inside an SVG, without parsing an SVG again.
fn fits_nested(data: &[u8]) -> bool {
    !gzipped(data) && (image::guess_format(data).is_err() || fits(data))
}

/// Whether `bytes` are a gzip stream, as a compressed SVG is: usvg expands
/// one with no limit on what it unpacks to.
fn gzipped(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

/// No one frame may take more than [`MAX_DECODED`]: a GIF's frame may
/// claim a size past its canvas.
fn limits() -> Limits {
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_DECODED);
    limits
}

/// How many frames `decoder` holds, `frame` bytes each, counting only to
/// one past what fits; `None` once one fails. `image`'s GIF frames never
/// end after a cut-off one (gif 0.14's `UnexpectedEof` isn't the I/O error
/// `image` 0.25 stops on) and GPUI skips failed frames, so it would decode
/// such a GIF forever.
fn frames<'a>(decoder: impl AnimationDecoder<'a>, frame: u64) -> Option<u64> {
    let most = MAX_DECODED / frame.max(1);
    let mut counted = 0;
    for decoded in decoder.into_frames() {
        decoded.ok()?;
        counted += 1;
        if counted > most {
            break;
        }
    }
    Some(counted)
}

#[cfg(test)]
mod tests;
