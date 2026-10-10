//! What preview a file gets in the Task view, from its name, and the plain
//! parts of making one: the first lines of a text file, and the line under a
//! file's name. Reading and decoding the file is `state::previews`'s.

use std::path::Path;

use concierge_core::OutputChange;

use crate::model::files::FileKind;

/// How many lines of a text file its card shows.
pub(crate) const SNIPPET_LINES: usize = 6;

/// The least a thumbnail covers, in pixels: the largest tile the Task view
/// draws, at twice its size for a high-density screen.
pub(crate) const THUMBNAIL: (u32, u32) = (720, 480);

/// The most of a line a card shows, in characters.
const SNIPPET_WIDTH: usize = 160;

/// The images the decoder reads, besides SVG, which GPUI draws itself.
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

impl PreviewKind {
    /// The preview the file at `path` gets, from its extension.
    pub(crate) fn of(path: &Path) -> Self {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        let extension = extension.as_str();
        match FileKind::of(path) {
            FileKind::Image if extension == "svg" || RASTER.contains(&extension) => Self::Image,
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
    if bytes.contains(&0) {
        return None;
    }
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        // The start may end inside a character.
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(bytes.get(..error.valid_up_to())?).ok()?
        }
        Err(_) => return None,
    };
    Some(
        text.lines()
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
        OutputChange::Created => "Created",
        OutputChange::Changed => "Changed",
    });
    let kind = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_uppercase());
    let found = match found {
        Found::Pending => None,
        Found::Missing => Some("Missing".to_owned()),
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

/// `bytes` the way a file manager says it: "512 bytes", "2.1 KB", "240 KB".
pub(crate) fn size(bytes: u64) -> String {
    const UNITS: [(u128, &str); 4] = [
        (1_000, "KB"),
        (1_000_000, "MB"),
        (1_000_000_000, "GB"),
        (1_000_000_000_000, "TB"),
    ];
    if bytes < 1_000 {
        return format!("{bytes} bytes");
    }
    let bytes = u128::from(bytes);
    UNITS
        .iter()
        .enumerate()
        .find_map(|(n, &(scale, unit))| {
            // Rounded half up, to tenths under ten and to wholes above.
            let tenths = (bytes * 10 + scale / 2) / scale;
            let whole = (bytes + scale / 2) / scale;
            if tenths < 100 {
                Some(format!("{}.{} {unit}", tenths / 10, tenths % 10))
            } else if whole < 1_000 || n + 1 == UNITS.len() {
                Some(format!("{whole} {unit}"))
            } else {
                None
            }
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use concierge_core::OutputChange;

    use super::{Found, PreviewKind, file_line, size, snippet, thumbnail_crop, thumbnail_size};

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
