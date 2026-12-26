//! Where an answer's pictures come from: a [`Resolver`] the app supplies.
//! The renderer never touches the network or the file system to decide
//! what to show (ADR 0132): it asks the resolver what a reference shows as,
//! and draws only the files the resolver hands back.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use crate::words::msg;
use ensemblr_lang::Msg;
use gpui::{App, SharedString};

/// What a reference in an answer shows as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Media {
    /// A file the UI may draw or open: a picture, a video, or a picture the
    /// app fetched into its cache.
    File {
        /// Where it is.
        path: PathBuf,
        /// A video's poster frame, when the app has one.
        poster: Option<PathBuf>,
        /// A video's length, when known.
        duration: Option<Duration>,
    },
    /// Something the app didn't show: a placeholder names it and says why.
    Blocked {
        /// The file's name for a path, the host for a web address.
        name: SharedString,
        /// Why, in plain words.
        reason: SharedString,
        /// Whether *Load image* can fetch it once: a web address.
        load: bool,
    },
    /// Not known yet: asked again in a moment.
    Pending,
    /// A link to a known video or page host, as a card.
    LinkCard {
        /// The page's title.
        title: SharedString,
        /// Its thumbnail, a file the app fetched, when it has one.
        thumbnail: Option<PathBuf>,
        /// The host, as the card names it.
        host: SharedString,
        /// The address the card opens.
        url: SharedString,
    },
    /// A link that gets no card: shown as the link it is.
    Link,
}

impl Media {
    /// The placeholder of a picture `reference` names that couldn't be asked
    /// about: `reason` says so, and it isn't loaded.
    #[must_use]
    pub fn unasked(reference: &str, reason: impl Into<SharedString>) -> Self {
        Self::Blocked {
            name: name_of(reference).into(),
            reason: reason.into(),
            load: false,
        }
    }

    /// A file with no poster or length.
    #[must_use]
    pub fn file(path: impl Into<PathBuf>) -> Self {
        Self::File {
            path: path.into(),
            poster: None,
            duration: None,
        }
    }
}

/// What the resolver answers, now or later, on the UI's thread.
pub type Resolving = Pin<Box<dyn Future<Output = Media>>>;

/// What a press opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened<'a> {
    /// A picture, in the system's viewer.
    Picture(&'a Path),
    /// A video, in the system's player.
    Video(&'a Path),
    /// A page or a video on the web, in the browser.
    Page(&'a str),
}

/// Where an answer's pictures come from, and what opens them. The app
/// supplies one per chat; Concierge's asks its daemon.
pub trait Resolver: Send + Sync + 'static {
    /// What its answers are cached under, such as the chat's id: the same
    /// reference in another chat is asked again.
    fn scope(&self) -> SharedString;

    /// What `reference`, as the answer wrote it, shows as; `link` when it
    /// is a link alone on its line rather than a picture.
    fn resolve(&self, reference: &str, link: bool, cx: &mut App) -> Resolving;

    /// Fetches the picture at `url` once: the user pressed *Load image*.
    fn load_once(&self, url: &str, cx: &mut App) -> Resolving;

    /// What the picture the tool call `call` read shows as: the image its
    /// result returned, when the app kept it, or else the file at `path`,
    /// under the same rules as an answer's picture. An app that keeps no
    /// result images answers for `path` alone.
    fn resolve_read(&self, call: &str, path: &str, cx: &mut App) -> Resolving {
        let _ = call;
        self.resolve(path, false, cx)
    }

    /// What `reference` shows as without asking, when the resolver knows
    /// at once.
    fn known(&self, _reference: &str, _link: bool) -> Option<Media> {
        None
    }

    /// Opens what the user pressed: a picture in the system's viewer, a
    /// video in its player, a page in the browser.
    fn open(&self, opened: Opened<'_>, cx: &mut App) {
        match opened {
            // Only a file called as a picture or a video goes to the
            // system's app: never a script, whatever an answer names it.
            Opened::Picture(path) | Opened::Video(path) => {
                if let Some(file) = openable_file(path) {
                    cx.open_with_system(&file);
                }
            }
            Opened::Page(url) if is_web(url) => cx.open_url(url),
            Opened::Page(_) => {}
        }
    }
}

/// The resolver of a view that has none, such as a preview: every
/// picture shows its placeholder.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoMedia;

/// What [`NoMedia`]'s placeholders say.
pub const NOT_SHOWN: Msg = msg("ui-markdown-media-not-shown");

impl Resolver for NoMedia {
    fn scope(&self) -> SharedString {
        SharedString::new_static("none")
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let media = self.known(reference, link).unwrap_or(Media::Link);
        Box::pin(std::future::ready(media))
    }

    fn load_once(&self, url: &str, cx: &mut App) -> Resolving {
        self.resolve(url, false, cx)
    }

    fn known(&self, reference: &str, link: bool) -> Option<Media> {
        Some(if link {
            Media::Link
        } else {
            Media::Blocked {
                name: name_of(reference).into(),
                reason: NOT_SHOWN.into(),
                load: false,
            }
        })
    }
}

impl fmt::Debug for dyn Resolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolver")
            .field("scope", &self.scope())
            .finish()
    }
}

/// What a placeholder names `reference` by: a web address's host, a
/// path's file name.
#[must_use]
pub fn name_of(reference: &str) -> String {
    if let Some(rest) = web_rest(reference) {
        return rest
            .split(['/', '?', '#'])
            .next()
            .unwrap_or(rest)
            .to_owned();
    }
    let path = reference.strip_prefix("file://").unwrap_or(reference);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    path.rsplit('/')
        .find(|part| !part.is_empty())
        .unwrap_or(path)
        .to_owned()
}

/// Whether `reference` is a web address.
#[must_use]
pub fn is_web(reference: &str) -> bool {
    web_rest(reference).is_some()
}

/// `reference` after its `http://` or `https://`, any case.
fn web_rest(reference: &str) -> Option<&str> {
    ["https://", "http://"].iter().find_map(|scheme| {
        reference
            .get(..scheme.len())
            .filter(|start| start.eq_ignore_ascii_case(scheme))
            .and_then(|_| reference.get(scheme.len()..))
    })
}

/// What the system's own app may open from an answer: pictures and videos.
/// SVG shows in the answer but never opens, since a browser runs its
/// scripts.
const OPENABLE: [&str; 16] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "tif", "tiff", "avif", "heic", "mp4", "mov",
    "m4v", "webm", "mkv",
];

/// The file `path` leads to now, when it may go to the system's app: a
/// regular file whose own name, links followed, is a picture's or a
/// video's. Checked at the press, not when the answer resolved, since an
/// agent may have swapped the file for a link to a script since.
#[must_use]
pub(crate) fn openable_file(path: &Path) -> Option<PathBuf> {
    let file = std::fs::canonicalize(path).ok()?;
    (file.is_file() && openable(&file)).then_some(file)
}

/// Whether `path` may go to the system's app.
#[must_use]
pub(crate) fn openable(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            OPENABLE
                .iter()
                .any(|openable| openable.eq_ignore_ascii_case(extension))
        })
}
