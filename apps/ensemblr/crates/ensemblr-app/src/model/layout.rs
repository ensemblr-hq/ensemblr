//! The regions' widths at a window width, and the sidebar and the right
//! panel taking turns below 1141 px (the design language, §3.1, §3.3;
//! phase 7, Builder A).
//!
//! The content panel sits 6 px in from the frame's right and bottom edges,
//! and from its left when the sidebar is hidden, with a 1 px edge all
//! round. Inside it, the centre and the right panel share the width over a
//! 1 px hairline, and the dock spans both.

/// How far the content panel sits in from the frame (`chrome::PANEL_INSET`).
const INSET: f32 = ensemblr_ui::chrome::PANEL_INSET;

/// The content panel's two edges.
const EDGES: f32 = 2.;

/// The hairline between the centre and the right panel.
const HAIRLINE: f32 = 1.;

/// The narrowest the centre gets: the chat never runs narrower (ADR 0119).
pub(crate) const CENTRE_MIN: f32 = 520.;

/// The right panel's narrowest and widest.
pub(crate) const RIGHT_MIN: f32 = 320.;
pub(crate) const RIGHT_MAX: f32 = 960.;

/// The widest the right panel opens by itself: past it the chat column
/// gets the room. A drag still widens it, up to [`RIGHT_MAX`].
pub(crate) const RIGHT_DEFAULT_MAX: f32 = 560.;

/// From this window width the right panel takes 40% instead of 30%.
const RIGHT_WIDE_FROM: f32 = 1920.;

/// From this window width the right panel takes the larger share below
/// [`RIGHT_WIDE_FROM`]'s.
const RIGHT_ROOMY_FROM: f32 = 1440.;

/// The widest the timeline column runs, and its padding each side.
pub(crate) const TIMELINE_MAX: f32 = 720.;
const TIMELINE_PADDING: f32 = 24.;

/// The title band, over everything.
const TITLE_BAND: f32 = ensemblr_ui::title_bar::HEIGHT;

/// The open dock's share of the panel's height, and its least.
const DOCK_SHARE: f32 = 0.32;
const DOCK_MIN: f32 = 160.;

/// What an open dock leaves the centre: chat tabs (36), a timeline of at
/// least 160 above a 96 px composer, and the dock's own tab bar (28).
const DOCK_LEAVES: f32 = 36. + 160. + 96. + 28.;

/// How wide each region is, in logical pixels, at one window size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Regions {
    /// The sidebar, when it shows.
    pub(crate) sidebar: Option<f32>,
    /// The centre.
    pub(crate) centre: f32,
    /// The right panel, when it shows.
    pub(crate) right_panel: Option<f32>,
    /// The timeline column inside the centre.
    pub(crate) timeline: f32,
    /// The dock's height when it opens, and its tallest.
    pub(crate) dock_open: f32,
    pub(crate) dock_max: f32,
}

/// Whether the sidebar, `sidebar_width` wide, and the narrowest right panel
/// both fit beside a centre of [`CENTRE_MIN`] in a window `window_width`
/// wide: from 1141 px with the default 292 px sidebar. Below that, opening
/// one closes the other.
pub(crate) fn both_fit(window_width: f32, sidebar_width: f32) -> bool {
    window_width >= sidebar_width + INSET + EDGES + RIGHT_MIN + HAIRLINE + CENTRE_MIN
}

/// Whether the right panel shows in a window `window_width` wide, the
/// sidebar `sidebar_width` wide, each open or not: when both are open but
/// don't fit, the sidebar wins. While it doesn't, the pull request's band
/// sits at the chat tab strip's end instead.
pub(crate) fn right_shows(
    window_width: f32,
    sidebar_width: f32,
    (sidebar_open, right_open): (bool, bool),
) -> bool {
    right_open && (!sidebar_open || both_fit(window_width, sidebar_width))
}

/// The regions of a window `window_width` by `window_height`, with the
/// sidebar `sidebar_width` wide, and the sidebar and the right panel open
/// as the layout says. When both are open but don't fit, the sidebar shows
/// and the right panel waits for a wider window. The right panel takes
/// `right_width` when the user dragged it, else its share of the window,
/// and never so much that the centre runs under [`CENTRE_MIN`]. Below
/// [`RIGHT_ROOMY_FROM`] a `roomy` panel (Checks shown, or the chat tab
/// empty) takes all the room the centre leaves, unless the user dragged it.
pub(crate) fn regions(
    window_width: f32,
    window_height: f32,
    sidebar_width: f32,
    (sidebar_open, right_open): (bool, bool),
    right_width: Option<f32>,
    roomy: bool,
) -> Regions {
    let right_open = right_shows(window_width, sidebar_width, (sidebar_open, right_open));
    let sidebar = sidebar_open.then_some(sidebar_width);
    let left = sidebar.unwrap_or(INSET);
    let inner = window_width - left - INSET - EDGES;
    // Checks, Changes and diffs need room to read: the panel starts at
    // about 425 px in a 1440 window.
    let share = if window_width >= RIGHT_WIDE_FROM {
        0.4
    } else if window_width >= RIGHT_ROOMY_FROM {
        0.37
    } else {
        0.3
    };
    let widest = (inner - HAIRLINE - CENTRE_MIN).clamp(RIGHT_MIN, RIGHT_MAX);
    let roomy = roomy && window_width < RIGHT_ROOMY_FROM;
    let right_panel = right_open.then(|| {
        right_width
            .or(roomy.then_some(widest))
            .unwrap_or(((window_width - sidebar.unwrap_or(0.)) * share).min(RIGHT_DEFAULT_MAX))
            .round()
            .clamp(RIGHT_MIN, widest)
    });
    let centre = right_panel.map_or(inner, |right| inner - right - HAIRLINE);
    let panel_height = window_height - TITLE_BAND - INSET - EDGES;
    Regions {
        sidebar,
        centre,
        right_panel,
        timeline: (centre - 2. * TIMELINE_PADDING).min(TIMELINE_MAX),
        dock_open: (panel_height * DOCK_SHARE).round().max(DOCK_MIN),
        dock_max: panel_height - DOCK_LEAVES,
    }
}

/// The open dock's height: the one the user dragged it to, else its
/// share, never under [`DOCK_MIN`] and never so tall that the timeline
/// runs under its least.
pub(crate) fn dock_height(regions: &Regions, dragged: Option<f32>) -> f32 {
    dragged
        .map_or(regions.dock_open, |height| height.round().max(DOCK_MIN))
        .min(regions.dock_max)
}

/// The dock's height with its top edge dragged to `pointer_y`, in a window
/// `window_height` tall: its bottom stays on the content panel's, and it
/// keeps between [`DOCK_MIN`] and its tallest. Dragged under half its
/// least, it collapses: none.
pub(crate) fn dock_dragged(window_height: f32, pointer_y: f32) -> Option<f32> {
    let bottom = window_height - INSET - EDGES / 2.;
    let tallest = window_height - TITLE_BAND - INSET - EDGES - DOCK_LEAVES;
    let height = bottom - pointer_y;
    (height >= DOCK_MIN / 2.).then(|| height.min(tallest).max(DOCK_MIN).round())
}

#[cfg(test)]
mod tests {
    use super::{DOCK_MIN, Regions, both_fit, dock_dragged, dock_height, regions, right_shows};
    use crate::state::layout::SIDEBAR_WIDTH;

    /// A window's width and height, then its centre, right panel, timeline
    /// column, open dock and tallest dock.
    type Row = (f32, f32, f32, Option<f32>, f32, f32, f32);

    /// The design language's §3.3, every region open: one row per window
    /// size.
    const TABLE: [Row; 5] = [
        (960., 600., 660., None, 612., 178., 236.),
        (1280., 800., 659., Some(320.), 611., 242., 436.),
        (1440., 900., 714., Some(425.), 666., 274., 536.),
        (1920., 1080., 1059., Some(560.), 720., 332., 716.),
        (2560., 1440., 1699., Some(560.), 720., 447., 1076.),
    ];

    #[test]
    fn every_window_size_has_the_design_languages_regions() {
        for (width, height, centre, right_panel, timeline, dock_open, dock_max) in TABLE {
            assert_eq!(
                regions(width, height, SIDEBAR_WIDTH, (true, true), None, false),
                Regions {
                    sidebar: Some(SIDEBAR_WIDTH),
                    centre,
                    right_panel,
                    timeline,
                    dock_open,
                    dock_max,
                },
                "{width}×{height}"
            );
        }
    }

    #[test]
    fn below_1141_the_sidebar_and_the_right_panel_take_turns() {
        assert!(!both_fit(1140., SIDEBAR_WIDTH));
        assert!(both_fit(1141., SIDEBAR_WIDTH));
        // A wider sidebar needs a wider window to share it.
        assert!(!both_fit(1141., 300.));
    }

    #[test]
    fn the_right_panel_shows_when_open_and_it_fits_beside_the_sidebar() {
        assert!(right_shows(1141., SIDEBAR_WIDTH, (true, true)));
        assert!(right_shows(960., SIDEBAR_WIDTH, (false, true)));
        // Open, but the sidebar takes its turn: the band moves to the chat.
        assert!(!right_shows(1140., SIDEBAR_WIDTH, (true, true)));
        assert!(!right_shows(1600., SIDEBAR_WIDTH, (true, false)));
    }

    #[test]
    fn the_right_panel_alone_leaves_the_minimum_window_a_625_px_centre() {
        let alone = regions(960., 600., SIDEBAR_WIDTH, (false, true), None, false);
        assert_eq!(alone.sidebar, None);
        assert_eq!(alone.right_panel, Some(320.));
        assert!((alone.centre - 625.).abs() < f32::EPSILON);
    }

    #[test]
    fn a_narrow_window_with_both_open_shows_the_sidebar() {
        let both = regions(1000., 700., SIDEBAR_WIDTH, (true, true), None, false);
        assert_eq!(both.sidebar, Some(SIDEBAR_WIDTH));
        assert_eq!(both.right_panel, None);
    }

    #[test]
    fn the_centre_is_never_narrower_than_520_when_both_show() {
        for width in (1141_u16..=2560).step_by(7) {
            let shown = regions(
                f32::from(width),
                800.,
                SIDEBAR_WIDTH,
                (true, true),
                None,
                false,
            );
            assert!(shown.centre >= super::CENTRE_MIN, "{width}: {shown:?}");
        }
    }

    #[test]
    fn a_dragged_right_panel_keeps_its_width_but_never_squeezes_the_centre() {
        let dragged = regions(1440., 900., SIDEBAR_WIDTH, (true, true), Some(500.), false);
        assert_eq!(dragged.right_panel, Some(500.));
        // Dragged wider than the window allows: the centre keeps its 520.
        let wide = regions(1440., 900., SIDEBAR_WIDTH, (true, true), Some(900.), false);
        assert!(
            (wide.centre - super::CENTRE_MIN).abs() < f32::EPSILON,
            "{wide:?}"
        );
        // Dragged narrower than the least: the least.
        let narrow = regions(1440., 900., SIDEBAR_WIDTH, (true, true), Some(100.), false);
        assert_eq!(narrow.right_panel, Some(super::RIGHT_MIN));
    }

    #[test]
    fn checks_at_a_narrow_window_takes_the_room_the_chat_leaves_until_dragged() {
        let checks = regions(960., 600., SIDEBAR_WIDTH, (false, true), None, true);
        assert!(
            (checks.centre - super::CENTRE_MIN).abs() < f32::EPSILON,
            "{checks:?}"
        );
        assert!(checks.right_panel.is_some_and(|right| right > 400.));
        // A dragged width wins, and from 1440 the share holds.
        let dragged = regions(960., 600., SIDEBAR_WIDTH, (false, true), Some(340.), true);
        assert_eq!(dragged.right_panel, Some(340.));
        let wide = regions(1440., 900., SIDEBAR_WIDTH, (true, true), None, true);
        assert_eq!(wide.right_panel, Some(425.));
    }

    #[test]
    fn a_dragged_dock_keeps_its_height_between_its_least_and_its_tallest() {
        let shown = regions(1440., 900., SIDEBAR_WIDTH, (true, true), None, false);
        // Never dragged: its share.
        assert!((dock_height(&shown, None) - 274.).abs() < f32::EPSILON);
        assert!((dock_height(&shown, Some(400.)) - 400.).abs() < f32::EPSILON);
        // Too short: its least; too tall: what leaves the timeline its own.
        assert!((dock_height(&shown, Some(40.)) - DOCK_MIN).abs() < f32::EPSILON);
        assert!((dock_height(&shown, Some(5000.)) - shown.dock_max).abs() < f32::EPSILON);
    }

    #[test]
    fn dragging_the_docks_edge_sets_its_height_from_the_panels_bottom() {
        // 900 tall: the panel's bottom sits 7 px up, at 893.
        assert_eq!(dock_dragged(900., 593.), Some(300.));
        assert_eq!(dock_dragged(900., 800.), Some(DOCK_MIN));
        let tallest = regions(1440., 900., SIDEBAR_WIDTH, (true, true), None, false).dock_max;
        assert_eq!(dock_dragged(900., 0.), Some(tallest));
    }

    #[test]
    fn dragging_the_docks_edge_to_the_bottom_collapses_it() {
        // Under half its least, 80 px over the panel's bottom at 893.
        assert_eq!(dock_dragged(900., 814.), None);
        assert_eq!(dock_dragged(900., 893.), None);
        assert_eq!(dock_dragged(900., 813.), Some(DOCK_MIN));
    }

    #[test]
    fn a_hidden_sidebar_insets_the_panel_on_the_left() {
        let hidden = regions(1280., 800., SIDEBAR_WIDTH, (false, false), None, false);
        assert!((hidden.centre - (1280. - 14.)).abs() < f32::EPSILON);
    }
}
