//! How the right panel's tab strip spends its width (DL §3.1: the panel is
//! 320 to 960 px wide), and where the shown tab's tools go (ADR 0291).
//! Every tab is an icon, its label and what trails it, a count or a mark.
//! Up to [`STRETCH_MOST`] the tabs have the whole strip and the tools float
//! over the tab's content; on a wider panel the tabs keep to the left, and
//! the tools join them once every label and all of the tools fit
//! ([`layout`]).
//!
//! Below the width that holds every label the tabs that aren't shown give
//! theirs up: each keeps its icon and its trailing, and its name moves to a
//! tooltip. The shown tab always keeps its label.
//!
//! Where nothing can measure the labels, their width is estimated like the
//! chat tabs' ([`labels_fit`]): generously, so a strip that guesses wide
//! collapses early, and its tools float before they run out of room.

use ensemblr_ui::icon_size::MARK;
use ensemblr_ui::parts::DENSE_CONTROL;
use ensemblr_ui::space::{INLINE, TIGHT};
use ensemblr_ui::tab_strip::TAB_PAD;
use unicode_width::UnicodeWidthStr;

use super::PanelTab;
use crate::model::layout::RIGHT_DEFAULT_MAX;
use crate::ui::status_mark::TAB_ICON;

/// The widest panel whose tabs stretch across the whole strip: the widest
/// one that opens by itself.
pub(crate) const STRETCH_MOST: f32 = RIGHT_DEFAULT_MAX;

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

/// How the strip lays out its tabs and the shown tab's tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StripLayout {
    /// The tabs share the whole strip; otherwise each has its own width,
    /// from the left.
    pub(crate) stretched: bool,
    /// Every tab keeps its label; otherwise only the shown one does.
    pub(crate) labelled: bool,
    /// The tools float over the tab's content; otherwise they sit at the
    /// strip's end.
    pub(crate) floating: bool,
}

/// How a panel `width` wide lays out `tabs` (each its label and what trails
/// it) and tools that need `tools` px, none for a tab without any.
pub(crate) fn layout(width: f32, tools: f32, tabs: &[(&str, Trailing)]) -> StripLayout {
    let stretched = width <= STRETCH_MOST;
    let floating = stretched || !labels_fit(width, tools, tabs);
    let taken = if floating { 0. } else { tools };
    StripLayout {
        stretched,
        labelled: labels_fit(width, taken, tabs),
        floating,
    }
}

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

/// How wide a tab is with its icon, its `label` and what trails it,
/// `trailing`. Returns the width in px.
pub(crate) fn full_width(label: &str, trailing: Trailing) -> f32 {
    let label = text_width(label);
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

/// The room a tab's tools take beyond [`tools_room`]'s guess: what a chip
/// `chip` reading longer than the guess adds on Changes, and the worktree
/// picker, which All files and Changes share, while the Workspace has a Child
/// worktree: `picker` is the label it shows, the child's name or Root. Neither
/// depends on English being the language on screen.
pub(crate) fn tools_extra(chip: Option<&str>, picker: Option<&str>) -> f32 {
    let chip = chip.map_or(0., |label| {
        (text_width(label) + CHIP_CHROME).min(CHIP_MOST) - CHIP_GUESS
    });
    let worktrees = picker.map_or(0., |label| {
        (DENSE_CONTROL + text_width(label) + TIGHT).min(CHIP_MOST) + TIGHT
    });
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
fn labels_fit(width: f32, tools: f32, tabs: &[(&str, Trailing)]) -> bool {
    let tabs: f32 = tabs
        .iter()
        .map(|(label, trailing)| full_width(label, *trailing))
        .sum();
    tabs + tools <= width
}

#[cfg(test)]
mod tests {
    use super::{
        PanelTab, STRETCH_MOST, StripLayout, Trailing, compact_width, full_width, labels_fit,
        layout, tools_extra, tools_room,
    };
    use crate::model::layout::{RIGHT_MAX, RIGHT_MIN};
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

    /// The room every label takes, each tab at its fullest.
    fn labels() -> f32 {
        facts()
            .iter()
            .map(|(label, trailing)| full_width(label, *trailing))
            .sum()
    }

    #[test]
    fn the_shown_tab_and_the_collapsed_others_fit_the_narrowest_panel() {
        for shown in PanelTab::ALL {
            let total: f32 = PanelTab::ALL
                .into_iter()
                .map(|tab| {
                    if tab == shown {
                        full_width(name(tab), worst(tab))
                    } else {
                        compact_width(worst(tab))
                    }
                })
                .sum();
            assert!(
                total <= RIGHT_MIN,
                "{shown:?} needs {total} px of the {RIGHT_MIN} px panel"
            );
        }
    }

    #[test]
    fn up_to_the_stretch_width_the_tabs_fill_the_strip_and_the_tools_float() {
        for shown in PanelTab::ALL {
            for chip in [false, true] {
                for width in [RIGHT_MIN, 440., STRETCH_MOST - 1., STRETCH_MOST] {
                    let strip = layout(width, tools_room(shown, chip), &facts());
                    assert!(strip.stretched, "{shown:?} at {width}");
                    assert!(strip.floating, "{shown:?} at {width}");
                }
            }
        }
    }

    /// A wide panel's strip with every label and the tools in it.
    const JOINED: StripLayout = StripLayout {
        stretched: false,
        labelled: true,
        floating: false,
    };

    #[test]
    fn past_the_stretch_width_a_commits_chip_floats_until_all_of_it_fits() {
        let chip = tools_room(PanelTab::Changes, true);
        let needs = labels() + chip;
        assert!(needs > STRETCH_MOST + 1., "a commit chip needs {needs} px");
        let past = StripLayout {
            floating: true,
            ..JOINED
        };
        assert_eq!(layout(STRETCH_MOST + 1., chip, &facts()), past);
        assert_eq!(layout(needs - 1., chip, &facts()), past);
        assert_eq!(layout(needs, chip, &facts()), JOINED);
        assert_eq!(layout(needs + 1., chip, &facts()), JOINED);
    }

    #[test]
    fn one_narrow_tool_joins_the_tabs_right_past_the_stretch_width() {
        let refresh = tools_room(PanelTab::Checks, false);
        assert_eq!(layout(STRETCH_MOST + 1., refresh, &facts()), JOINED);
    }

    #[test]
    fn the_widest_panel_holds_the_longest_chip_and_picker() {
        let long = "x".repeat(80);
        let most = tools_room(PanelTab::Changes, true) + tools_extra(Some(&long), Some(&long));
        assert_eq!(layout(RIGHT_MAX, most, &facts()), JOINED);
    }

    #[test]
    fn floating_tools_take_no_room_from_the_labels() {
        let tabs = facts();
        let tools = tools_room(PanelTab::Changes, true);
        assert!(!layout(RIGHT_MIN, tools, &tabs).labelled);
        assert!(!layout(labels() - 1., tools, &tabs).labelled);
        assert!(layout(labels(), tools, &tabs).labelled);
        assert!(
            !labels_fit(labels(), tools, &tabs),
            "the tools had to float"
        );
    }

    #[test]
    fn labels_longer_than_the_stretch_width_give_way_past_it_too() {
        let long = "x".repeat(16);
        let tabs = [(long.as_str(), Trailing::Count(9)); 4];
        let strip = layout(STRETCH_MOST + 1., 0., &tabs);
        assert!(!strip.stretched && !strip.labelled && strip.floating);
    }

    #[test]
    fn a_collapsed_tab_is_narrower_and_a_wider_count_widens_it() {
        assert!(compact_width(Trailing::Nothing) < full_width("Checks", Trailing::Nothing));
        assert!(compact_width(Trailing::Count(100)) > compact_width(Trailing::Count(9)));
        assert!(compact_width(Trailing::Mark) > compact_width(Trailing::Nothing));
    }

    #[test]
    fn a_chip_longer_than_the_guess_and_a_worktree_picker_take_room_of_their_own() {
        assert!(tools_extra(Some("Uncommitted"), None).abs() < f32::EPSILON);
        assert!(tools_extra(Some("Nicht committet"), None) > 0.);
        assert!(tools_extra(None, Some("Root")) > 0.);
        assert!(tools_extra(None, Some("docs-pass")) > tools_extra(None, Some("Root")));
        assert!(tools_extra(Some(&"x".repeat(80)), None) <= 40.);
        assert!(tools_extra(None, None).abs() < f32::EPSILON);
    }
}
