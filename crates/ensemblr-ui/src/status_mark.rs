//! The 12 px state marks both apps draw (ADR 0138, superseding ADR 0119's
//! shapes; ADR 0129): an icon per state, so colour is never the only cue,
//! and the spinner, synced at 8 frames a second so fifty of them cost one
//! redraw. Each honours reduced motion: GPUI holds their animations still.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, AnyElement, App, Hsla, IntoElement, ParentElement as _,
    Styled as _, Transformation, div, percentage, px, rgb,
};
use gpui_component::{ActiveTheme as _, Icon};

use crate::theme;

/// The mark's box.
pub const SIZE: f32 = 12.;

/// One turn of the spinner.
const TURN: Duration = Duration::from_millis(1200);

/// How often the arc redraws.
const FPS: f32 = 8.;

/// What a mark draws: one icon of the shared set per state, each told
/// apart by its outline alone (ADR 0138).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    /// The spinner: working.
    Working,
    /// A bell: an agent needs the user.
    NeedsYou,
    /// A crossed circle: failed.
    Failed,
    /// A check: finished, or done with nothing left to ship.
    Finished,
    /// A circle with a square in it: stopped.
    Stopped,
    /// A slashed circle: refused.
    Refused,
    /// A dashed circle: not started yet, or not there.
    Pending,
    /// A crossed cloud: offline or signed out.
    Offline,
    /// A branch: a Workspace with no pull request yet.
    Branch,
    /// A pull request with a dashed stem: a draft.
    PullRequestDraft,
    /// A pull request: open.
    PullRequest,
    /// A pull request with a check for its base: ready to merge.
    PullRequestReady,
    /// A merge: merged.
    Merged,
    /// A pull request with a cross for its base: closed without merging.
    PullRequestClosed,
}

impl Shape {
    /// Every shape, for the tests and the scenes.
    pub const ALL: [Self; 14] = [
        Self::Working,
        Self::NeedsYou,
        Self::Failed,
        Self::Finished,
        Self::Stopped,
        Self::Refused,
        Self::Pending,
        Self::Offline,
        Self::Branch,
        Self::PullRequestDraft,
        Self::PullRequest,
        Self::PullRequestReady,
        Self::Merged,
        Self::PullRequestClosed,
    ];

    /// The shape's icon, by the path `assets::Assets` serves: gpui-kit's
    /// bundled Lucide icon or one of the extra ones. Working's is the
    /// spinner's still frame.
    #[must_use]
    pub fn icon(self) -> Icon {
        Icon::default().path(self.asset())
    }

    /// The asset the shape's icon loads.
    #[must_use]
    pub const fn asset(self) -> &'static str {
        match self {
            Self::Working => "icons/loader-circle.svg",
            Self::NeedsYou => "icons/bell.svg",
            Self::Failed => "icons/circle-x.svg",
            Self::Finished => "icons/check.svg",
            Self::Stopped => "icons/circle-stop.svg",
            Self::Refused => "icons/ban.svg",
            Self::Pending => "icons/circle-dashed.svg",
            Self::Offline => "icons/cloud-off.svg",
            Self::Branch => "icons/git-branch.svg",
            Self::PullRequestDraft => "icons/git-pull-request-draft.svg",
            Self::PullRequest => "icons/git-pull-request.svg",
            Self::PullRequestReady => "icons/git-pull-request-ready.svg",
            Self::Merged => "icons/git-merge.svg",
            Self::PullRequestClosed => "icons/git-pull-request-closed.svg",
        }
    }
}

/// An issue tracker's state, as a mark in the state's fixed slot of an
/// issue row: one outline per state, so the list scans down one column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueShape {
    /// A dashed circle: in the backlog.
    Backlog,
    /// A dashed circle round a dot: waiting for triage.
    Triage,
    /// An empty circle: planned, not started.
    Todo,
    /// A circle round a dot: started.
    Started,
    /// A checked circle: done.
    Done,
    /// A slashed circle: canceled.
    Canceled,
}

impl IssueShape {
    /// Every shape, for the tests and the scenes.
    pub const ALL: [Self; 6] = [
        Self::Backlog,
        Self::Triage,
        Self::Todo,
        Self::Started,
        Self::Done,
        Self::Canceled,
    ];

    /// The asset the shape's icon loads.
    #[must_use]
    pub const fn asset(self) -> &'static str {
        match self {
            Self::Backlog => "icons/circle-dashed.svg",
            Self::Triage => "icons/circle-dot-dashed.svg",
            Self::Todo => "icons/circle.svg",
            Self::Started => "icons/circle-dot.svg",
            Self::Done => "icons/circle-check.svg",
            Self::Canceled => "icons/circle-slash.svg",
        }
    }
}

/// An issue's state mark: muted, except a started issue in the text's own
/// colour, the one state a list of work is read for.
#[must_use]
pub fn issue_mark(shape: IssueShape, cx: &App) -> AnyElement {
    let tone = if shape == IssueShape::Started {
        Tone::Ink
    } else {
        Tone::Idle
    };
    div()
        .flex_none()
        .size(px(SIZE))
        .child(
            Icon::default()
                .path(shape.asset())
                .size(px(SIZE))
                .text_color(tone_color(tone, cx)),
        )
        .into_any_element()
}

/// Which colour a mark takes: muted ink for most, attention yellow only
/// where the user should act, the palette's red only for failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// The muted grey.
    Idle,
    /// The text's own colour.
    Ink,
    /// Attention yellow, in both apps: the user should act (ADR 0138).
    Needs,
    /// The palette's red: failed.
    Failed,
    /// The palette's green, for text such as added lines and passed
    /// checks' counts; a finished mark is muted (ADR 0138).
    Finished,
}

/// `hex` (`0xrrggbb`) as a colour.
fn hex(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// A tone's colour in the theme's mode, in the colour-blind palette the
/// user picked; "needs you" is attention yellow, never the accent
/// (ADR 0138).
#[must_use]
pub fn tone_color(tone: Tone, cx: &App) -> Hsla {
    let dark = cx.theme().is_dark();
    let hues = theme::hues(cx);
    match (tone, dark) {
        (Tone::Ink, _) => cx.theme().foreground,
        (Tone::Idle, false) => hex(0x006e_6a63),
        (Tone::Idle, true) => hex(0x008f_8b84),
        (Tone::Needs, _) => hues.attention,
        (Tone::Failed, _) => hues.failed,
        (Tone::Finished, _) => hues.finished,
    }
}

/// The turn every spinning icon shares: one turn in [`TURN`], synced
/// across the window and redrawn [`FPS`] times a second.
pub(crate) fn turning() -> Animation {
    Animation::new(TURN).repeat_synced().with_max_fps(FPS)
}

/// A spinner `size` px across in `color`: Lucide's loader-circle turning on
/// the marks' synced 8 frames a second.
#[must_use]
pub fn spinner(size: f32, color: Hsla) -> impl IntoElement {
    Shape::Working
        .icon()
        .size(px(size))
        .text_color(color)
        .with_animation("spinner", turning(), |icon, turned| {
            icon.transform(Transformation::rotate(percentage(turned)))
        })
}

/// `shape` `size` px across in `color`, the spinner turning for working:
/// the mark at another size, as a tab's icon.
#[must_use]
pub fn glyph(shape: Shape, size: f32, color: Hsla) -> AnyElement {
    let glyph_box = div().flex_none().size(px(size));
    match shape {
        // The one spinner every progress row turns, so working reads the
        // same in a list as beside "Thinking" or "Running".
        Shape::Working => glyph_box.child(spinner(size, color)).into_any_element(),
        still => glyph_box
            .child(still.icon().size(px(size)).text_color(color))
            .into_any_element(),
    }
}

/// `shape` in `tone`, drawn in a [`SIZE`] box.
#[must_use]
pub fn mark(shape: Shape, tone: Tone, cx: &App) -> AnyElement {
    glyph(shape, SIZE, tone_color(tone, cx))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use gpui::AssetSource as _;

    use super::Shape;
    use crate::assets::Assets;

    #[test]
    fn every_issue_state_draws_its_own_icon_and_the_icon_loads() {
        use super::IssueShape;
        let assets: HashSet<&str> = IssueShape::ALL.iter().map(|shape| shape.asset()).collect();
        assert_eq!(
            assets.len(),
            IssueShape::ALL.len(),
            "two states share an icon"
        );
        for shape in IssueShape::ALL {
            assert!(
                Assets.load(shape.asset()).unwrap().is_some(),
                "{shape:?}'s icon is missing"
            );
        }
    }

    #[test]
    fn every_shape_draws_its_own_icon_and_the_icon_loads() {
        let assets: HashSet<&str> = Shape::ALL.iter().map(|shape| shape.asset()).collect();
        assert_eq!(assets.len(), Shape::ALL.len(), "two states share an icon");
        for shape in Shape::ALL {
            assert!(
                Assets.load(shape.asset()).unwrap().is_some(),
                "{shape:?}'s icon is missing"
            );
        }
    }
}
