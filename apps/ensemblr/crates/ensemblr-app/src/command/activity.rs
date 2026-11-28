//! Commands for the focused Session's Harness activity.

use ensemblr_client::{GoalCapability, GoalChange, GoalStatus};
use gpui::{Action, Context, Div, Entity};

use super::{Availability, Command, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope};
use crate::model::View;
use crate::model::chat::activity::can_pause;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::chat::view::ChatTabsView;

gpui::actions!(
    ensemblr,
    [
        ShowBackgroundWork,
        SetGoal,
        ClearGoal,
        PauseGoal,
        ResumeGoal
    ]
);

/// Commands offered by the Session's activity controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum ActivityCommand {
    Background,
    Set,
    Clear,
    Pause,
    Resume,
}

/// Availability facts from the focused Session's timeline.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Facts {
    background: bool,
    goal: GoalCapability,
    status: Option<GoalStatus>,
    pending: bool,
    stale: bool,
}

impl Facts {
    /// Reads the capability and activity facts from `timeline`.
    pub(crate) fn of(timeline: &SessionTimeline) -> Self {
        let activity = timeline.activity();
        let status = activity.goal.as_ref().map(|goal| goal.status.clone());
        Self {
            background: !activity.background.is_empty() || timeline.activity_brief().background > 0,
            goal: activity.capabilities.goal,
            status,
            pending: timeline.activity_ui().goal_pending,
            stale: activity.stale,
        }
    }

    /// Whether `command` can act on this Session now.
    pub(super) fn permits(&self, command: ActivityCommand) -> bool {
        match command {
            ActivityCommand::Background => self.background,
            _ if self.stale || self.pending || self.goal == GoalCapability::None => false,
            ActivityCommand::Set => true,
            ActivityCommand::Clear => {
                self.goal == GoalCapability::SlashCommand || self.status.is_some()
            }
            ActivityCommand::Pause => {
                self.goal == GoalCapability::Native && can_pause(self.status.as_ref())
            }
            ActivityCommand::Resume => {
                self.goal == GoalCapability::Native && self.status == Some(GoalStatus::Paused)
            }
        }
    }
}

/// Builds a menu and palette entry without a shortcut.
const fn entry(id: ActivityCommand) -> Command {
    Command {
        id: CommandId::Activity(id),
        places: &[(MenuPlace::View, 3)],
        keys: Keys::None,
        scope: Scope::Window,
    }
}

/// The activity commands in menu order.
pub(crate) const COMMANDS: &[Command] = &[
    entry(ActivityCommand::Background),
    entry(ActivityCommand::Set),
    entry(ActivityCommand::Clear),
    entry(ActivityCommand::Pause),
    entry(ActivityCommand::Resume),
];

/// Whether `command` can act in the focused workspace and Session described by `ctx`.
pub(super) fn availability(command: ActivityCommand, ctx: &Ctx) -> Availability {
    if !ctx.window_open {
        return Availability::Disabled(DisabledReason::NoWindow);
    }
    if !ctx.connected {
        return Availability::Disabled(DisabledReason::Disconnected);
    }
    if ctx.view != View::Workspace || ctx.selected.is_none() {
        return Availability::Disabled(DisabledReason::NoChatTabs);
    }
    if ctx.activity.permits(command) {
        Availability::Live
    } else {
        Availability::Disabled(DisabledReason::ActivityUnavailable)
    }
}

/// Builds the GPUI action for `command`.
pub(super) fn action(command: ActivityCommand) -> Box<dyn Action> {
    match command {
        ActivityCommand::Background => Box::new(ShowBackgroundWork),
        ActivityCommand::Set => Box::new(SetGoal),
        ActivityCommand::Clear => Box::new(ClearGoal),
        ActivityCommand::Pause => Box::new(PauseGoal),
        ActivityCommand::Resume => Box::new(ResumeGoal),
    }
}

/// Attaches live activity handlers to `root` for the focused chat.
pub(super) fn attach(root: Div, ctx: &Ctx, view: &Entity<ChatTabsView>) -> Div {
    use super::handlers::on;
    let run = |command| {
        let view = view.clone();
        move |cx: &mut gpui::App| {
            let Some(tabs) = view.read(cx).current() else {
                return;
            };
            let tabs = tabs.read(cx);
            if tabs.front_chat_tab().is_none() {
                return;
            }
            if let Some(timeline) = tabs.timeline().cloned() {
                timeline.update(cx, |timeline, cx| {
                    if !Facts::of(timeline).permits(command) {
                        return;
                    }
                    match command {
                        ActivityCommand::Background => {
                            timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
                        }
                        ActivityCommand::Set => {
                            timeline.set_activity_popover(Some(ActivityPopover::GoalEditor), cx);
                        }
                        ActivityCommand::Clear => change_goal(timeline, GoalChange::Clear, cx),
                        ActivityCommand::Pause => change_goal(timeline, GoalChange::Pause, cx),
                        ActivityCommand::Resume => change_goal(timeline, GoalChange::Resume, cx),
                    }
                });
            }
        }
    };
    let id = CommandId::Activity;
    let show = run(ActivityCommand::Background);
    let set = run(ActivityCommand::Set);
    let clear = run(ActivityCommand::Clear);
    let pause = run(ActivityCommand::Pause);
    let resume = run(ActivityCommand::Resume);
    let root = on(
        root,
        id(ActivityCommand::Background),
        ctx,
        move |_: &ShowBackgroundWork, _, cx| show(cx),
    );
    let root = on(
        root,
        id(ActivityCommand::Set),
        ctx,
        move |_: &SetGoal, _, cx| set(cx),
    );
    let root = on(
        root,
        id(ActivityCommand::Clear),
        ctx,
        move |_: &ClearGoal, _, cx| clear(cx),
    );
    let root = on(
        root,
        id(ActivityCommand::Pause),
        ctx,
        move |_: &PauseGoal, _, cx| pause(cx),
    );
    on(
        root,
        id(ActivityCommand::Resume),
        ctx,
        move |_: &ResumeGoal, _, cx| resume(cx),
    )
}

/// Shows pending and failed states for a goal `change` invoked from a menu or the palette.
fn change_goal(
    timeline: &mut SessionTimeline,
    change: GoalChange,
    cx: &mut Context<'_, SessionTimeline>,
) {
    timeline.set_activity_popover(Some(ActivityPopover::Goal), cx);
    timeline.change_goal(change, cx);
}
