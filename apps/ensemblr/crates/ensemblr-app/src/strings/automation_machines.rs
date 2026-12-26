//! Which Machine runs automations, in words (ADR 0276): Where automations
//! run, the Fleet's "Automations run on" card, the dialog that chooses a
//! Machine, giving one up, and the notices about them.

use ensemblr_core::integrations::IssueSource;
use ensemblr_lang::Msg;

use crate::model::Connection;
use crate::model::automation_machines::Off;
use crate::model::automation_machines::rows::{Line, State};
use crate::strings::pickup::tracker as tracker_name;
use crate::strings::{msg, tr, tr_with};

pub(crate) const TITLE: Msg = msg("automation-machines-title");
pub(crate) const CHANGE: Msg = msg("automation-machines-change");
pub(crate) const CHOOSE: Msg = msg("automation-machines-choose");
pub(crate) const NONE_CHOSEN: Msg = msg("automation-machines-line-none");
pub(crate) const OUTSIDE: Msg = msg("automation-machines-outside");
pub(crate) const AT_ONCE: Msg = msg("automation-machines-limit-label");
pub(crate) const AS_SET: Msg = msg("automation-machines-limit-as-set");
pub(crate) const AS_SET_DETAIL: Msg = msg("automation-machines-limit-as-set-detail");
pub(crate) const LIMIT_HINT: Msg = msg("automation-machines-limit-hint");
pub(crate) const NOTICE: Msg = msg("automation-machines-notice");
pub(crate) const NOTICE_BUTTON: Msg = msg("automation-machines-notice-button");
pub(crate) const COPY_NOTE: Msg = msg("automation-machines-copy-note");

pub(crate) const RUNS_ON_TITLE: Msg = msg("runs-on-title");
pub(crate) const RUNS_ON_BODY: Msg = msg("runs-on-body");
pub(crate) const RUNS_ON_CHOOSE: Msg = msg("runs-on-choose");
pub(crate) const STOPPED: Msg = msg("runs-on-stopped");
pub(crate) const WONT_COME_BACK: Msg = msg("runs-on-give-up");
pub(crate) const LIMITS: Msg = msg("runs-on-limits");

pub(crate) const GIVE_UP_OK: Msg = msg("give-up-ok");

pub(crate) const MOVE_TURN_ON: Msg = msg("choose-machine-turn-on");
pub(crate) const FIRST: Msg = msg("choose-machine-first");
pub(crate) const WORKING: Msg = msg("choose-machine-working");

/// The four limits of the one-Machine rule, as the `ensemblr` skill's
/// settings reference states them.
pub(crate) fn limits() -> [&'static str; 4] {
    [
        tr("runs-on-limit-removed"),
        tr("runs-on-limit-apart"),
        tr("runs-on-limit-again"),
        tr("runs-on-limit-backup"),
    ]
}

/// The line over the rows while one Machine runs them.
pub(crate) fn runs_on(machine: &str) -> String {
    tr_with(
        "automation-machines-line-runs",
        &[("machine", machine.into())],
    )
}

/// The line over the rows while the selected Machine waits.
pub(crate) fn moving(machine: &str, stopping: &[String]) -> String {
    tr_with(
        "automation-machines-line-moving",
        &[
            ("machine", machine.into()),
            ("stopping", stopping.join(", ").into()),
            ("count", stopping.len().into()),
        ],
    )
}

/// A row's pill. The states a list says are the automations' own words.
pub(crate) fn state(state: State) -> &'static str {
    use ensemblr_core::automation::state::AutomationState;

    let listed = |state| crate::strings::automations::state(state);
    match state {
        State::NeedsUpdate => tr("automation-machines-state-needs-update"),
        State::Unreachable { .. } => tr("automation-machines-state-unreachable"),
        State::Connecting => tr("automation-machines-state-connecting"),
        State::NoRepository => tr("automation-machines-state-no-repository"),
        State::Stopping => tr("automation-machines-state-stopping"),
        State::Waiting => tr("automation-machines-state-waiting"),
        State::Checking => tr("automation-machines-state-checking"),
        State::Changed => listed(AutomationState::Changed),
        State::Failing => listed(AutomationState::Failing),
        State::On => listed(AutomationState::On),
        State::Off => listed(AutomationState::Off),
    }
}

/// The sentence under a row's name.
pub(crate) fn line(line: &Line) -> String {
    match line {
        Line::Older => tr("automation-machines-note-older").to_owned(),
        Line::NothingRuns => tr("automation-machines-note-nothing-runs").to_owned(),
        Line::Waits(machine) => tr_with(
            "automation-machines-note-waits",
            &[("machine", machine.into())],
        ),
        Line::NoRepository => tr("automation-machines-note-no-repository").to_owned(),
        Line::Stopping(machine) => tr_with(
            "automation-machines-note-stopping",
            &[("machine", machine.into())],
        ),
        Line::Waiting(stopping) => tr_with(
            "automation-machines-note-waiting",
            &[("stopping", stopping.join(", ").into())],
        ),
        Line::Checking => tr("automation-machines-note-checking").to_owned(),
    }
}

/// Why a switch of the runner's is held off.
pub(crate) fn off(off: Off, machine: &str) -> String {
    match off {
        Off::NoSelection => tr("automations-held-none").to_owned(),
        Off::Connecting => tr_with(
            "automation-machines-held-connecting",
            &[("machine", machine.into())],
        ),
        Off::Unreachable => tr_with(
            "automation-machines-held-unreachable",
            &[("machine", machine.into())],
        ),
        Off::NeedsUpdate => tr_with(
            "automation-machines-held-update",
            &[("machine", machine.into())],
        ),
        Off::NoRepository => tr_with(
            "automation-machines-held-no-repository",
            &[("machine", machine.into())],
        ),
    }
}

/// The alert over a pane of a Machine outside the Fleet: it can run what the
/// selected one runs, or, with none selected, what is turned on there.
pub(crate) fn outside_alert(machine: &str, selected: Option<&str>) -> String {
    match selected {
        Some(selected) => tr_with(
            "automation-machines-outside-selected",
            &[("machine", machine.into()), ("selected", selected.into())],
        ),
        None => tr_with(
            "automation-machines-outside-alone",
            &[("machine", machine.into())],
        ),
    }
}

/// A tracker a Machine isn't signed in to.
pub(crate) fn lacks_tracker(tracker: IssueSource) -> String {
    tr_with(
        "automation-machines-lacks-tracker",
        &[("tracker", tracker_name(tracker).into())],
    )
}

/// The forge sign-in a Machine needs to pick up issues.
pub(crate) fn lacks_forge(forge: IssueSource) -> String {
    tr_with(
        "automation-machines-lacks-forge",
        &[("forge", tracker_name(forge).into())],
    )
}

/// The Fleet card's alert while a member that answers hasn't stopped.
pub(crate) fn waiting_for(machine: &str, contact: Connection) -> String {
    let args = [("machine", machine.into())];
    match contact {
        Connection::Ready | Connection::Connecting => tr_with("runs-on-waiting", &args),
        Connection::Unreachable => tr_with("runs-on-waiting-unreachable", &args),
        Connection::Incompatible => tr_with("runs-on-waiting-older", &args),
    }
}

/// The Fleet card's alert about a member on another version.
pub(crate) fn older_member(machine: &str) -> String {
    tr_with("runs-on-older", &[("machine", machine.into())])
}

/// "It won't come back"'s title.
pub(crate) fn give_up_title(machine: &str) -> String {
    tr_with("give-up-title", &[("machine", machine.into())])
}

/// "It won't come back"'s body, naming the selected Machine while there is
/// one.
pub(crate) fn give_up_body(selected: Option<&str>, machine: &str) -> String {
    match selected {
        Some(selected) => tr_with(
            "give-up-body",
            &[("selected", selected.into()), ("machine", machine.into())],
        ),
        None => tr_with("give-up-body-alone", &[("machine", machine.into())]),
    }
}

/// The members that will hear of a choice later.
pub(crate) fn unheard(machines: &[String]) -> String {
    tr_with(
        "give-up-unreachable",
        &[("machines", machines.join(", ").into())],
    )
}

/// What removing the selected Machine adds to the removal's question.
pub(crate) fn remove_selected(machine: &str) -> String {
    tr_with("give-up-remove-selected", &[("machine", machine.into())])
}

/// The choosing dialog's title.
pub(crate) fn choose_title(machine: &str) -> String {
    tr_with("choose-machine-title", &[("machine", machine.into())])
}

/// Its first sentence on a move.
pub(crate) fn moves_from(machine: &str) -> String {
    tr_with("choose-machine-move", &[("machine", machine.into())])
}

/// A pickup's ready marker.
pub(crate) fn marked(marker: &str) -> String {
    tr_with("choose-machine-marked", &[("marker", marker.into())])
}

/// The repositories the chosen Machine doesn't have.
pub(crate) fn not_on(machine: &str, repositories: &[String]) -> String {
    tr_with(
        "choose-machine-missing",
        &[
            ("machine", machine.into()),
            ("repositories", repositories.join(", ").into()),
        ],
    )
}

/// The dialog's button.
pub(crate) fn run_on(machine: &str) -> String {
    tr_with("choose-machine-ok", &[("machine", machine.into())])
}

/// While the target's automations are read.
pub(crate) fn reading(machine: &str) -> String {
    tr_with("choose-machine-reading", &[("machine", machine.into())])
}

/// The target declares no automation.
pub(crate) fn nothing_declared(machine: &str) -> String {
    tr_with("choose-machine-empty", &[("machine", machine.into())])
}

/// The target's automations couldn't be read.
pub(crate) fn read_failed(machine: &str) -> String {
    tr_with("choose-machine-failed", &[("machine", machine.into())])
}

/// The selected Machine didn't answer, so what runs there ticked nothing.
pub(crate) fn selected_unread(machine: &str) -> String {
    tr_with(
        "choose-machine-selected-unread",
        &[("machine", machine.into())],
    )
}

/// An automation changed between the dialog showing it and turning it on.
pub(crate) fn changed_meanwhile(name: &str) -> String {
    tr_with("choose-machine-changed", &[("name", name.into())])
}
