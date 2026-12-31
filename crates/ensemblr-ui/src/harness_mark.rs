//! The marks of the programs a chat runs on, which both apps draw the
//! same way: Claude's and Codex's from Lobe Icons
//! (`assets/icons/LICENSE-LOBE-ICONS`), each in its brand's colour; Muse
//! Code's, Meta's symbol from the same set, and Pi's, the black-and-white
//! mark pi.dev uses, both in the text colour around them; and the test
//! agent's neutral flask, never another program's mark.

use gpui::{Hsla, Styled as _, rgb};
use gpui_component::Icon;

/// Claude's terracotta, as Anthropic gives it.
const CLAUDE: u32 = 0x00d9_7757;

/// The middle of the blue Codex's own mark fades through.
const CODEX: u32 = 0x005a_6fff;

/// Which program's mark to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Claude Code.
    Claude,
    /// Codex.
    Codex,
    /// Pi.
    Pi,
    /// Muse Code: Meta's symbol, drawn in the surrounding text colour.
    Muse,
    /// A scripted test agent.
    Test,
}

impl Mark {
    /// Every mark.
    pub const ALL: [Self; 5] = [Self::Claude, Self::Codex, Self::Pi, Self::Muse, Self::Test];

    /// The asset path of the mark, which [`crate::assets::Assets`] serves.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Claude => "icons/claude.svg",
            Self::Codex => "icons/codex.svg",
            Self::Pi => "icons/pi.svg",
            Self::Muse => "icons/muse.svg",
            Self::Test => "icons/test-tube.svg",
        }
    }

    /// The brand's colour, `None` for a mark drawn in the text's.
    #[must_use]
    pub fn color(self) -> Option<Hsla> {
        match self {
            Self::Claude => Some(rgb(CLAUDE).into()),
            Self::Codex => Some(rgb(CODEX).into()),
            Self::Pi | Self::Muse | Self::Test => None,
        }
    }

    /// The mark as an icon, in its brand's colour.
    #[must_use]
    pub fn icon(self) -> Icon {
        let icon = Icon::empty().path(self.path());
        match self.color() {
            Some(color) => icon.text_color(color),
            None => icon,
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::AssetSource as _;

    use super::Mark;
    use crate::assets::Assets;

    #[test]
    fn every_mark_is_bundled() {
        for mark in Mark::ALL {
            assert!(
                Assets.load(mark.path()).ok().flatten().is_some(),
                "{mark:?}"
            );
        }
    }
}
