//! The marks of the programs a Task runs on (ADR 0087, ADR 0089): Claude's
//! and Codex's, from Lobe Icons (`assets/icons/LICENSE-LOBE-ICONS`), each
//! drawn in its brand's colour, and Pi's, the black-and-white mark pi.dev
//! uses as its icon, drawn in the text colour around it.

use concierge_core::Harness;
use gpui::{Hsla, Styled as _, rgb};
use gpui_component::Icon;

/// Claude's terracotta, as Anthropic gives it.
const CLAUDE: u32 = 0x00d9_7757;

/// The middle of the blue Codex's own mark fades through.
const CODEX: u32 = 0x005a_6fff;

/// The asset path of `harness`'s mark.
const fn mark_path(harness: Harness) -> &'static str {
    match harness {
        Harness::ClaudeCode => "icons/claude.svg",
        Harness::Codex => "icons/codex.svg",
        Harness::Pi => "icons/pi.svg",
    }
}

/// `harness`'s mark, in its brand's colour.
pub(crate) fn harness_mark(harness: Harness) -> Icon {
    let colour = match harness {
        Harness::ClaudeCode => Some(CLAUDE),
        Harness::Codex => Some(CODEX),
        Harness::Pi => None,
    };
    let mark = Icon::empty().path(mark_path(harness));
    match colour {
        Some(colour) => mark.text_color(Hsla::from(rgb(colour))),
        None => mark,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::Harness;
    use gpui::AssetSource as _;

    use super::mark_path;
    use crate::ui::assets::Assets;

    #[test]
    fn every_harness_has_a_mark_the_app_bundles() {
        for harness in Harness::ALL {
            let path = mark_path(harness);
            assert!(Assets.load(path).unwrap().is_some(), "{path}");
        }
    }
}
