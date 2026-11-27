//! What a chat tab and an Agents row say about a Session's live work (phase
//! 22): how many background tasks run and whether a goal is active, read off
//! the Session summary's activity brief.

use ensemblr_client::{ActivityBrief, GoalStatus};
use ensemblr_ui::icon_size;

/// The least room a mark keeps for its count's digits.
const DIGIT_ROOM: f32 = 7.;

/// The gap between a mark's parts.
const GAP: f32 = 4.;

/// What the marks of one Session show.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Marks {
    /// Live background tasks; 0 draws no glyph.
    pub(crate) tasks: u16,
    /// A goal is active.
    pub(crate) goal: bool,
    /// The Harness lost contact: what shows may have changed.
    pub(crate) stale: bool,
}

impl Marks {
    /// The marks of `brief`; `None` when it asks for none.
    pub(crate) fn of(brief: &ActivityBrief) -> Option<Self> {
        let marks = Self {
            tasks: brief.background,
            goal: matches!(brief.goal, Some(GoalStatus::Active)),
            stale: brief.stale,
        };
        (marks.tasks > 0 || marks.goal).then_some(marks)
    }

    /// The marks of several Sessions together: their tasks added and a goal
    /// if any has one; `None` when none shows anything. The overflow button
    /// wears it for the tabs it hides.
    pub(crate) fn sum(marks: impl IntoIterator<Item = Self>) -> Option<Self> {
        let total = marks.into_iter().fold(Self::default(), |total, one| Self {
            tasks: total.tasks.saturating_add(one.tasks),
            goal: total.goal || one.goal,
            stale: total.stale || one.stale,
        });
        (total.tasks > 0 || total.goal).then_some(total)
    }

    /// The room the marks take beside a label, with the gap before them.
    pub(crate) fn width(self) -> f32 {
        let tasks = if self.tasks == 0 {
            0.
        } else {
            icon_size::META + GAP + DIGIT_ROOM * f32::from(digits(self.tasks))
        };
        let goal = if self.goal { icon_size::META } else { 0. };
        let gap = if self.tasks > 0 && self.goal { GAP } else { 0. };
        tasks + goal + gap + GAP
    }
}

/// How many decimal digits `count` has.
const fn digits(count: u16) -> u8 {
    match count {
        0..=9 => 1,
        10..=99 => 2,
        100..=999 => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_tabs_add_their_tasks_and_keep_any_goal() {
        let some = |tasks, goal| Marks {
            tasks,
            goal,
            stale: false,
        };
        assert_eq!(Marks::sum([]), None);
        assert_eq!(Marks::sum([some(0, false)]), None);
        assert_eq!(
            Marks::sum([some(12, false), some(0, true), some(3, false)]),
            Some(some(15, true))
        );
    }

    #[test]
    fn no_work_and_no_goal_draw_nothing() {
        assert_eq!(Marks::of(&ActivityBrief::EMPTY), None);
    }

    #[test]
    fn a_paused_goal_draws_nothing() {
        let brief = ActivityBrief {
            goal: Some(GoalStatus::Paused),
            ..ActivityBrief::EMPTY
        };
        assert_eq!(Marks::of(&brief), None);
    }

    #[test]
    fn tasks_and_an_active_goal_each_take_room() {
        let tasks = Marks::of(&ActivityBrief {
            background: 3,
            ..ActivityBrief::EMPTY
        })
        .map(Marks::width);
        let both = Marks::of(&ActivityBrief {
            background: 3,
            goal: Some(GoalStatus::Active),
            stale: false,
        })
        .map(Marks::width);
        assert!(both > tasks);
        assert!(tasks.is_some_and(|width| width > 0.));
    }
}
