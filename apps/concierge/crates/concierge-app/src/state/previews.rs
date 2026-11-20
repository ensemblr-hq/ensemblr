//! [`Previews`]: the previews of the files a Task view shows, made off the
//! main thread as its rows ask for them. A picture gets a thumbnail, a text
//! file its first lines, and every file its size.
//!
//! The UI reads the files itself: they are on this machine, the daemon
//! named them, and making a picture small enough to show is presentation
//! (ADR 0031).

use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor, Read as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    AppContext as _, Context, DevicePixels, RenderImage, SharedString, SvgRenderer, SvgSize, Task,
    size,
};
use image::{Frame, ImageReader, Limits};

use crate::desktop::open_plain_file;
use crate::model::previews::{
    Found, PreviewKind, THUMBNAIL, is_markdown, markdown_start, snippet, thumbnail_crop,
    thumbnail_size,
};

/// The largest file a preview reads, in bytes. A larger one shows its card.
const LARGEST: u64 = 64 * 1024 * 1024;

/// The most memory decoding one picture may take, in bytes.
const DECODING: u64 = 256 * 1024 * 1024;

/// How much of a text file is read for its first lines.
const SNIPPET_BYTES: u64 = 8 * 1024;

/// How much of a Markdown file is read to show formatted: as much as a
/// `TextView` parses at once, so the history measures the opened card at
/// its full height the first time it draws it.
const MARKDOWN_BYTES: u64 = 4 * 1024;

/// A file's preview, once made.
#[derive(Clone)]
pub(crate) struct Preview {
    /// Whether the file is there, and its size.
    pub(crate) found: Found,
    /// What there is to show of it.
    pub(crate) content: Content,
}

/// What a preview shows of its file.
#[derive(Clone)]
pub(crate) enum Content {
    /// A thumbnail, in the BGRA GPUI draws.
    Image(Arc<RenderImage>),
    /// The first lines.
    Text(Vec<String>),
    /// The start of a Markdown file, its lines whole, to read formatted,
    /// and whether the file goes on past it.
    Markdown { text: SharedString, more: bool },
    /// Nothing more than the card: the kind of file gets no preview, or it
    /// couldn't be read as its kind.
    Nothing,
}

/// One file's preview, as of one revision of it.
struct Slot {
    revision: usize,
    /// The last one made, which stays on screen while a newer one is made.
    preview: Option<Preview>,
    _making: Task<()>,
}

/// The previews of one Task's files.
pub(crate) struct Previews {
    slots: HashMap<PathBuf, Slot>,
}

impl Previews {
    pub(crate) fn new(cx: &mut Context<'_, Self>) -> Self {
        // GPUI keeps a picture it drew until it's told to drop it.
        cx.on_release(|previews, cx| {
            for image in previews
                .slots
                .drain()
                .filter_map(|(_, slot)| image_of(slot.preview))
            {
                cx.drop_image(image, None);
            }
        })
        .detach();
        Self {
            slots: HashMap::new(),
        }
    }

    /// The preview of `path` as of whichever revision was last made, for a
    /// file that may also be an Output, such as an Attachment Claude
    /// changed. Starts making one when there's none.
    pub(crate) fn latest(&mut self, path: &Path, cx: &mut Context<'_, Self>) -> Option<Preview> {
        if !self.slots.contains_key(path) {
            self.make(path.to_path_buf(), 0, cx);
        }
        self.slots.get(path).and_then(|slot| slot.preview.clone())
    }

    /// The preview of `path` as of its `revision`, the number of times the
    /// Task created or changed it. Starts making one when there's none, or
    /// only an older revision's, which shows until the new one is made.
    pub(crate) fn get(
        &mut self,
        path: &Path,
        revision: usize,
        cx: &mut Context<'_, Self>,
    ) -> Option<Preview> {
        if self
            .slots
            .get(path)
            .is_none_or(|slot| slot.revision != revision)
        {
            self.make(path.to_path_buf(), revision, cx);
        }
        self.slots.get(path).and_then(|slot| slot.preview.clone())
    }

    /// The last preview made of `path`, if any, without starting one: for a
    /// tile a folded grid doesn't show.
    pub(crate) fn peek(&self, path: &Path) -> Option<Preview> {
        self.slots.get(path).and_then(|slot| slot.preview.clone())
    }

    /// Makes the preview of `path` again, as of the revision it has, when
    /// the file went or came back. The old one shows until it's made.
    pub(crate) fn refresh(&mut self, path: &Path, cx: &mut Context<'_, Self>) {
        if let Some(revision) = self.slots.get(path).map(|slot| slot.revision) {
            self.make(path.to_path_buf(), revision, cx);
        }
    }

    fn make(&mut self, path: PathBuf, revision: usize, cx: &mut Context<'_, Self>) {
        let svg = cx.svg_renderer();
        let read = path.clone();
        let made = cx.background_spawn(async move { preview(&read, &svg) });
        let filed = path.clone();
        let making = cx.spawn(async move |this, cx| {
            let made = made.await;
            let _gone = this.update(cx, |this, cx| {
                if let Some(slot) = this
                    .slots
                    .get_mut(&filed)
                    .filter(|slot| slot.revision == revision)
                {
                    if let Some(old) = image_of(slot.preview.replace(made)) {
                        cx.drop_image(old, None);
                    }
                    cx.notify();
                }
            });
        });
        let shown = self.slots.remove(&path).and_then(|slot| slot.preview);
        self.slots.insert(
            path,
            Slot {
                revision,
                preview: shown,
                _making: making,
            },
        );
    }
}

/// The thumbnail in `preview`, if it has one.
fn image_of(preview: Option<Preview>) -> Option<Arc<RenderImage>> {
    match preview?.content {
        Content::Image(image) => Some(image),
        Content::Text(_) | Content::Markdown { .. } | Content::Nothing => None,
    }
}

/// Why a file has no thumbnail or first lines.
#[derive(Debug, thiserror::Error)]
enum Unreadable {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error("not an SVG GPUI can draw: {0}")]
    Svg(String),
    #[error("not text")]
    NotText,
}

/// The preview of the file at `path`, as it is now.
fn preview(path: &Path, svg: &SvgRenderer) -> Preview {
    let metadata = match fs::metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            tracing::debug!(path = %path.display(), %error, "no file to preview");
            return Preview {
                found: Found::Missing,
                content: Content::Nothing,
            };
        }
    };
    let found = Found::Size(metadata.len());
    if !metadata.is_file() || metadata.len() > LARGEST {
        return Preview {
            found,
            content: Content::Nothing,
        };
    }
    let content = match PreviewKind::of(path) {
        PreviewKind::Image => thumbnail(path, svg).map(Content::Image),
        PreviewKind::Text if is_markdown(path) => start_of_markdown(path, metadata.len()),
        PreviewKind::Text => first_lines(path).map(Content::Text),
        PreviewKind::Card => Ok(Content::Nothing),
    };
    Preview {
        found,
        content: content.unwrap_or_else(|error| {
            tracing::debug!(path = %path.display(), %error, "couldn't preview a file");
            Content::Nothing
        }),
    }
}

/// The picture at `path`, made small enough to show.
fn thumbnail(path: &Path, svg: &SvgRenderer) -> Result<Arc<RenderImage>, Unreadable> {
    let bytes = read_at_most(path, LARGEST)?;
    let is_svg = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"));
    if is_svg {
        let width = DevicePixels(i32::try_from(THUMBNAIL.0).unwrap_or(i32::MAX));
        let parsed = svg
            .parse_svg(&bytes)
            .map_err(|error| Unreadable::Svg(error.to_string()))?;
        return svg
            .render_parsed(&parsed, SvgSize::Size(size(width, width)))
            .map_err(|error| Unreadable::Svg(error.to_string()));
    }
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(DECODING);
    reader.limits(limits);
    let picture = reader.decode()?;
    let (left, top, wide, high) = thumbnail_crop(picture.width(), picture.height());
    let (width, height) = thumbnail_size(wide, high);
    let mut pixels = picture
        .crop_imm(left, top, wide, high)
        .thumbnail_exact(width, height)
        .into_rgba8();
    // GPUI draws BGRA.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

/// The plain file at `path`, refused past `largest` bytes: a file that grew
/// after it was looked at is cut off before it fills memory.
fn read_at_most(path: &Path, largest: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    open_plain_file(path)?
        .take(largest + 1)
        .read_to_end(&mut bytes)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > largest {
        return Err(io::Error::new(
            io::ErrorKind::FileTooLarge,
            "it grew too large to preview",
        ));
    }
    Ok(bytes)
}

/// The first lines of the text file at `path`.
fn first_lines(path: &Path) -> Result<Vec<String>, Unreadable> {
    let mut start = Vec::new();
    open_plain_file(path)?
        .take(SNIPPET_BYTES)
        .read_to_end(&mut start)?;
    snippet(&start).ok_or(Unreadable::NotText)
}

/// The start of the Markdown file at `path`, `len` bytes long.
fn start_of_markdown(path: &Path, len: u64) -> Result<Content, Unreadable> {
    let mut start = Vec::new();
    open_plain_file(path)?
        .take(MARKDOWN_BYTES)
        .read_to_end(&mut start)?;
    let (text, more) = markdown_start(&start, len > MARKDOWN_BYTES).ok_or(Unreadable::NotText)?;
    Ok(Content::Markdown {
        text: text.into(),
        more,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use gpui::{AppContext as _, TestAppContext};
    use image::{Rgba, RgbaImage};

    use super::{Content, Previews};
    use crate::model::previews::Found;

    #[gpui::test]
    fn a_picture_gets_a_thumbnail_and_a_markdown_file_its_start(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let picture = directory.path().join("chart.png");
        RgbaImage::from_pixel(1_600, 900, Rgba([200, 80, 20, 255]))
            .save(&picture)
            .unwrap();
        let notes = directory.path().join("notes.md");
        fs::write(&notes, "# March\n\nTotal: €1,419.12\n").unwrap();
        let previews = cx.new(Previews::new);

        // Nothing until it's made.
        let first = previews.update(cx, |previews, cx| previews.get(&picture, 1, cx));
        assert!(first.is_none());
        previews.update(cx, |previews, cx| previews.get(&notes, 1, cx));
        cx.run_until_parked();

        let picture = previews
            .update(cx, |previews, cx| previews.get(&picture, 1, cx))
            .unwrap();
        let Content::Image(thumbnail) = picture.content else {
            panic!("no thumbnail");
        };
        let size = thumbnail.size(0);
        assert_eq!((size.width.0, size.height.0), (854, 480));
        let notes = previews
            .update(cx, |previews, cx| previews.get(&notes, 1, cx))
            .unwrap();
        assert!(matches!(notes.found, Found::Size(_)));
        let Content::Markdown { text, more } = notes.content else {
            panic!("no Markdown");
        };
        assert_eq!(text.as_ref(), "# March\n\nTotal: €1,419.12");
        assert!(!more);
    }

    #[gpui::test]
    fn a_changed_file_is_previewed_again_and_a_missing_one_says_so(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let notes = directory.path().join("notes.txt");
        fs::write(&notes, "first").unwrap();
        let previews = cx.new(Previews::new);
        previews.update(cx, |previews, cx| previews.get(&notes, 1, cx));
        cx.run_until_parked();

        fs::write(&notes, "second").unwrap();
        // The old preview shows while the new one is made.
        let stale = previews
            .update(cx, |previews, cx| previews.get(&notes, 2, cx))
            .unwrap();
        assert!(matches!(stale.content, Content::Text(lines) if lines == ["first"]));
        cx.run_until_parked();
        let fresh = previews
            .update(cx, |previews, cx| previews.get(&notes, 2, cx))
            .unwrap();
        assert!(matches!(fresh.content, Content::Text(lines) if lines == ["second"]));

        let gone = directory.path().join("gone.png");
        previews.update(cx, |previews, cx| previews.get(&gone, 1, cx));
        cx.run_until_parked();
        let gone = previews
            .update(cx, |previews, cx| previews.get(&gone, 1, cx))
            .unwrap();
        assert_eq!(gone.found, Found::Missing);
    }

    #[gpui::test]
    fn a_refreshed_preview_finds_a_file_that_went_and_came_back(cx: &mut TestAppContext) {
        let directory = tempfile::tempdir().unwrap();
        let notes = directory.path().join("notes.txt");
        fs::write(&notes, "first").unwrap();
        let previews = cx.new(Previews::new);
        previews.update(cx, |previews, cx| previews.get(&notes, 1, cx));
        cx.run_until_parked();

        fs::remove_file(&notes).unwrap();
        previews.update(cx, |previews, cx| previews.refresh(&notes, cx));
        cx.run_until_parked();
        let gone = previews
            .update(cx, |previews, cx| previews.get(&notes, 1, cx))
            .unwrap();
        assert_eq!(gone.found, Found::Missing);

        fs::write(&notes, "back").unwrap();
        previews.update(cx, |previews, cx| previews.refresh(&notes, cx));
        cx.run_until_parked();
        let back = previews
            .update(cx, |previews, cx| previews.get(&notes, 1, cx))
            .unwrap();
        assert!(matches!(back.content, Content::Text(lines) if lines == ["back"]));
    }
}
