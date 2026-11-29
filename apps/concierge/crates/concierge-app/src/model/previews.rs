//! What preview a file gets in the Task view, from its name, and the plain
//! parts of making one: the first lines of a text file, and the line under a
//! file's name. Reading and decoding the file is `state::previews`'s.

use std::path::Path;

use concierge_core::OutputChange;

use crate::model::files::FileKind;
use crate::words::tr;

/// How many lines of a text file its card shows.
pub(crate) const SNIPPET_LINES: usize = 6;

/// How many lines of a Markdown file its opened card reads as a document.
pub(crate) const MARKDOWN_LINES: usize = 60;

/// The least a thumbnail covers, in pixels: the largest tile the Task view
/// draws, at twice its size for a high-density screen.
pub(crate) const THUMBNAIL: (u32, u32) = (720, 480);

/// The most of a line a card shows, in characters.
const SNIPPET_WIDTH: usize = 160;

/// The images the decoder reads, besides SVG, which GPUI draws itself.
/// Copy image decodes with the same decoder, so these are the pictures it
/// can put on the clipboard ([`copies_as_image`]).
const RASTER: [&str; 9] = [
    "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "ico",
];

/// Data files that aren't text.
const BINARY_DATA: [&str; 3] = ["db", "sqlite", "parquet"];

/// Documents and spreadsheets that are plain text.
const TEXT_DOCUMENTS: [&str; 6] = ["md", "markdown", "rst", "tex", "csv", "tsv"];

/// The preview a file gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewKind {
    /// A thumbnail of the picture.
    Image,
    /// Its first lines.
    Text,
    /// Its icon, name and size.
    Card,
}

/// Whether Copy image can put the picture at `path` on the clipboard: it
/// decodes it, so not an SVG, which only GPUI draws.
pub(crate) fn copies_as_image(path: &Path) -> bool {
    RASTER.contains(&extension(path).as_str())
}

/// `path`'s extension, in lower case.
fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// Whether the file at `path` is Markdown, which its opened card shows
/// formatted rather than as its source.
pub(crate) fn is_markdown(path: &Path) -> bool {
    matches!(extension(path).as_str(), "md" | "markdown")
}

impl PreviewKind {
    /// The preview the file at `path` gets, from its extension.
    pub(crate) fn of(path: &Path) -> Self {
        let extension = extension(path);
        let extension = extension.as_str();
        match FileKind::of(path) {
            FileKind::Image if extension == "svg" || copies_as_image(path) => Self::Image,
            FileKind::Text | FileKind::Code => Self::Text,
            FileKind::Data if !BINARY_DATA.contains(&extension) => Self::Text,
            FileKind::Document | FileKind::Spreadsheet if TEXT_DOCUMENTS.contains(&extension) => {
                Self::Text
            }
            _ => Self::Card,
        }
    }
}

/// The part of a `width` × `height` picture that a thumbnail keeps, as
/// left, top, width and height. A tile covers its box, so it never shows a
/// picture more than twice as wide as it is high: a wide one keeps its
/// middle at that shape. A picture more than twice as high as it is wide is
/// most often a screenshot of a page, which reads from the top, so it keeps
/// the square at its top.
pub(crate) fn thumbnail_crop(width: u32, height: u32) -> (u32, u32, u32, u32) {
    let (wide, high) = (u64::from(width), u64::from(height));
    let (left, top, wide, high) = if wide > high * 2 {
        ((wide - high * 2) / 2, 0, high * 2, high)
    } else if high > wide * 2 {
        (0, 0, wide, wide)
    } else {
        (0, 0, wide, high)
    };
    let fits = |side: u64| u32::try_from(side).unwrap_or(u32::MAX);
    (fits(left), fits(top), fits(wide), fits(high))
}

/// The size to scale a `width` × `height` picture to so it still covers
/// [`THUMBNAIL`] in its own shape, or its own size when it isn't larger.
pub(crate) fn thumbnail_size(width: u32, height: u32) -> (u32, u32) {
    let (most_width, most_height) = (u64::from(THUMBNAIL.0), u64::from(THUMBNAIL.1));
    let (wide, high) = (u64::from(width), u64::from(height));
    if wide <= most_width || high <= most_height {
        return (width, height);
    }
    // Scale by whichever side shrinks less, so the other still covers.
    let (wide, high) = if most_width * high >= most_height * wide {
        (most_width, (high * most_width).div_ceil(wide))
    } else {
        ((wide * most_height).div_ceil(high), most_height)
    };
    (
        u32::try_from(wide).unwrap_or(width),
        u32::try_from(high).unwrap_or(height),
    )
}

/// The first lines of a text file whose start is `bytes`, tabs as spaces
/// and long lines cut, or `None` when it isn't UTF-8 text.
pub(crate) fn snippet(bytes: &[u8]) -> Option<Vec<String>> {
    Some(
        text_start(bytes)?
            .lines()
            .skip_while(|line| line.trim().is_empty())
            .take(SNIPPET_LINES)
            .map(|line| {
                line.trim_end()
                    .replace('\t', "    ")
                    .chars()
                    .take(SNIPPET_WIDTH)
                    .collect()
            })
            .collect(),
    )
}

/// The start of a Markdown file whose first bytes are `bytes`, its lines
/// whole, and whether the file goes on past it; `cut` says the file is
/// longer than `bytes`, whose last line may then be cut short. `None` when
/// it isn't UTF-8 text.
pub(crate) fn markdown_start(bytes: &[u8], cut: bool) -> Option<(String, bool)> {
    let mut lines: Vec<&str> = text_start(bytes)?
        .lines()
        .skip_while(|line| line.trim().is_empty())
        .collect();
    if cut {
        lines.pop();
    }
    let more = cut || lines.len() > MARKDOWN_LINES;
    lines.truncate(MARKDOWN_LINES);
    Some((lines.join("\n"), more))
}

/// `bytes` as UTF-8 text, up to a character the start may end inside, or
/// `None` when they aren't text.
fn text_start(bytes: &[u8]) -> Option<&str> {
    if bytes.contains(&0) {
        return None;
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text),
        // The start may end inside a character.
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(bytes.get(..error.valid_up_to())?).ok()
        }
        Err(_) => None,
    }
}

/// What reading a file found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Found {
    /// It hasn't been read yet.
    Pending,
    /// It isn't there: deleted since, or made on another Machine.
    Missing,
    /// It is there, this many bytes long.
    Size(u64),
}

/// The line under a file's name: what the Task did to it, its type, and its
/// size once it's known, as in "Created · PNG · 240 KB".
pub(crate) fn file_line(path: &Path, change: Option<OutputChange>, found: Found) -> String {
    let change = change.map(|change| match change {
        OutputChange::Created => tr("timeline-file-created"),
        OutputChange::Changed => tr("timeline-file-changed"),
    });
    let kind = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_uppercase());
    let found = match found {
        Found::Pending => None,
        Found::Missing => Some(tr("timeline-file-missing").to_owned()),
        Found::Size(bytes) => Some(size(bytes)),
    };
    change
        .map(str::to_owned)
        .into_iter()
        .chain(kind)
        .chain(found)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// `bytes` the way a file manager says it: "512 bytes", "2.1 KB", "240 KB",
/// as `concierge` prints it too.
pub(crate) fn size(bytes: u64) -> String {
    concierge_client::readable_size(bytes)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_core::OutputChange;

    use super::{
        Found, MARKDOWN_LINES, PreviewKind, copies_as_image, file_line, is_markdown,
        markdown_start, size, snippet, thumbnail_crop, thumbnail_size,
    };

    #[test]
    fn a_thumbnail_keeps_the_middle_of_a_wide_picture_and_the_top_of_a_tall_one() {
        assert_eq!(thumbnail_crop(700, 30_000), (0, 0, 700, 700));
        assert_eq!(thumbnail_crop(4_000, 1_000), (1_000, 0, 2_000, 1_000));
        assert_eq!(thumbnail_crop(800, 600), (0, 0, 800, 600));
    }

    #[test]
    fn a_thumbnail_shrinks_a_picture_only_as_far_as_still_covers_a_tile() {
        assert_eq!(thumbnail_size(4_000, 3_000), (720, 540));
        assert_eq!(thumbnail_size(4_000, 1_000), (1_920, 480));
        assert_eq!(thumbnail_size(500, 300), (500, 300));
        assert_eq!(thumbnail_size(2_000, 300), (2_000, 300));
    }

    #[test]
    fn pictures_get_thumbnails_and_text_its_first_lines() {
        let kind = |path: &str| PreviewKind::of(Path::new(path));
        assert_eq!(kind("preview.PNG"), PreviewKind::Image);
        assert_eq!(kind("diagram.svg"), PreviewKind::Image);
        assert_eq!(kind("strip.scad"), PreviewKind::Text);
        assert_eq!(kind("notes.md"), PreviewKind::Text);
        assert_eq!(kind("totals.csv"), PreviewKind::Text);
        assert_eq!(kind("config.yaml"), PreviewKind::Text);
        assert_eq!(kind("photo.heic"), PreviewKind::Card);
        assert_eq!(kind("store.sqlite"), PreviewKind::Card);
        assert_eq!(kind("report.docx"), PreviewKind::Card);
        assert_eq!(kind("strip.stl"), PreviewKind::Card);
    }

    #[test]
    fn copy_image_takes_the_pictures_it_decodes_but_not_svg() {
        let copies = |path: &str| copies_as_image(Path::new(path));
        assert!(copies("preview.PNG"));
        assert!(copies("photo.jpeg"));
        assert!(copies("icon.ico"));
        assert!(!copies("diagram.svg"));
        assert!(!copies("photo.heic"));
        assert!(!copies("notes.md"));
    }

    #[test]
    fn a_snippet_is_the_first_lines_without_the_blank_ones_before_them() {
        let lines = snippet(b"\n\n# Title\n\tindented  \nthird\n4\n5\n6\n7\n").unwrap();
        assert_eq!(lines, ["# Title", "    indented", "third", "4", "5", "6"]);
    }

    #[test]
    fn a_snippet_cut_inside_a_character_keeps_what_came_before() {
        let text = "naïve".as_bytes();
        assert_eq!(snippet(&text[..3]).unwrap(), ["na"]);
    }

    #[test]
    fn a_markdown_start_keeps_whole_lines_and_says_when_the_file_goes_on() {
        let (text, more) = markdown_start(b"\n# March\n\n| a | b |\n", false).unwrap();
        assert_eq!(text, "# March\n\n| a | b |");
        assert!(!more);
        // A file read only in part drops the line the read cut short.
        let (text, more) = markdown_start(b"# March\nRevenue gr", true).unwrap();
        assert_eq!((text.as_str(), more), ("# March", true));
        let long = "line\n".repeat(MARKDOWN_LINES + 1);
        let (text, more) = markdown_start(long.as_bytes(), false).unwrap();
        assert_eq!(text.lines().count(), MARKDOWN_LINES);
        assert!(more);
        assert!(is_markdown(Path::new("notes.MD")));
        assert!(!is_markdown(Path::new("totals.csv")));
    }

    #[test]
    fn binary_files_have_no_snippet() {
        assert_eq!(snippet(b"PK\x03\x04\x00\x00"), None);
        assert_eq!(snippet(&[0xff, 0xfe, b'a', b'b']), None);
    }

    #[test]
    fn sizes_read_like_a_file_managers() {
        assert_eq!(size(512), "512 bytes");
        assert_eq!(size(2_140), "2.1 KB");
        assert_eq!(size(240_400), "240 KB");
        assert_eq!(size(9_960), "10 KB");
        assert_eq!(size(999_999), "1.0 MB");
        assert_eq!(size(1_400_000), "1.4 MB");
        assert_eq!(size(3_200_000_000), "3.2 GB");
    }

    #[test]
    fn the_line_under_a_name_says_what_happened_and_how_big_it_is() {
        let path = Path::new("/s/chart.png");
        assert_eq!(
            file_line(path, Some(OutputChange::Created), Found::Size(240_400)),
            "Created · PNG · 240 KB"
        );
        assert_eq!(
            file_line(path, Some(OutputChange::Changed), Found::Pending),
            "Changed · PNG"
        );
        assert_eq!(
            file_line(Path::new("Makefile"), None, Found::Missing),
            "Missing"
        );
    }
}
