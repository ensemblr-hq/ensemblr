//! The pictures in an agent's answers, as a daemon reaches them (ADR
//! 0132). The UIs never fetch or read a picture themselves: each app's
//! daemon asks here, and hands its UI only the files this returns.
//!
//! - [`local`]: a file shows only inside the places a chat reaches, read
//!   as the file it leads to, links and `..` resolved, and only a picture
//!   or a video by its name.
//! - [`fetch`]: a web address is fetched with no cookies and no referrer,
//!   one redirect at a time, each hop checked to be public before it is
//!   asked ([`address`]), and at most a limit of bytes. How much a picture
//!   takes decoded is checked where it is decoded, in the UI
//!   (`ensemblr_ui::bounded_image`).
//! - [`cache`]: what was fetched, one file per address, named by its hash.
//!
//! Which addresses an answer may fetch unasked, and under which setting,
//! is each daemon's to decide; this crate says only how.

pub mod address;
pub mod cache;
pub mod fetch;
pub mod local;
pub mod picture;
pub mod running;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;

/// What went wrong with a picture a daemon tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// There is no such file, or the reference isn't a path or a web
    /// address.
    Missing,
    /// It is larger than the limit.
    TooLarge,
    /// The server didn't send an image, or the file isn't called as a
    /// picture or a video is.
    NotAnImage,
    /// The host is this computer or its local network, which an answer
    /// mustn't make a daemon reach.
    LocalAddress,
    /// The server couldn't be reached, or refused.
    Unreachable,
}
