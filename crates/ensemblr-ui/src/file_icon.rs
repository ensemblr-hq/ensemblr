//! The icon for a file or folder, from its name, in colour: Material Icon
//! Theme's, from its 5.40.0 release (MIT,
//! `assets/file-icons/LICENSE-MATERIAL-ICON-THEME`, ADR 0153). Both apps
//! draw a file through this: Ensemblr's file tree, Go to File, diff header
//! and attachments, and the timeline's chips and file grid in both.
//!
//! A file's exact name wins over a prefix, and a prefix over its extension
//! when the name ends in what that prefix's files do ([`Ends`]): `README.md`
//! is a readme, `copying.rs` is Rust. Of its extensions the longest known one
//! wins, so `index.d.ts` can read apart from `index.ts`. Names compare
//! without case. Anything unknown is a plain file.
//!
//! GPUI's `svg()` paints a single colour, and `img()` rasterizes an SVG at
//! twice its own size and resamples it, which blurs a 14 px icon. So each
//! icon is rasterized here once at its exact size in device pixels, for the
//! theme's light or dark variant, kept, and drawn one to one.

mod table;

use std::collections::HashMap;
use std::sync::Arc;

use gpui::assets::IconName;
use gpui::{
    AnyElement, App, DevicePixels, Global, Hsla, ImageCacheError, ImageSource, Img,
    IntoElement as _, Pixels, RenderImage, Styled as _, SvgSize, img, size,
};
use gpui_component::{ActiveTheme as _, Icon};

use table::{EXTENSIONS, FOLDERS, NAMES, PREFIXES, SVGS};

/// The plain file, for any name the tables don't know.
const FILE: &str = "file";

/// A folder with no icon of its own, closed and open.
const FOLDER: (&str, &str) = ("folder", "folder-open");

/// One of Material Icon Theme's icons, by its name there: `rust`,
/// `folder-src-open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FileIcon(&'static str);

impl FileIcon {
    /// The icon's name in Material Icon Theme.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }

    /// The icon `side` wide and tall, in its own colours. It stays the same
    /// size whatever the text around it.
    #[must_use]
    pub fn render(self, side: Pixels) -> Img {
        img(ImageSource::Custom(Arc::new(move |window, cx| {
            let light = !cx.theme().is_dark();
            Some(raster(
                self,
                device_side(side, window.scale_factor()),
                light,
                cx,
            ))
        })))
        .size(side)
        .flex_none()
    }

    /// The SVG drawn for the light theme (`light`) or the dark one, or `None`
    /// for a name the tables don't hold. An icon with no light variant draws
    /// its one SVG in both.
    fn svg(self, light: bool) -> Option<&'static [u8]> {
        let (_, dark, light_svg) = SVGS.iter().find(|(name, _, _)| *name == self.0)?;
        Some(light_svg.filter(|_| light).unwrap_or(*dark))
    }
}

/// A glyph a row shows for an item: one of the UI's own icons, drawn in the
/// tint around it, or a file type's, drawn in its own colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Glyph {
    /// One of the UI's icons.
    Icon(IconName),
    /// A file type's icon.
    File(FileIcon),
    /// One of the UI's own drawings by its asset path, `icons/linear.svg`,
    /// for what no icon set has: drawn in the tint around it.
    Svg(&'static str),
}

impl From<IconName> for Glyph {
    fn from(icon: IconName) -> Self {
        Self::Icon(icon)
    }
}

impl From<gpui_component::IconName> for Glyph {
    fn from(icon: gpui_component::IconName) -> Self {
        Self::Icon(icon.into())
    }
}

impl From<FileIcon> for Glyph {
    fn from(icon: FileIcon) -> Self {
        Self::File(icon)
    }
}

impl Glyph {
    /// The glyph `side` wide and tall: a UI icon in `tint`, a file type's in
    /// its own colours.
    #[must_use]
    pub fn render(self, side: Pixels, tint: Hsla) -> AnyElement {
        match self {
            Self::Icon(icon) => Icon::new(icon)
                .size(side)
                .flex_none()
                .text_color(tint)
                .into_any_element(),
            Self::File(icon) => icon.render(side).into_any_element(),
            Self::Svg(path) => Icon::default()
                .path(path)
                .size(side)
                .flex_none()
                .text_color(tint)
                .into_any_element(),
        }
    }
}

/// Every icon drawn so far, by its name, whether the theme was light, and
/// its side in device pixels.
#[derive(Default)]
struct Rasters(HashMap<(&'static str, bool, i32), Arc<RenderImage>>);

impl Global for Rasters {}

/// A side of `side` on a display of `scale`, in whole device pixels.
#[expect(
    clippy::cast_possible_truncation,
    reason = "an icon's side is a few dozen device pixels"
)]
fn device_side(side: Pixels, scale: f32) -> DevicePixels {
    DevicePixels((side.as_f32() * scale).round() as i32)
}

/// `icon` rasterized `side` wide and tall for the light theme or the dark
/// one: the one `cx` kept from before, else a new one, kept there. Fails
/// when the icon has no SVG or it can't be rendered.
fn raster(
    icon: FileIcon,
    side: DevicePixels,
    light: bool,
    cx: &mut App,
) -> Result<Arc<RenderImage>, ImageCacheError> {
    let key = (icon.0, light, side.0);
    if let Some(image) = cx.default_global::<Rasters>().0.get(&key) {
        return Ok(image.clone());
    }
    let Some(bytes) = icon.svg(light) else {
        return Err(ImageCacheError::Asset(
            format!("no SVG for the file icon {}", icon.0).into(),
        ));
    };
    let renderer = cx.svg_renderer();
    let image = renderer
        .parse_svg(bytes)
        .and_then(|svg| renderer.render_parsed(&svg, SvgSize::Size(size(side, side))))
        .inspect_err(|error| tracing::warn!(icon = icon.0, %error, "a file icon didn't draw"))?;
    cx.default_global::<Rasters>().0.insert(key, image.clone());
    Ok(image)
}

/// The icon in `table` whose keys hold `key`.
fn find(table: &[(&[&str], &'static str)], key: &str) -> Option<FileIcon> {
    table
        .iter()
        .find(|(keys, _)| keys.contains(&key))
        .map(|(_, icon)| FileIcon(icon))
}

/// The icon for a file named `name` (its last path component).
#[must_use]
pub fn file(name: &str) -> FileIcon {
    let name = name.to_ascii_lowercase();
    if let Some(icon) = find(NAMES, &name) {
        return icon;
    }
    // The last extension, if the tables know it: a prefix yields to it
    // unless its files end so.
    let last = name
        .rsplit_once('.')
        .filter(|(stem, extension)| !stem.is_empty() && find(EXTENSIONS, extension).is_some())
        .map(|(_, extension)| extension);
    let prefixed = PREFIXES.iter().find(|(prefix, _, ends)| {
        starts_a_word(&name, prefix) && last.is_none_or(|extension| ends.allow(extension))
    });
    if let Some((_, icon, _)) = prefixed {
        return FileIcon(icon);
    }
    // Each dot after the first character starts a longer extension than the
    // next: `index.d.ts` is tried as `d.ts`, then `ts`. A leading dot starts
    // a name, not an extension: `.bashrc` has none.
    let extension = name
        .char_indices()
        .skip(1)
        .filter(|(_, c)| *c == '.')
        .find_map(|(at, _)| name.get(at + 1..).and_then(|rest| find(EXTENSIONS, rest)));
    if let Some(icon) = extension {
        return icon;
    }
    FileIcon(FILE)
}

/// Whether `name` starts with `prefix` as a word: `LICENSE-APACHE` and
/// `license.txt` do, `licensekey.tsx` doesn't.
fn starts_a_word(name: &str, prefix: &str) -> bool {
    const BREAKS: [char; 3] = ['.', '-', '_'];
    name.strip_prefix(prefix)
        .is_some_and(|rest| prefix.ends_with(BREAKS) || rest.is_empty() || rest.starts_with(BREAKS))
}

/// What a prefix's names may end in and keep its icon. A name ending in
/// any other extension the tables know takes that extension's icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// Prose: `README.md`, `LICENSE.txt`; `LICENSE-APACHE` has no extension.
    Prose,
    /// A tool's config: `vite.config.ts`, `tsconfig.build.json`.
    Config,
}

impl Ends {
    /// Whether a name of this kind may end in `extension`.
    fn allow(self, extension: &str) -> bool {
        let allowed: &[&str] = match self {
            Self::Prose => &["md", "markdown", "txt", "rst", "adoc"],
            Self::Config => &[
                "json", "jsonc", "json5", "js", "mjs", "cjs", "ts", "mts", "cts", "yaml", "yml",
                "toml",
            ],
        };
        allowed.contains(&extension)
    }
}

/// The icon for the file at `path`, from its last component.
#[must_use]
pub fn file_at(path: &std::path::Path) -> FileIcon {
    path.file_name()
        .and_then(|name| name.to_str())
        .map_or(FileIcon(FILE), file)
}

/// The icon for a folder named `name`: its own if it has one, else a plain
/// folder, open or closed.
#[must_use]
pub fn folder(name: &str, open: bool) -> FileIcon {
    let name = name.to_ascii_lowercase();
    let (closed, opened) = FOLDERS
        .iter()
        .find(|(keys, _)| keys.contains(&name.as_str()))
        .map_or(FOLDER, |(_, icons)| *icons);
    FileIcon(if open { opened } else { closed })
}

/// The icon for the folder at `path`, from its last component.
#[must_use]
pub fn folder_at(path: &std::path::Path, open: bool) -> FileIcon {
    let name = path.file_name().and_then(|name| name.to_str());
    folder(name.unwrap_or_default(), open)
}

#[cfg(test)]
mod tests;
