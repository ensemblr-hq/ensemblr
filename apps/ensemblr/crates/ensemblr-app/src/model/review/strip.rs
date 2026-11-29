//! How the right panel's tab strip spends its width (DL §3.1: the panel is
//! 320 to 960 px wide). Every tab is an icon, its label and what trails it,
//! a count or a mark. Four of them and the shown tab's tools don't fit the
//! narrowest panel, so below the width that holds every label the tabs
//! that aren't shown give theirs up: each keeps its icon and its trailing,
//! and its name moves to a tooltip. The shown tab always keeps its label.
//!
//! Where nothing can measure the labels, their width is estimated like the
//! chat tabs' ([`labels_fit`]): generously, so a strip that guesses wide
//! collapses early and never runs over its tools.

use ensemblr_ui::icon_size::MARK;
use ensemblr_ui::parts::DENSE_CONTROL;
use ensemblr_ui::space::{INLINE, TIGHT};
use ensemblr_ui::tab_strip::TAB_PAD;
use unicode_width::UnicodeWidthStr;

use super::PanelTab;
use crate::ui::status_mark::TAB_ICON;

/// An average character's width in a tab's 13 px label, at the medium
/// weight.
const CHAR_WIDTH: f32 = 7.4;

/// A digit's width in a count's 12 px tabular figures.
const DIGIT_WIDTH: f32 = 7.;

/// The room on each side of a tab that gave its label up.
pub(crate) const COMPACT_PAD: f32 = 2. * TIGHT;

/// The gap between a collapsed tab's icon and what trails it.
pub(crate) const COMPACT_GAP: f32 = TIGHT;

/// The room the Changes tab's tools keep at the strip's end: the grouping
/// toggle, the source menu's button and the strip's padding.
const CHANGES_TOOLS: f32 = 2. * DENSE_CONTROL + TIGHT + INLINE;

/// The same while a source other than All changes shows as a chip, whose
/// width is its label's: estimated at the longest it is likely to run.
const CHANGES_TOOLS_WITH_CHIP: f32 = DENSE_CONTROL + TIGHT + CHIP_GUESS + INLINE;

/// The chip's width [`CHANGES_TOOLS_WITH_CHIP`] counts on.
const CHIP_GUESS: f32 = 120.;

/// A chip's width besides its label: its padding, its × and the gap.
const CHIP_CHROME: f32 = 32.;

/// The widest a chip or the worktree picker grows before its label is cut.
const CHIP_MOST: f32 = 160.;

/// The room the Checks tab's tool keeps: Refresh and the strip's padding.
const CHECKS_TOOLS: f32 = DENSE_CONTROL + INLINE;

/// The room the All files tab's tool keeps: Go to file and the strip's
/// padding.
const FILES_TOOLS: f32 = DENSE_CONTROL + INLINE;

/// The room the Agents tab's tool keeps: the closed agents' toggle and the
/// strip's padding.
const AGENTS_TOOLS: f32 = DENSE_CONTROL + INLINE;

/// What follows a tab's label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trailing {
    /// Nothing.
    Nothing,
    /// A count.
    Count(u32),
    /// A status mark, as the pull request's.
    Mark,
}

impl Trailing {
    /// Its own width.
    fn width(self) -> f32 {
        match self {
            Self::Nothing => 0.,
            Self::Count(count) => {
                let digits = count.checked_ilog10().map_or(1, |log| log + 1);
                f32::from(u8::try_from(digits).unwrap_or(u8::MAX)) * DIGIT_WIDTH
            }
            Self::Mark => MARK,
        }
    }

    /// The room it takes after what is before it, `gap` away.
    fn after(self, gap: f32) -> f32 {
        if self == Self::Nothing {
            0.
        } else {
            gap + self.width()
        }
    }
}

/// How wide a tab is with its icon and its `label`.
#[expect(
    clippy::cast_precision_loss,
    reason = "a label's length is far below 2^23"
)]
pub(crate) fn full_width(label: &str, trailing: Trailing) -> f32 {
    let label = UnicodeWidthStr::width(label) as f32 * CHAR_WIDTH;
    2. * TAB_PAD + TAB_ICON + INLINE + label + trailing.after(INLINE)
}

/// The least a labelled tab shrinks to: its icon and what trails it, its
/// label cut to nothing, so a count never runs into the next tab.
pub(crate) fn least_width(trailing: Trailing) -> f32 {
    2. * TAB_PAD + TAB_ICON + INLINE + trailing.after(INLINE)
}

/// How wide a tab is that gave its label up: what the tests hold the narrowest
/// panel to, since the view only lays such a tab out.
#[cfg(test)]
pub(crate) fn compact_width(trailing: Trailing) -> f32 {
    2. * COMPACT_PAD + TAB_ICON + trailing.after(COMPACT_GAP)
}

/// The room the strip keeps at its end for `shown`'s tools; `chip` while
/// Changes shows a source other than All changes as a chip.
pub(crate) const fn tools_room(shown: PanelTab, chip: bool) -> f32 {
    match shown {
        PanelTab::Changes if chip => CHANGES_TOOLS_WITH_CHIP,
        PanelTab::Changes => CHANGES_TOOLS,
        PanelTab::Checks => CHECKS_TOOLS,
        PanelTab::Agents => AGENTS_TOOLS,
        PanelTab::AllFiles => FILES_TOOLS,
    }
}

/// The room the Changes tab's tools take beyond [`tools_room`]'s guess:
/// what a chip `chip` reading longer than the guess adds, and the worktree
/// picker while the Workspace has a Child worktree (`has_children`), with the
/// name of the child `picked` when one is. Neither depends on English
/// being the language on screen.
pub(crate) fn changes_extra(chip: Option<&str>, has_children: bool, picked: Option<&str>) -> f32 {
    let chip = chip.map_or(0., |label| {
        (text_width(label) + CHIP_CHROME).min(CHIP_MOST) - CHIP_GUESS
    });
    let worktrees = if has_children {
        let label = picked.map_or(0., |name| text_width(name) + TIGHT);
        (DENSE_CONTROL + label).min(CHIP_MOST) + TIGHT
    } else {
        0.
    };
    chip.max(0.) + worktrees
}

/// `text`'s width in a tab's or a dense button's 13 px label, as
/// [`full_width`] counts it.
#[expect(
    clippy::cast_precision_loss,
    reason = "a label's length is far below 2^23"
)]
fn text_width(text: &str) -> f32 {
    UnicodeWidthStr::width(text) as f32 * CHAR_WIDTH
}

/// Whether every one of `tabs` (each its label and what trails it) keeps
/// its label in a strip `width` wide whose end keeps `tools` px.
pub(crate) fn labels_fit(width: f32, tools: f32, tabs: &[(&str, Trailing)]) -> bool {
    let tabs: f32 = tabs
        .iter()
        .map(|(label, trailing)| full_width(label, *trailing))
        .sum();
    tabs + tools <= width
}

#[cfg(test)]
mod tests {
    use super::{
        PanelTab, Trailing, changes_extra, compact_width, full_width, labels_fit, tools_room,
    };
    use crate::model::layout::RIGHT_MIN;
    use crate::strings::review::panel::tab as name;

    /// What trails each tab at its fullest: two-digit counts on Agents and
    /// Changes, the pull request's mark on Checks.
    const fn worst(tab: PanelTab) -> Trailing {
        match tab {
            PanelTab::Agents | PanelTab::Changes => Trailing::Count(99),
            PanelTab::AllFiles => Trailing::Nothing,
            PanelTab::Checks => Trailing::Mark,
        }
    }

    fn facts() -> Vec<(&'static str, Trailing)> {
        PanelTab::ALL
            .into_iter()
            .map(|tab| (name(tab), worst(tab)))
            .collect()
    }

    #[test]
    fn the_shown_tab_and_the_collapsed_others_fit_the_narrowest_panel_with_its_tools() {
        for shown in PanelTab::ALL {
            let tabs: f32 = PanelTab::ALL
                .into_iter()
                .map(|tab| {
                    if tab == shown {
                        full_width(name(tab), worst(tab))
                    } else {
                        compact_width(worst(tab))
                    }
                })
                .sum();
            let total = tabs + tools_room(shown, false);
            assert!(
                total <= RIGHT_MIN,
                "{shown:?} needs {total} px of the {RIGHT_MIN} px panel"
            );
        }
    }

    #[test]
    fn no_panel_narrower_than_every_label_and_the_tools_keeps_them_all() {
        let tabs = facts();
        for shown in PanelTab::ALL {
            assert!(
                !labels_fit(RIGHT_MIN, tools_room(shown, false), &tabs),
                "{shown:?}: every label fits {RIGHT_MIN} px"
            );
        }
        let needs: f32 = tabs
            .iter()
            .map(|(label, trailing)| full_width(label, *trailing))
            .sum::<f32>()
            + tools_room(PanelTab::Changes, false);
        assert!(labels_fit(
            needs,
            tools_room(PanelTab::Changes, false),
            &tabs
        ));
        assert!(!labels_fit(
            needs - 1.,
            tools_room(PanelTab::Changes, false),
            &tabs
        ));
        // A wide panel shows every label, whatever tab shows.
        for shown in PanelTab::ALL {
            assert!(
                labels_fit(640., tools_room(shown, false), &tabs),
                "{shown:?}"
            );
        }
    }

    #[test]
    fn a_source_chip_takes_more_of_the_strip_than_the_source_menu() {
        assert!(tools_room(PanelTab::Changes, true) > tools_room(PanelTab::Changes, false));
        // Agents' one tool, the closed agents' toggle, keeps Refresh's room.
        let agents = tools_room(PanelTab::Agents, false);
        assert!((agents - tools_room(PanelTab::Checks, false)).abs() < f32::EPSILON);
        // All files' one tool, Go to file, keeps Refresh's room.
        let files = tools_room(PanelTab::AllFiles, false);
        assert!((files - tools_room(PanelTab::Checks, false)).abs() < f32::EPSILON);
    }

    #[test]
    fn a_collapsed_tab_is_narrower_and_a_wider_count_widens_it() {
        assert!(compact_width(Trailing::Nothing) < full_width("Checks", Trailing::Nothing));
        assert!(compact_width(Trailing::Count(100)) > compact_width(Trailing::Count(9)));
        assert!(compact_width(Trailing::Mark) > compact_width(Trailing::Nothing));
    }

    #[test]
    fn a_chip_longer_than_the_guess_and_a_worktree_picker_take_room_of_their_own() {
        assert!(changes_extra(Some("Uncommitted"), false, None).abs() < f32::EPSILON);
        assert!(changes_extra(Some("Nicht committet"), false, None) > 0.);
        assert!(changes_extra(None, true, None) > 0.);
        assert!(changes_extra(None, true, Some("docs-pass")) > changes_extra(None, true, None));
        assert!(changes_extra(Some(&"x".repeat(80)), false, None) <= 40.);
    }
}
