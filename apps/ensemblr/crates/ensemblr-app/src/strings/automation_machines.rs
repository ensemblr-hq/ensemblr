//! Which Machine runs automations, in words (ADR 0276, 0316): the Default
//! Machine card of You → Automations, Runs on of Repository → Automations, the
//! dialog that chooses a Machine and giving one up.

use ensemblr_lang::Msg;

use crate::model::Connection;
use crate::model::automation_machines::Off;
use crate::strings::{msg, tr, tr_with};

pub(crate) const AS_SET: Msg = msg("automation-machines-limit-as-set");
pub(crate) const COPY_NOTE: Msg = msg("automation-machines-copy-note");

pub(crate) const RUNS_ON_TITLE: Msg = msg("runs-on-title");
pub(crate) const RUNS_ON_BODY: Msg = msg("runs-on-body");
/// What removing the selected Machine adds to the removal's question.
pub(crate) const REMOVE_SELECTED: Msg = msg("give-up-remove-selected");
pub(crate) const RUNS_ON_CHOOSE: Msg = msg("runs-on-choose");
pub(crate) const STOPPED: Msg = msg("runs-on-stopped");
pub(crate) const STOP_WAITING: Msg = msg("runs-on-give-up");
pub(crate) const LIMITS: Msg = msg("runs-on-limits");

pub(crate) const GIVE_UP_OK: Msg = msg("give-up-ok");

pub(crate) const MOVE_TURN_ON: Msg = msg("choose-machine-turn-on");
pub(crate) const FIRST: Msg = msg("choose-machine-first");
/// That the default or a repository's Machine changed under the dialog.
pub(crate) const STALE: Msg = msg("choose-machine-stale");
pub(crate) const WORKING: Msg = msg("choose-machine-working");
pub(crate) const EXCEPT: Msg = msg("runs-on-except");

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

/// Why the picker can't choose a Machine reached like `contact`; `None` when
/// it answers.
pub(crate) fn contact_state(contact: Connection) -> Option<&'static str> {
    match contact {
        Connection::Ready => None,
        Connection::Connecting => Some(tr("automation-machines-state-connecting")),
        Connection::Unreachable => Some(tr("automation-machines-state-unreachable")),
        Connection::Incompatible => Some(tr("automation-machines-state-needs-update")),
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

/// What a sentence calls a repository without a git remote.
pub(crate) fn no_remote_repository() -> &'static str {
    tr("automation-machines-no-remote-repository")
}

/// The alert about `machine` while it still works on issues this repository
/// shares with another.
pub(crate) fn waiting_shared(machine: &str, contact: Connection) -> String {
    let args = [("machine", machine.into())];
    match contact {
        Connection::Ready | Connection::Connecting => tr_with("runs-on-waiting-shared", &args),
        Connection::Unreachable => tr_with("runs-on-waiting-shared-unreachable", &args),
        Connection::Incompatible => tr_with("runs-on-waiting-shared-older", &args),
    }
}

/// A repository and the `machine` of its own, under the default; `None` once
/// that left the Fleet.
pub(crate) fn exception(repository: &str, machine: Option<&str>) -> String {
    let Some(machine) = machine else {
        return tr_with(
            "runs-on-exception-removed",
            &[("repository", repository.into())],
        );
    };
    tr_with(
        "runs-on-exception",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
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

/// The title of the question behind Stop waiting.
pub(crate) fn give_up_title(machine: &str) -> String {
    tr_with("give-up-title", &[("machine", machine.into())])
}

/// What giving up on a Machine does, naming the selected one while there is
/// one.
pub(crate) fn give_up_body(selected: Option<&str>) -> String {
    match selected {
        Some(selected) => tr_with("give-up-body", &[("selected", selected.into())]),
        None => tr("give-up-body-alone").to_owned(),
    }
}

/// What `machine` can do while it is on somewhere out of the Fleet's reach.
pub(crate) fn still_on(machine: &str) -> String {
    tr_with("give-up-still-on", &[("machine", machine.into())])
}

/// What removing the Machine of `repositories`, which have a choice of their
/// own, adds to the removal's question.
pub(crate) fn remove_repositories(repositories: &str) -> String {
    tr_with(
        "give-up-remove-repositories",
        &[("repositories", repositories.into())],
    )
}

/// The members that will hear of a choice later.
pub(crate) fn unheard(machines: &[String]) -> String {
    tr_with(
        "give-up-unreachable",
        &[("machines", machines.join(", ").into())],
    )
}

/// The choosing dialog's title.
pub(crate) fn choose_title(machine: &str) -> String {
    tr_with("choose-machine-title", &[("machine", machine.into())])
}

/// The choosing dialog's title for the repositories `repository` names.
pub(crate) fn choose_repository_title(repository: &str, machine: &str) -> String {
    tr_with(
        "choose-machine-title-repository",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
    )
}

/// The same when they go by the default again, which `machine` is.
pub(crate) fn follow_title(repository: &str, machine: &str) -> String {
    tr_with(
        "choose-machine-title-follow",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
    )
}

/// Its first sentence on a move: `count` Machines named `machines` finish what
/// they started for `repositories`, or for all when the default moves.
pub(crate) fn moves_from(machines: &str, count: usize, repositories: Option<&str>) -> String {
    let (machines, count) = (("machine", machines.into()), ("count", count.into()));
    match repositories {
        Some(repositories) => tr_with(
            "choose-machine-move",
            &[machines, count, ("repositories", repositories.into())],
        ),
        None => tr_with("choose-machine-move-default", &[machines, count]),
    }
}

/// The repositories that move with the default.
pub(crate) fn moves(repositories: &[String]) -> String {
    tr_with(
        "choose-machine-moves",
        &[
            ("repositories", repositories.join(", ").into()),
            ("count", repositories.len().into()),
        ],
    )
}

/// The same when a repository keeps its Machine and stops following.
pub(crate) fn stays(repository: &str, machine: &str) -> String {
    tr_with(
        "choose-machine-stays",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
    )
}

/// The same when a repository follows the default on the Machine it has.
pub(crate) fn follows_default(repository: &str) -> String {
    tr_with(
        "choose-machine-follows",
        &[("repository", repository.into())],
    )
}

/// The same for a repository nothing ran yet.
pub(crate) fn first_of(repository: &str) -> String {
    tr_with(
        "choose-machine-first-repository",
        &[("repository", repository.into())],
    )
}

/// A repository the default's choice leaves on the `machine` of its own; `None`
/// once that left the Fleet.
pub(crate) fn stays_own(repository: &str, machine: Option<&str>) -> String {
    let Some(machine) = machine else {
        return tr_with(
            "choose-machine-stays-removed",
            &[("repository", repository.into())],
        );
    };
    tr_with(
        "choose-machine-stays-own",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
    )
}

/// What a `machine` without `repositories` means for the choice.
pub(crate) fn not_cloned(repositories: &[String], machine: &str) -> String {
    tr_with(
        "choose-machine-not-cloned",
        &[
            ("repository", repositories.join(", ").into()),
            ("count", repositories.len().into()),
            ("machine", machine.into()),
        ],
    )
}

/// Why a choice is refused: what `first` and `second` share, a `source` called
/// `name`.
pub(crate) fn shared(first: &str, second: &str, source: &str, name: &str) -> String {
    tr_with(
        "choose-machine-shared",
        &[
            ("first", first.into()),
            ("second", second.into()),
            ("source", source.into()),
            ("name", name.into()),
        ],
    )
}

/// The two ways out of that refusal besides running both together.
pub(crate) fn shared_fix(machine: &str, second: &str) -> String {
    tr_with(
        "choose-machine-shared-fix",
        &[("machine", machine.into()), ("second", second.into())],
    )
}

/// The button that moves `count` repositories that share issues to `machine`.
pub(crate) fn run_together(machine: &str, count: usize) -> String {
    tr_with(
        "choose-machine-run-together",
        &[("machine", machine.into()), ("count", count.into())],
    )
}

/// The button that opens the Issues page of `repository`.
pub(crate) fn issues_of(repository: &str) -> String {
    tr_with(
        "choose-machine-issues-of",
        &[("repository", repository.into())],
    )
}

/// A pickup's ready marker.
pub(crate) fn marked(marker: &str) -> String {
    tr_with("choose-machine-marked", &[("marker", marker.into())])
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

/// The target has the repositories `repository` names, which declare nothing.
pub(crate) fn nothing_declared_by(repository: &str, machine: &str) -> String {
    tr_with(
        "choose-machine-empty-repository",
        &[
            ("repository", repository.into()),
            ("machine", machine.into()),
        ],
    )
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

/// The switches of `names` that `machine` had turned before a refusal.
pub(crate) fn switched(machine: &str, names: &[String]) -> String {
    tr_with(
        "choose-machine-switched",
        &[
            ("machine", machine.into()),
            ("names", names.join(", ").into()),
        ],
    )
}
