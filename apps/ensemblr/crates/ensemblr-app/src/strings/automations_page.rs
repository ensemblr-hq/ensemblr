//! The words of Repository → Automations and You → Automations (ADR 0315):
//! the page, the row's status line and its buttons, the Add and Edit dialog
//! and the runs dialog. Names of Machines, Workspaces, trackers and
//! automations are arguments, never translated.

use ensemblr_core::integrations::{IssueSource, LinkTracker};
use ensemblr_lang::Msg;

use super::automations::{latest_run, outcome};
use super::{issue_links, pickup};
use crate::model::automation_machines::lack::cli;
use crate::model::automations::compact_span;
use crate::model::automations::status::{Away, Cause, Hold, Ran};
use crate::strings::{msg, tr, tr_with};

pub(crate) const ADD: Msg = msg("automations-page-add");
pub(crate) const ADD_PICKUP: Msg = msg("automations-page-add-pickup");
pub(crate) const ADD_COMMAND: Msg = msg("automations-page-add-command");
pub(crate) const ADD_PICKUP_BUTTON: Msg = msg("automations-page-add-pickup-button");
pub(crate) const ADD_COMMAND_BUTTON: Msg = msg("automations-page-add-command-button");
pub(crate) const ADD_OWN: Msg = msg("automations-page-add-own");
pub(crate) const FACTORY: Msg = msg("automations-page-factory");
pub(crate) const ADD_FACTORY: Msg = msg("automations-page-add-factory");
pub(crate) const FACTORY_BUTTON: Msg = msg("automations-page-factory-button");
pub(crate) const FACTORY_BODY: Msg = msg("automations-page-factory-body");
pub(crate) const CREATING: Msg = msg("automations-page-creating");
pub(crate) const RUNS_ON: Msg = msg("automations-page-runs-on");
pub(crate) const CHANGE_DEFAULT: Msg = msg("automations-page-change-default");
pub(crate) const NEW_WORKSPACE: Msg = msg("automations-page-new-workspace");
pub(crate) const ISSUES_FROM: Msg = msg("automations-page-issues-from");
pub(crate) const EDIT_IN_ISSUES: Msg = msg("automations-page-edit-in-issues");
pub(crate) const PICKUPS: Msg = msg("automations-page-pickups");
pub(crate) const COMMANDS: Msg = msg("automations-page-commands");
pub(crate) const LINK_ISSUES: Msg = msg("automations-page-link-issues");
pub(crate) const EDIT: Msg = msg("automations-page-edit");
pub(crate) const SHOW_RUN: Msg = msg("automations-page-show-run");
pub(crate) const RUNS: Msg = msg("automations-page-runs");
/// That a pickup has nothing to take issues from yet.
pub(crate) const FORM_NO_SOURCE: Msg = msg("automations-page-form-no-source");
pub(crate) const FORM_COMMAND_TITLE: Msg = msg("automations-page-form-command-title");
pub(crate) const FORM_COMMAND: Msg = msg("automations-page-form-command");
pub(crate) const FORM_TIMEOUT: Msg = msg("automations-page-form-timeout");
pub(crate) const FORM_SAVE_IN: Msg = msg("automations-page-form-save-in");
pub(crate) const FORM_NEW_WORKSPACE: Msg = msg("automations-page-form-new-workspace");
pub(crate) const PROBLEM_COMMAND: Msg = msg("automations-page-problem-command");
pub(crate) const PROBLEM_TIMEOUT: Msg = msg("automations-page-problem-timeout");
pub(crate) const BUSY: Msg = msg("automations-page-busy");
pub(crate) const AT_ONCE: Msg = msg("automations-page-at-once");
pub(crate) const AT_ONCE_LINE: Msg = msg("automations-page-at-once-line");
/// Under the title Repositories, while a Machine can be chosen for each.
pub(crate) const REPOSITORIES_LINE: Msg = msg("automations-page-repositories-line");
/// Shows the whole of a prompt or command that was cut.
pub(crate) const SHOW_ALL: Msg = msg("automations-page-show-all");
/// Cuts it again.
pub(crate) const SHOW_LESS: Msg = msg("automations-page-show-less");
/// The overview's line of a repository whose own page says what holds it.
pub(crate) const CANT_RUN_SEE: Msg = msg("automations-page-cant-run-see");
pub(crate) const REPOSITORIES: Msg = msg("automations-page-repositories");
pub(crate) const FAILING: Msg = msg("automations-page-failing");
pub(crate) const TURNED_OFF: Msg = msg("automations-page-turned-off");
pub(crate) const IDLE: Msg = msg("automations-page-idle");
pub(crate) const RUNS_READING: Msg = msg("automations-page-runs-reading");
pub(crate) const RUNS_KEPT: Msg = msg("automations-page-runs-kept");
pub(crate) const RUNS_LOG: Msg = msg("automations-page-runs-log");
pub(crate) const TODAY: Msg = msg("automations-page-today");
pub(crate) const YESTERDAY: Msg = msg("automations-page-yesterday");
pub(crate) const NONE: Msg = msg("automations-page-none");
pub(crate) const NONE_HINT: Msg = msg("automations-page-none-hint");

/// The question's words over a removal from `workspace`, whose merged block
/// keeps running until the branch is merged.
pub(crate) fn remove_body(workspace: &str) -> String {
    tr_with(
        "automations-page-remove-body",
        &[("workspace", workspace.into())],
    )
}

/// The same for a removal with no Workspace yet.
pub(crate) fn remove_body_new() -> &'static str {
    tr("automations-page-remove-body-new")
}

/// Under a pickup's title: the `sources` its issues come from, joined.
pub(crate) fn form_issues_from(sources: &str) -> String {
    tr_with(
        "automations-page-form-issues-from",
        &[("sources", sources.into())],
    )
}

/// What comes after an Add, saved into `workspace`, or a new one.
pub(crate) fn form_next(workspace: Option<&str>) -> String {
    workspace.map_or_else(
        || tr("automations-page-form-next").to_owned(),
        |workspace| {
            tr_with(
                "automations-page-form-next-in",
                &[("workspace", workspace.into())],
            )
        },
    )
}

/// What comes after an Edit that changes what was approved.
pub(crate) fn form_again(workspace: Option<&str>) -> String {
    workspace.map_or_else(
        || tr("automations-page-form-again").to_owned(),
        |workspace| {
            tr_with(
                "automations-page-form-again-in",
                &[("workspace", workspace.into())],
            )
        },
    )
}

/// In Edit, that the merged block of `name` changed under the dialog.
pub(crate) fn form_base_changed(name: &str) -> String {
    tr_with(
        "automations-page-form-base-changed",
        &[("name", name.into())],
    )
}

/// In Edit, that `workspace` holds another version of `name`.
pub(crate) fn form_other_block(workspace: &str, name: &str) -> String {
    tr_with(
        "automations-page-form-other-block",
        &[("workspace", workspace.into()), ("name", name.into())],
    )
}

/// That `workspace` went before a removal or a kept block was written there.
pub(crate) fn target_gone(workspace: &str) -> String {
    tr_with(
        "automations-page-target-gone",
        &[("workspace", workspace.into())],
    )
}

/// The picker's entry that follows the default, which `machine` is.
pub(crate) fn use_default(machine: &str) -> String {
    tr_with(
        "automations-page-use-default",
        &[("machine", machine.into())],
    )
}

/// Under a picker's Machine that has no clone of the repository.
pub(crate) const NOT_CLONED_THERE: Msg = msg("automations-page-not-cloned-there");

/// The line under Runs on for a repository that goes by the default.
pub(crate) fn line_follows() -> &'static str {
    tr("automations-page-line-follows")
}

/// The line under Runs on for a repository with a Machine of its own.
pub(crate) fn line_own(default: Option<&str>) -> String {
    default.map_or_else(
        || tr("automations-page-line-own-alone").to_owned(),
        |default| tr_with("automations-page-line-own", &[("machine", default.into())]),
    )
}

/// The line under Runs on for a repository without a git remote, which the
/// default `lacking` it names can't run.
pub(crate) fn line_no_remote(lacking: Option<&str>) -> String {
    lacking.map_or_else(
        || tr("automations-page-line-no-remote").to_owned(),
        |machine| {
            tr_with(
                "automations-page-line-no-remote-elsewhere",
                &[("machine", machine.into())],
            )
        },
    )
}

/// The line under Runs on while `first` and `second` take the same issues on
/// two Machines, `second` on `machine`.
pub(crate) fn line_same_issues(first: &str, second: &str, machine: &str) -> String {
    tr_with(
        "automations-page-line-same-issues",
        &[
            ("first", first.into()),
            ("second", second.into()),
            ("machine", machine.into()),
        ],
    )
}

/// The line under Runs on while `from`, `count` of them, still stop work on
/// issues this repository shares.
pub(crate) fn line_stopping_shared(to: &str, from: &str, count: usize) -> String {
    tr_with(
        "automations-page-line-stopping-shared",
        &[
            ("to", to.into()),
            ("from", from.into()),
            ("count", count.into()),
        ],
    )
}

/// The line under Runs on for a Machine outside the Fleet.
pub(crate) fn line_outside(machine: &str) -> String {
    tr_with(
        "automations-page-line-outside",
        &[("machine", machine.into())],
    )
}

/// The line under Runs on with no Fleet.
pub(crate) fn line_no_fleet() -> &'static str {
    tr("automations-page-line-no-fleet")
}

/// The line under Runs on with no Machine chosen.
pub(crate) fn line_none() -> &'static str {
    tr("automations-page-line-none")
}

/// The line under Runs on once the repository's own Machine left the Fleet.
pub(crate) fn line_removed() -> &'static str {
    tr("automations-page-line-removed")
}

/// The line under Runs on while `machine` is dialed.
pub(crate) fn line_connecting(machine: &str) -> String {
    tr_with(
        "automations-page-connecting",
        &[("machine", machine.into())],
    )
}

/// The line under Runs on while `machine` can't be reached.
pub(crate) fn line_unreachable(machine: &str) -> String {
    tr_with(
        "automations-page-line-unreachable",
        &[("machine", machine.into())],
    )
}

/// The line under Runs on for a `machine` of another version.
pub(crate) fn line_outdated(machine: &str) -> String {
    tr_with(
        "automations-page-line-outdated",
        &[("machine", machine.into())],
    )
}

/// The line under Runs on while `from` still stops; `count` of them.
pub(crate) fn line_stopping(to: &str, from: &str, count: usize) -> String {
    tr_with(
        "automations-page-line-stopping",
        &[
            ("to", to.into()),
            ("from", from.into()),
            ("count", count.into()),
        ],
    )
}

/// The line under Runs on while `machine` asks the Fleet.
pub(crate) fn line_asking(machine: &str) -> String {
    tr_with(
        "automations-page-line-asking",
        &[("machine", machine.into())],
    )
}

/// The line under Runs on when the repository isn't on `machine`.
pub(crate) fn line_not_cloned(machine: &str) -> String {
    tr_with(
        "automations-page-line-not-cloned",
        &[("machine", machine.into())],
    )
}

/// The linked names of one tracker.
pub(crate) fn source(names: &str, tracker: LinkTracker) -> String {
    tr_with("automations-page-source", &source_args(names, tracker))
}

/// The same under Issues from, with the list they come from: the user's own
/// when they were `picked`, else the settings file's, in backticks.
pub(crate) fn source_from(names: &str, tracker: LinkTracker, picked: bool) -> String {
    let args = source_args(names, tracker);
    if picked {
        tr_with("automations-page-source-own", &args)
    } else {
        tr_with("automations-page-source-file", &args)
    }
}

/// What both name: the linked `names` and their `tracker`.
fn source_args(names: &str, tracker: LinkTracker) -> [(&'static str, ensemblr_lang::Arg); 2] {
    [
        ("names", names.into()),
        ("tracker", issue_links::tracker(tracker).into()),
    ]
}

/// The ready marker a pickup row looks for.
pub(crate) fn marked(marker: &str) -> String {
    tr_with("automations-page-marked", &[("marker", marker.into())])
}

/// That nothing runs in a repository, and why.
pub(crate) fn cant_run(cause: &str) -> String {
    tr_with("automations-page-cant-run", &[("cause", cause.into())])
}

/// How many Sessions and commands a repository has at work.
pub(crate) fn at_work(count: usize) -> String {
    tr_with("automations-page-at-work", &[("count", count.into())])
}

/// That the `machines` can't be reached, so some repositories are missing.
pub(crate) fn missing(machines: &str) -> String {
    tr_with("automations-page-missing", &[("machines", machines.into())])
}

/// The title of the runs dialog of `name`.
pub(crate) fn runs_title(name: &str) -> String {
    tr_with("automations-page-runs-title", &[("name", name.into())])
}

/// The times a folded line of runs spans.
pub(crate) fn runs_span(from: &str, to: &str) -> String {
    tr_with(
        "automations-page-runs-span",
        &[("from", from.into()), ("to", to.into())],
    )
}

/// That `count` runs in a row found nothing.
pub(crate) fn runs_empty(count: usize) -> String {
    tr_with("automations-page-runs-empty", &[("count", count.into())])
}

/// How many of the `count` issues a run took it `started`.
pub(crate) fn runs_started(started: usize, count: usize) -> String {
    if started == count {
        return tr_with("automations-page-runs-started", &[("count", count.into())]);
    }
    tr_with(
        "automations-page-runs-started-of",
        &[("started", started.into()), ("count", count.into())],
    )
}

/// How many issues a run left out.
pub(crate) fn runs_left_out(count: usize) -> String {
    tr_with("automations-page-runs-left-out", &[("count", count.into())])
}

/// How a run ended and why.
pub(crate) fn runs_ended(outcome: &str, reason: &str) -> String {
    tr_with(
        "automations-page-runs-ended",
        &[("outcome", outcome.into()), ("reason", reason.into())],
    )
}

/// The button that opens the Automations page of `repository`.
pub(crate) fn open_automations_of(repository: &str) -> String {
    tr_with(
        "automations-page-open-automations-of",
        &[("repository", repository.into())],
    )
}

/// The button that opens `workspace`.
pub(crate) fn open(workspace: &str) -> String {
    tr_with("automations-page-open", &[("workspace", workspace.into())])
}

/// The button that connects `tracker`.
pub(crate) fn connect(tracker: IssueSource) -> String {
    tr_with(
        "automations-page-connect",
        &[("tracker", tracker.name().into())],
    )
}

/// The button that opens where the CLI for `tracker`'s issues is installed.
pub(crate) fn install(tracker: IssueSource) -> String {
    tr_with(
        "automations-page-install-cli",
        &[("cli", cli(tracker).into())],
    )
}

/// That a row is off, and why its switch doesn't work when it is `blocked`.
fn off(blocked: Option<&(Away, String)>) -> String {
    let Some((why, machine)) = blocked else {
        return tr("automations-page-off").to_owned();
    };
    let machine = [("machine", machine.as_str().into())];
    match why {
        Away::NoMachine => tr("automations-page-off-no-machine").to_owned(),
        Away::Connecting => tr_with("automations-page-off-connecting", &machine),
        Away::Unreachable => tr("automations-page-off-unreachable").to_owned(),
        Away::Outdated => tr_with("automations-page-off-outdated", &machine),
        Away::NotCloned => tr_with("automations-page-off-not-cloned", &machine),
    }
}

/// Why the runner can't run a row that is on.
fn away(why: Away, machine: &str) -> String {
    let machine = [("machine", machine.into())];
    match why {
        Away::NoMachine => tr("automations-page-no-machine").to_owned(),
        Away::Connecting => tr_with("automations-page-connecting", &machine),
        Away::Unreachable => tr_with("automations-page-unreachable", &machine),
        Away::Outdated => tr_with("automations-page-outdated", &machine),
        Away::NotCloned => tr_with("automations-page-not-cloned", &machine),
    }
}

/// When the next run is due, in `span` milliseconds.
fn next(span: i64) -> String {
    tr_with(
        "automations-page-next",
        &[("span", compact_span(span).into())],
    )
}

/// `head` and what follows it, on one line.
fn joined(head: String, tail: Option<String>) -> String {
    match tail {
        Some(tail) => format!("{head} · {tail}"),
        None => head,
    }
}

/// What the latest run of a row did, `ago` milliseconds ago.
fn ran(ran: &Ran, ago: i64) -> String {
    let span = compact_span(ago);
    match ran {
        Ran::Command(result) => latest_run(outcome(*result), &span, None),
        Ran::Started { started, of } if started == of => tr_with(
            "automations-page-started",
            &[("ago", span.as_str().into()), ("count", (*of).into())],
        ),
        Ran::Started { started, of } => tr_with(
            "automations-page-started-of",
            &[
                ("ago", span.as_str().into()),
                ("started", (*started).into()),
                ("count", (*of).into()),
            ],
        ),
        Ran::NoneReady => tr_with(
            "automations-page-none-ready",
            &[("ago", span.as_str().into())],
        ),
        Ran::ArchiveCheck => tr_with("automations-page-checked", &[("ago", span.as_str().into())]),
    }
}

/// The sentence of a failed latest run.
fn failed(ago: i64, exit: Option<i32>, reason: Option<&str>) -> String {
    let span = compact_span(ago);
    let ago = ("ago", span.as_str().into());
    match (reason, exit) {
        (Some(reason), _) => tr_with(
            "automations-page-failed-reason",
            &[ago, ("reason", reason.into())],
        ),
        (None, Some(code)) => tr_with(
            "automations-page-failed-exit",
            &[ago, ("code", i64::from(code).into())],
        ),
        (None, None) => tr_with("automations-page-failed", &[ago]),
    }
}

/// How long a run took, `span` milliseconds.
pub(crate) fn took(span: i64) -> String {
    tr_with(
        "automations-page-took",
        &[("span", compact_span(span).into())],
    )
}

/// What changed since a row was turned on: its `command`, or a pickup's status
/// or prompt.
fn changed(command: bool) -> &'static str {
    if command {
        tr("automations-page-command-changed")
    } else {
        tr("automations-page-prompt-changed")
    }
}

/// That `machine` isn't signed in to `tracker`; for a forge, whose command
/// follows, also on which computer to run it.
fn signed_out(machine: &str, tracker: IssueSource) -> String {
    let args = [
        ("machine", machine.into()),
        ("tracker", tracker.name().into()),
    ];
    match tracker {
        IssueSource::Github | IssueSource::Gitlab => {
            tr_with("automations-page-signed-out-command", &args)
        }
        _ => tr_with("automations-page-signed-out", &args),
    }
}

/// What the `hold` of a row that is on says: its own words, or that the Runs on
/// card has them.
fn held(hold: &Hold) -> String {
    match hold {
        Hold::RepositoryUnreadable { machine } => {
            super::automations::repository_unreadable(machine)
        }
        Hold::UnknownWork(work) => super::automations::unknown_work(&work.machine, &work.workspace),
        Hold::SharedIssues {
            repository,
            machine,
        } => tr_with(
            "automations-page-shares-issues",
            &[
                ("repository", repository.as_str().into()),
                ("machine", machine.as_str().into()),
            ],
        ),
        Hold::TurnedAway { machine, by } => super::automations::turned_away(machine, by),
        Hold::Passing => tr("automations-page-held").to_owned(),
    }
}

/// What a problem of one source says over the result of a pickup that another
/// source still feeds: `cause`, and that its issues are skipped.
pub(crate) fn skipped(cause: &Cause) -> String {
    match cause {
        Cause::SignedOut { machine, tracker } => {
            let args = [
                ("machine", machine.as_str().into()),
                ("tracker", tracker.name().into()),
            ];
            match tracker {
                IssueSource::Github | IssueSource::Gitlab => {
                    tr_with("automations-page-signed-out-skipped-command", &args)
                }
                _ => tr_with("automations-page-signed-out-skipped", &args),
            }
        }
        Cause::CliMissing { machine, tracker } => tr_with(
            "automations-page-cli-missing-skipped",
            &[
                ("cli", cli(*tracker).into()),
                ("machine", machine.as_str().into()),
                ("tracker", tracker.name().into()),
            ],
        ),
        _ => status(cause),
    }
}

/// The status line of a row on the repository's own page, whose Runs on card
/// says once what holds every row; `None` when that is all there is to say.
pub(crate) fn row_status(cause: &Cause) -> Option<String> {
    match cause {
        Cause::Away {
            why: Away::Unreachable,
            ..
        } => None,
        Cause::Held(Hold::Passing | Hold::UnknownWork(_)) => {
            Some(tr("automations-page-held").to_owned())
        }
        Cause::Held(_) => Some(tr("automations-page-stopped").to_owned()),
        _ => Some(status(cause)),
    }
}

/// What `machine` lacks to read `tracker`'s issues: the CLI when it is
/// `missing`, else a sign-in.
fn lacking(machine: &str, tracker: IssueSource, missing: bool) -> String {
    if !missing {
        return signed_out(machine, tracker);
    }
    tr_with(
        "automations-page-cli-missing",
        &[("cli", cli(tracker).into()), ("machine", machine.into())],
    )
}

/// The status line of a row: `cause` in words.
pub(crate) fn status(cause: &Cause) -> String {
    match cause {
        Cause::NotMerged { workspace } => tr_with(
            "automations-page-not-merged",
            &[("workspace", workspace.as_str().into())],
        ),
        Cause::Off { blocked } => off(blocked.as_ref()),
        Cause::Changed { command } => changed(*command).to_owned(),
        Cause::LinksChanged => tr("automations-page-links-changed").to_owned(),
        Cause::RepositoryChanged(notice) => notice
            .as_ref()
            .and_then(pickup::repository_changed)
            .unwrap_or_else(|| tr("automations-page-repository-changed").to_owned()),
        Cause::Away { why, machine } => away(*why, machine),
        Cause::Waiting { machines } => tr_with(
            "automations-page-waiting",
            &[("machines", machines.as_str().into())],
        ),
        Cause::Held(hold) => held(hold),
        Cause::SignedOut { machine, tracker } | Cause::CliMissing { machine, tracker } => {
            let missing = matches!(cause, Cause::CliMissing { .. });
            lacking(machine, *tracker, missing)
        }
        Cause::NoSource => tr("automations-page-no-source").to_owned(),
        Cause::Links(notice) | Cause::Notice(notice) => pickup::run_notice(notice),
        Cause::UnknownMarker { marker } => tr_with(
            "automations-page-unknown-marker",
            &[("marker", marker.as_str().into())],
        ),
        Cause::Failed {
            ago, exit, reason, ..
        } => failed(*ago, *exit, reason.as_deref()),
        Cause::Running { span } => tr_with(
            "automations-page-running",
            &[("span", compact_span(*span).into())],
        ),
        Cause::AtLimit { active, limit } => {
            format!("{}.", pickup::at_work(*active, *limit))
        }
        Cause::Ran {
            ago,
            ran: what,
            next: due,
        } => joined(ran(what, *ago), due.map(next)),
        Cause::NeverRan { next: due } => joined(
            super::automations::NEVER_RAN.get().to_owned(),
            due.map(next),
        ),
        Cause::Reading => super::automations::LOADING.get().to_owned(),
    }
}
