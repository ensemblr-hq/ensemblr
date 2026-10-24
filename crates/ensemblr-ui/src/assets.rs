//! The icons the views draw: gpui-kit's default bundle, plus the Lucide
//! file and panel icons it leaves out (ISC licence,
//! `assets/icons/LICENSE-LUCIDE`), the Claude and Codex marks from Lobe
//! Icons (MIT licence, `assets/icons/LICENSE-LOBE-ICONS`), Pi's mark
//! from pi.dev, and Ensemblr's own mark, a trunk branching into three
//! worktrees (the design language, §6 Q8).
//!
//! gpui-kit can also embed the whole Lucide catalog, close to two thousand
//! icons; the app needs thirty more than the default bundle has.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// The icons beyond gpui-kit's default bundle, by the path an `Icon` asks
/// for.
const EXTRA: [(&str, &[u8]); 34] = [
    (
        "icons/ensemblr.svg",
        include_bytes!("../assets/icons/ensemblr.svg"),
    ),
    (
        "icons/claude.svg",
        include_bytes!("../assets/icons/claude.svg"),
    ),
    (
        "icons/codex.svg",
        include_bytes!("../assets/icons/codex.svg"),
    ),
    ("icons/pi.svg", include_bytes!("../assets/icons/pi.svg")),
    (
        "icons/file-archive.svg",
        include_bytes!("../assets/icons/file-archive.svg"),
    ),
    (
        "icons/file-braces.svg",
        include_bytes!("../assets/icons/file-braces.svg"),
    ),
    (
        "icons/file-code.svg",
        include_bytes!("../assets/icons/file-code.svg"),
    ),
    (
        "icons/file-image.svg",
        include_bytes!("../assets/icons/file-image.svg"),
    ),
    (
        "icons/file-music.svg",
        include_bytes!("../assets/icons/file-music.svg"),
    ),
    (
        "icons/file-pen.svg",
        include_bytes!("../assets/icons/file-pen.svg"),
    ),
    (
        "icons/file-scan.svg",
        include_bytes!("../assets/icons/file-scan.svg"),
    ),
    (
        "icons/file-spreadsheet.svg",
        include_bytes!("../assets/icons/file-spreadsheet.svg"),
    ),
    (
        "icons/file-type.svg",
        include_bytes!("../assets/icons/file-type.svg"),
    ),
    (
        "icons/file-video-camera.svg",
        include_bytes!("../assets/icons/file-video-camera.svg"),
    ),
    (
        "icons/house.svg",
        include_bytes!("../assets/icons/house.svg"),
    ),
    (
        "icons/panel-left.svg",
        include_bytes!("../assets/icons/panel-left.svg"),
    ),
    (
        "icons/panel-right.svg",
        include_bytes!("../assets/icons/panel-right.svg"),
    ),
    (
        "icons/paperclip.svg",
        include_bytes!("../assets/icons/paperclip.svg"),
    ),
    (
        "icons/presentation.svg",
        include_bytes!("../assets/icons/presentation.svg"),
    ),
    ("icons/pin.svg", include_bytes!("../assets/icons/pin.svg")),
    (
        "icons/pin-off.svg",
        include_bytes!("../assets/icons/pin-off.svg"),
    ),
    (
        "icons/pencil.svg",
        include_bytes!("../assets/icons/pencil.svg"),
    ),
    (
        "icons/folder-input.svg",
        include_bytes!("../assets/icons/folder-input.svg"),
    ),
    (
        "icons/trash.svg",
        include_bytes!("../assets/icons/trash.svg"),
    ),
    (
        "icons/message-circle-question-mark.svg",
        include_bytes!("../assets/icons/message-circle-question-mark.svg"),
    ),
    (
        "icons/sticky-note.svg",
        include_bytes!("../assets/icons/sticky-note.svg"),
    ),
    (
        "icons/keyboard.svg",
        include_bytes!("../assets/icons/keyboard.svg"),
    ),
    (
        "icons/app-window.svg",
        include_bytes!("../assets/icons/app-window.svg"),
    ),
    ("icons/plug.svg", include_bytes!("../assets/icons/plug.svg")),
    (
        "icons/folder-plus.svg",
        include_bytes!("../assets/icons/folder-plus.svg"),
    ),
    (
        "icons/folder-search.svg",
        include_bytes!("../assets/icons/folder-search.svg"),
    ),
    (
        "icons/image.svg",
        include_bytes!("../assets/icons/image.svg"),
    ),
    (
        "icons/shield.svg",
        include_bytes!("../assets/icons/shield.svg"),
    ),
    ("icons/lock.svg", include_bytes!("../assets/icons/lock.svg")),
];

/// gpui-kit's default assets, with the extra icons in front.
#[derive(Debug)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match EXTRA.iter().find(|(extra, _)| *extra == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut found = gpui::assets::Assets.list(path)?;
        found.extend(
            EXTRA
                .iter()
                .filter(|(extra, _)| extra.starts_with(path))
                .map(|(extra, _)| SharedString::from(*extra)),
        );
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    use super::{Assets, EXTRA};

    #[test]
    fn every_extra_icon_loads_and_the_default_bundle_still_does() {
        for (path, _) in EXTRA {
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
        assert!(Assets.load("icons/file-text.svg").unwrap().is_some());
    }
}
