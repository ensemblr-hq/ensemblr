//! Screenshots through `ScreenCaptureKit`'s `SCScreenshotManager`.
//!
//! Each screenshot lists the shareable content, finds the session's
//! display in it, and asks for one picture of the whole display, cursor
//! included, already scaled to the size Claude gets ([`frame::scaled_size`]
//! of its pixels). The picture is drawn into an sRGB bitmap of known
//! layout, whatever the display's own colour space and pixel format, and
//! becomes a [`RawFrame`] like a Linux one.
//!
//! `ScreenCaptureKit` answers on a queue of its own, through completion
//! blocks. Nothing from it outlives them: the frame and the display's
//! bounds go back over a channel as plain data.

use std::ffi::c_void;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use block2::RcBlock;
use objc2::AllocAnyThread as _;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGDirectDisplayID, CGImage, CGImageAlphaInfo,
    kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration,
};
use tokio::sync::oneshot;
use tokio::time::timeout;

use super::permission::{Permission, guidance};
use crate::backend::BackendError;
use crate::frame::{self, FrameError, PixelFormat, RawFrame};

/// How long a screenshot may take before it fails.
const PATIENCE: Duration = Duration::from_secs(5);

/// `SCStreamErrorUserDeclined`: the daemon lacks Screen & System Audio
/// Recording.
const USER_DECLINED: isize = -3801;

/// One picture of a display.
#[derive(Debug)]
pub(crate) struct Shot {
    /// The picture.
    pub(crate) frame: RawFrame,
    /// Where the display is, in global display points: the space the
    /// pointer moves in.
    pub(crate) bounds: CGRect,
}

/// Where a capture's answer goes, once.
type Reply = Arc<Mutex<Option<oneshot::Sender<Result<Shot, BackendError>>>>>;

/// Sends `result` to `reply`, unless an answer went already.
fn answer(reply: &Reply, result: Result<Shot, BackendError>) {
    let sender = reply.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(sender) = sender {
        // The screenshot was given up on: nobody waits for it.
        let _sent = sender.send(result);
    }
}

/// Takes one picture of `display`.
///
/// # Errors
///
/// A [`BackendError`] saying what went wrong: no permission, a display
/// that went away, or no answer within [`PATIENCE`].
pub(crate) async fn take(display: CGDirectDisplayID) -> Result<Shot, BackendError> {
    let (sender, receiver) = oneshot::channel();
    request(display, Arc::new(Mutex::new(Some(sender))));
    match timeout(PATIENCE, receiver).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => Err(BackendError::Failed(
            "macOS's screen capture ended without a picture.".to_owned(),
        )),
        Err(_) => Err(BackendError::Failed(format!(
            "macOS's screen capture sent no picture in {} seconds.",
            PATIENCE.as_secs()
        ))),
    }
}

/// Asks for the shareable content, which goes on to the picture.
#[expect(
    unsafe_code,
    reason = "ScreenCaptureKit's calls are unsafe in objc2, and hand their results over as pointers"
)]
fn request(display: CGDirectDisplayID, reply: Reply) {
    let handler = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: ScreenCaptureKit passes either content or an error,
            // each valid for the length of this call, or null.
            let (content, error) = unsafe { (content.as_ref(), error.as_ref()) };
            let started = match content {
                Some(content) => capture(content, display, Arc::clone(&reply)),
                None => Err(refused(error)),
            };
            if let Err(error) = started {
                answer(&reply, Err(error));
            }
        },
    );
    // SAFETY: the block takes the arguments the method passes, and
    // ScreenCaptureKit copies it before the call returns.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, true, &handler,
        );
    }
}

/// Finds `display` in `content` and asks for its picture.
#[expect(
    unsafe_code,
    reason = "ScreenCaptureKit's calls are unsafe in objc2, and hand their results over as pointers"
)]
fn capture(
    content: &SCShareableContent,
    display: CGDirectDisplayID,
    reply: Reply,
) -> Result<(), BackendError> {
    // SAFETY: plain getters on a live object.
    let screen = unsafe { content.displays() }
        .iter()
        .find(|screen| unsafe { screen.displayID() } == display)
        .ok_or_else(|| {
            BackendError::Failed(
                "The display Computer use started on isn't connected any more.".to_owned(),
            )
        })?;
    // SAFETY: as above; the filter is made from a live display and an
    // empty array of windows to leave out.
    let (bounds, filter) = unsafe {
        let filter = SCContentFilter::initWithDisplay_excludingWindows(
            SCContentFilter::alloc(),
            &screen,
            &NSArray::new(),
        );
        (screen.frame(), filter)
    };
    // SAFETY: plain getters on the filter just made.
    let (rect, scale) = unsafe { (filter.contentRect(), filter.pointPixelScale()) };
    let (width, height) = picture_size(rect.size, f64::from(scale));
    let config = unsafe { SCStreamConfiguration::new() };
    // SAFETY: plain setters on the configuration just made.
    unsafe {
        config.setWidth(width as usize);
        config.setHeight(height as usize);
        config.setShowsCursor(true);
    }
    let handler = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        // SAFETY: as for the shareable content: valid for this call, or
        // null.
        let (image, error) = unsafe { (image.as_ref(), error.as_ref()) };
        let result = match image {
            Some(image) => draw(image).map(|frame| Shot { frame, bounds }),
            None => Err(refused(error)),
        };
        answer(&reply, result);
    });
    // SAFETY: as for the shareable content.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &config,
            Some(&handler),
        );
    }
    Ok(())
}

/// The size of the picture of a display `points` big at `scale` pixels a
/// point: its pixels, scaled down to [`frame::MAX_EDGE`].
fn picture_size(points: CGSize, scale: f64) -> (u32, u32) {
    let pixels = |edge: f64| {
        let pixels = (edge * scale.max(1.0)).round();
        if pixels.is_finite() && pixels >= 1.0 && pixels <= f64::from(u32::MAX) {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "checked to be a whole number inside u32"
            )]
            let pixels = pixels as u32;
            pixels
        } else {
            1
        }
    };
    frame::scaled_size(pixels(points.width), pixels(points.height))
}

/// What a refusal from `ScreenCaptureKit` tells the user.
fn refused(error: Option<&NSError>) -> BackendError {
    match error {
        Some(error) if error.code() == USER_DECLINED => {
            BackendError::Unavailable(guidance(&[Permission::ScreenRecording]))
        }
        Some(error) => BackendError::Failed(format!(
            "macOS's screen capture refused: {}",
            error.localizedDescription()
        )),
        None => BackendError::Failed("macOS's screen capture refused.".to_owned()),
    }
}

/// Draws `image` into an sRGB bitmap with a padding byte after each pixel's
/// red, green and blue, and returns that bitmap.
#[expect(
    unsafe_code,
    reason = "CGBitmapContextCreate draws into a buffer it is given as a pointer"
)]
fn draw(image: &CGImage) -> Result<RawFrame, BackendError> {
    let too_large = || BackendError::Failed("The screenshot is too large.".to_owned());
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let (wide, high) = (
        u32::try_from(width).map_err(|_| too_large())?,
        u32::try_from(height).map_err(|_| too_large())?,
    );
    if width == 0 || height == 0 {
        return Err(FrameError::Empty.into());
    }
    let stride = width.checked_mul(4).ok_or_else(too_large)?;
    let mut bytes = vec![0_u8; stride.checked_mul(height).ok_or_else(too_large)?];
    // SAFETY: a constant CoreGraphics exports.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
        .ok_or_else(|| BackendError::Failed("macOS has no sRGB colour space.".to_owned()))?;
    // SAFETY: `bytes` holds `height` rows of `stride` bytes, the layout
    // asked for, and outlives the context, which is dropped before `bytes`
    // is read.
    let context = unsafe {
        CGBitmapContextCreate(
            bytes.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            8,
            stride,
            Some(&space),
            CGImageAlphaInfo::NoneSkipLast.0,
        )
    }
    .ok_or_else(|| BackendError::Failed("macOS couldn't make a bitmap to draw into.".to_owned()))?;
    let whole = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(f64::from(wide), f64::from(high)),
    );
    CGContext::draw_image(Some(&context), whole, Some(image));
    drop(context);
    Ok(RawFrame {
        format: PixelFormat::Rgbx,
        width: wide,
        height: high,
        stride,
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use objc2_core_foundation::CGSize;

    use super::picture_size;

    #[test]
    fn a_retina_display_is_pictured_from_its_pixels_scaled_down() {
        // A 14-inch MacBook Pro: 1512×982 points, 3024×1964 pixels.
        assert_eq!(picture_size(CGSize::new(1512.0, 982.0), 2.0), (1568, 1018));
    }

    #[test]
    fn a_small_display_is_pictured_at_its_pixels() {
        assert_eq!(picture_size(CGSize::new(1280.0, 800.0), 1.0), (1280, 800));
    }

    #[test]
    fn a_nonsense_size_still_makes_a_picture() {
        assert_eq!(picture_size(CGSize::new(0.0, f64::NAN), 2.0), (1, 1));
    }
}
