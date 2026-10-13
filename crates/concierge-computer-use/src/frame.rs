//! Frames from the screen capture: their pixel formats, the picture Claude
//! gets from one, and how that picture's pixels map back to the screen
//! space the pointer moves in. Both backends share it: Linux's frames come
//! from the screen cast's `PipeWire` stream, macOS's from `ScreenCaptureKit`.
//!
//! Nothing here touches a desktop, so all of it is tested without one.

use std::fmt;
use std::ops::Range;

use crate::backend::{BackendError, Screenshot};

/// The longest edge a screenshot may have, in pixels. Claude scales any
/// larger image down before it sees it, so a larger one only costs more to
/// encode and send.
pub(crate) const MAX_EDGE: u32 = 1568;

/// The pixel layouts the capture accepts: 8 bits a channel, named in byte
/// order, the way SPA names them. On Linux, shared memory only; the
/// capture never asks for DMA-BUF. macOS draws every frame as
/// [`PixelFormat::Rgbx`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    all(target_os = "macos", not(test)),
    expect(dead_code, reason = "the other layouts come from PipeWire, on Linux")
)]
pub(crate) enum PixelFormat {
    Rgbx,
    Bgrx,
    Xrgb,
    Xbgr,
    Rgba,
    Bgra,
    Argb,
    Abgr,
    Rgb,
    Bgr,
}

impl PixelFormat {
    /// How many bytes one pixel takes.
    pub(crate) const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb | Self::Bgr => 3,
            _ => 4,
        }
    }

    /// Where red, green and blue sit in a pixel's bytes. Alpha and padding
    /// are dropped: the screen has no transparency.
    const fn offsets(self) -> [usize; 3] {
        match self {
            Self::Rgbx | Self::Rgba | Self::Rgb => [0, 1, 2],
            Self::Bgrx | Self::Bgra | Self::Bgr => [2, 1, 0],
            Self::Xrgb | Self::Argb => [1, 2, 3],
            Self::Xbgr | Self::Abgr => [3, 2, 1],
        }
    }
}

/// One frame, copied out of the stream's buffer as it came.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RawFrame {
    pub(crate) format: PixelFormat,
    /// In pixels: physical ones, which on a scaled display outnumber the
    /// stream's logical size.
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Bytes from one row to the next. 0 means rows are packed.
    pub(crate) stride: usize,
    pub(crate) bytes: Vec<u8>,
}

impl fmt::Debug for RawFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RawFrame")
            .field("format", &self.format)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("stride", &self.stride)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

/// Why a frame couldn't become a screenshot.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum FrameError {
    /// The frame has no pixels.
    #[error("The screen capture sent an empty frame.")]
    Empty,
    /// The buffer is shorter than its size and stride say.
    #[error("The screen capture sent a {width}×{height} frame in only {len} bytes.")]
    Short { width: u32, height: u32, len: usize },
    /// The PNG encoder failed.
    #[error("Couldn't encode the screenshot: {0}")]
    Encode(String),
}

impl From<FrameError> for BackendError {
    fn from(error: FrameError) -> Self {
        Self::Failed(error.to_string())
    }
}

/// A frame as Claude gets it: RGB, no larger than [`MAX_EDGE`], as PNG.
///
/// # Errors
///
/// A [`FrameError`] when the frame is empty or short, or encoding fails.
pub(crate) fn screenshot(frame: &RawFrame) -> Result<Screenshot, FrameError> {
    let rgb = to_rgb(frame)?;
    let (width, height) = scaled_size(frame.width, frame.height);
    let rgb = downscale(rgb, (frame.width, frame.height), (width, height));
    let png = encode_png(&rgb, width, height)?;
    Ok(Screenshot { png, width, height })
}

/// The frame's pixels as packed RGB, three bytes each, row after row.
///
/// # Errors
///
/// [`FrameError::Empty`] or [`FrameError::Short`].
pub(crate) fn to_rgb(frame: &RawFrame) -> Result<Vec<u8>, FrameError> {
    let short = || FrameError::Short {
        width: frame.width,
        height: frame.height,
        len: frame.bytes.len(),
    };
    let width = usize::try_from(frame.width).map_err(|_| short())?;
    let height = usize::try_from(frame.height).map_err(|_| short())?;
    if width == 0 || height == 0 {
        return Err(FrameError::Empty);
    }
    let bytes_per_pixel = frame.format.bytes_per_pixel();
    let row = width.checked_mul(bytes_per_pixel).ok_or_else(short)?;
    let stride = if frame.stride == 0 { row } else { frame.stride };
    let needed = stride
        .checked_mul(height - 1)
        .and_then(|rows| rows.checked_add(row))
        .ok_or_else(short)?;
    if stride < row || frame.bytes.len() < needed {
        return Err(short());
    }
    let [red, green, blue] = frame.format.offsets();
    let mut rgb = Vec::with_capacity(width * height * 3);
    for line in frame.bytes.chunks(stride).take(height) {
        let line = line.get(..row).ok_or_else(short)?;
        for pixel in line.chunks_exact(bytes_per_pixel) {
            rgb.extend([red, green, blue].iter().filter_map(|&at| pixel.get(at)));
        }
    }
    Ok(rgb)
}

/// The size of the screenshot of a `width`×`height` frame: the same, or
/// scaled down evenly so its long edge is [`MAX_EDGE`].
pub(crate) fn scaled_size(width: u32, height: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= MAX_EDGE {
        return (width, height);
    }
    let scale = |edge: u32| {
        let scaled =
            (u64::from(edge) * u64::from(MAX_EDGE) + u64::from(long) / 2) / u64::from(long);
        u32::try_from(scaled).unwrap_or(MAX_EDGE).max(1)
    };
    (scale(width), scale(height))
}

/// Scales packed RGB from `from` to `to`, each pixel the average of the
/// source pixels it covers. `to` is never larger than `from`.
pub(crate) fn downscale(rgb: Vec<u8>, from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    if from == to {
        return rgb;
    }
    let (source_width, source_height) = (from.0 as usize, from.1 as usize);
    let (width, height) = (to.0 as usize, to.1 as usize);
    // The source span `[start, end)` that output pixel `index` of `count`
    // covers, never empty.
    let span = |index: usize, count: usize, source: usize| {
        let start = index * source / count;
        let end = ((index + 1) * source / count).max(start + 1).min(source);
        start..end
    };
    let mut out = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        let rows = span(y, height, source_height);
        for x in 0..width {
            let columns = span(x, width, source_width);
            out.extend(average(&rgb, source_width, rows.clone(), columns));
        }
    }
    out
}

/// The average colour of the `rows`×`columns` box of packed RGB `rgb`,
/// whose rows are `width` pixels long.
fn average(rgb: &[u8], width: usize, rows: Range<usize>, columns: Range<usize>) -> [u8; 3] {
    let mut sum = [0_u64; 3];
    let mut count = 0_u64;
    for row in rows {
        let start = (row * width + columns.start) * 3;
        let end = (row * width + columns.end) * 3;
        for pixel in rgb.get(start..end).unwrap_or_default().as_chunks::<3>().0 {
            for (total, value) in sum.iter_mut().zip(pixel) {
                *total += u64::from(*value);
            }
            count += 1;
        }
    }
    let count = count.max(1);
    sum.map(|total| u8::try_from((total + count / 2) / count).unwrap_or(u8::MAX))
}

/// Packed RGB as a PNG file.
///
/// # Errors
///
/// [`FrameError::Encode`] when the encoder fails.
pub(crate) fn encode_png(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, FrameError> {
    let encode = |error: png::EncodingError| FrameError::Encode(error.to_string());
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // Screens compress well even at the fast setting, and every screenshot
    // waits on this.
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(encode)?;
    writer.write_image_data(rgb).map_err(encode)?;
    writer.finish().map_err(encode)?;
    Ok(png)
}

/// How the pixels of a screenshot map to the stream's logical coordinates,
/// which the `RemoteDesktop` portal's absolute pointer motion takes, or on
/// macOS to the display's points. On a scaled display the stream's frames
/// are larger than its logical size, and the screenshot may be smaller than
/// either.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mapping {
    /// The screenshot's size in pixels.
    shot: (f64, f64),
    /// The stream's logical size.
    logical: (f64, f64),
}

impl Mapping {
    /// The mapping from a `shot`-sized screenshot to a stream of `logical`
    /// size.
    pub(crate) fn new(shot: (u32, u32), logical: (u32, u32)) -> Self {
        Self {
            shot: (f64::from(shot.0.max(1)), f64::from(shot.1.max(1))),
            logical: (f64::from(logical.0.max(1)), f64::from(logical.1.max(1))),
        }
    }

    /// The stream point at the centre of screenshot pixel `(x, y)`.
    pub(crate) fn to_stream(self, x: u32, y: u32) -> (f64, f64) {
        (
            (f64::from(x) + 0.5) * self.logical.0 / self.shot.0,
            (f64::from(y) + 0.5) * self.logical.1 / self.shot.1,
        )
    }

    /// The screenshot pixel that holds stream point `(x, y)`.
    #[cfg(test)]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the screenshot, whose size fits in u32"
    )]
    fn to_shot(self, x: f64, y: f64) -> (u32, u32) {
        let pixel = |point: f64, logical: f64, shot: f64| {
            (point * shot / logical).floor().clamp(0.0, shot - 1.0) as u32
        };
        (
            pixel(x, self.logical.0, self.shot.0),
            pixel(y, self.logical.1, self.shot.1),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FrameError, MAX_EDGE, Mapping, PixelFormat, RawFrame, downscale, scaled_size, screenshot,
        to_rgb,
    };

    fn frame(
        format: PixelFormat,
        width: u32,
        height: u32,
        stride: usize,
        bytes: Vec<u8>,
    ) -> RawFrame {
        RawFrame {
            format,
            width,
            height,
            stride,
            bytes,
        }
    }

    #[test]
    fn every_format_yields_the_same_red_green_and_blue() {
        // One pixel with red 10, green 20, blue 30, and 99 for alpha or
        // padding.
        let cases: [(PixelFormat, &[u8]); 10] = [
            (PixelFormat::Rgbx, &[10, 20, 30, 99]),
            (PixelFormat::Rgba, &[10, 20, 30, 99]),
            (PixelFormat::Bgrx, &[30, 20, 10, 99]),
            (PixelFormat::Bgra, &[30, 20, 10, 99]),
            (PixelFormat::Xrgb, &[99, 10, 20, 30]),
            (PixelFormat::Argb, &[99, 10, 20, 30]),
            (PixelFormat::Xbgr, &[99, 30, 20, 10]),
            (PixelFormat::Abgr, &[99, 30, 20, 10]),
            (PixelFormat::Rgb, &[10, 20, 30]),
            (PixelFormat::Bgr, &[30, 20, 10]),
        ];
        for (format, pixel) in cases {
            let rgb = to_rgb(&frame(format, 1, 1, 0, pixel.to_vec())).unwrap();
            assert_eq!(rgb, [10, 20, 30], "{format:?}");
        }
    }

    #[test]
    fn row_padding_past_the_stride_is_skipped() {
        // 2×2 BGRx with 4 bytes of padding a row; the last row needs none.
        let bytes = vec![
            3, 2, 1, 0, 6, 5, 4, 0, 0xee, 0xee, 0xee, 0xee, //
            9, 8, 7, 0, 12, 11, 10, 0,
        ];
        let rgb = to_rgb(&frame(PixelFormat::Bgrx, 2, 2, 12, bytes)).unwrap();

        assert_eq!(rgb, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    }

    #[test]
    fn a_frame_shorter_than_its_size_is_refused() {
        let short = frame(PixelFormat::Rgbx, 2, 2, 0, vec![0; 15]);
        assert!(matches!(to_rgb(&short), Err(FrameError::Short { .. })));

        let narrow_stride = frame(PixelFormat::Rgbx, 2, 1, 4, vec![0; 8]);
        assert!(matches!(
            to_rgb(&narrow_stride),
            Err(FrameError::Short { .. })
        ));

        let empty = frame(PixelFormat::Rgbx, 0, 4, 0, Vec::new());
        assert_eq!(to_rgb(&empty), Err(FrameError::Empty));
    }

    #[test]
    fn a_screen_larger_than_the_limit_scales_down_evenly() {
        assert_eq!(scaled_size(1280, 800), (1280, 800));
        assert_eq!(scaled_size(MAX_EDGE, 900), (MAX_EDGE, 900));
        assert_eq!(scaled_size(3840, 2160), (MAX_EDGE, 882));
        assert_eq!(scaled_size(2560, 1600), (MAX_EDGE, 980));
        assert_eq!(scaled_size(1080, 1920), (882, MAX_EDGE));
        assert_eq!(scaled_size(100_000, 1), (MAX_EDGE, 1));
    }

    #[test]
    fn downscaling_averages_the_pixels_it_covers() {
        // 2×2 to 1×1: the average of four greys.
        let rgb = [0, 0, 0, 100, 100, 100, 50, 50, 50, 250, 250, 250].to_vec();
        assert_eq!(downscale(rgb, (2, 2), (1, 1)), [100, 100, 100]);

        // Same size: untouched.
        let rgb = vec![1, 2, 3];
        assert_eq!(downscale(rgb.clone(), (1, 1), (1, 1)), rgb);

        // 3×1 to 2×1: each output pixel covers at least one source pixel.
        let rgb = [10, 10, 10, 20, 20, 20, 30, 30, 30].to_vec();
        assert_eq!(downscale(rgb, (3, 1), (2, 1)).len(), 6);
    }

    #[test]
    fn a_screenshot_is_a_png_of_the_scaled_size() {
        let bytes = vec![0x40; 2000 * 1000 * 4];
        let shot = screenshot(&frame(PixelFormat::Bgrx, 2000, 1000, 0, bytes)).unwrap();

        assert_eq!((shot.width, shot.height), (MAX_EDGE, 784));
        assert_eq!(&shot.png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn a_screenshot_pixel_maps_to_its_centre_on_the_stream_and_back() {
        // A 3840×2160 frame on a display scaled 2×: logical 1920×1080,
        // screenshot 1568×882.
        let mapping = Mapping::new((MAX_EDGE, 882), (1920, 1080));

        let (x, y) = mapping.to_stream(0, 0);
        assert!(
            x > 0.0 && x < 1920.0 / f64::from(MAX_EDGE) && y > 0.0,
            "({x}, {y})"
        );

        let (x, y) = mapping.to_stream(MAX_EDGE - 1, 881);
        assert!(x < 1920.0 && y < 1080.0, "({x}, {y})");

        for (x, y) in [(0, 0), (784, 441), (MAX_EDGE - 1, 881), (100, 700)] {
            let (stream_x, stream_y) = mapping.to_stream(x, y);
            assert_eq!(mapping.to_shot(stream_x, stream_y), (x, y));
        }
    }

    #[test]
    fn an_unscaled_screen_maps_one_to_one() {
        let mapping = Mapping::new((1280, 800), (1280, 800));

        assert_eq!(mapping.to_stream(10, 20), (10.5, 20.5));
        assert_eq!(mapping.to_shot(10.5, 20.5), (10, 20));
        assert_eq!(mapping.to_shot(5000.0, -3.0), (1279, 0));
    }
}
