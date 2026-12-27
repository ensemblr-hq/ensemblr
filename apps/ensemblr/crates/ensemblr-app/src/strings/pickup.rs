//! Issue pickup in words (ADR 0275): Repository → Scripts' section, its
//! dialog, the ready marker's menu and a run's record. Tracker, forge and
//! branch names are arguments, never translated.

use ensemblr_client::integrations::SourceProblem;
use ensemblr_client::{ARCHIVE_CHECK_REASON, PickupNotice};
use ensemblr_core::automation::pickup::BATCH_MAX;
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueSource;
use ensemblr_lang::Msg;

use crate::model::pickup::Problem;
use crate::model::pickup_choices::{Held, MarkerKind, Missing};
use crate::strings::{msg, tr, tr_with};

pub(crate) const TITLE: Msg = msg("pickup-title");
pub(crate) const INTRO: Msg = msg("pickup-intro");
pub(crate) const EMPTY: Msg = msg("pickup-empty");
pub(crate) const LOADING: Msg = msg("pickup-loading");
pub(crate) const ADD: Msg = msg("pickup-add");
pub(crate) const EDIT: Msg = msg("pickup-edit");
pub(crate) const REMOVE: Msg = msg("pickup-remove");
pub(crate) const KEEP: Msg = msg("pickup-keep");
pub(crate) const CHOOSE: Msg = msg("pickup-choose");
pub(crate) const MORE: Msg = msg("pickup-more");
pub(crate) const FILE_CHANGED: Msg = msg("pickup-file-changed");
pub(crate) const FILE_UNWRITABLE: Msg = msg("pickup-file-unwritable");
pub(crate) const SCOPE_TITLE: Msg = msg("pickup-scope-title");
pub(crate) const LINEAR_TEAMS: Msg = msg("pickup-scope-linear-teams");
pub(crate) const LINEAR_TEAMS_ALL: Msg = msg("pickup-scope-linear-teams-all");
pub(crate) const LINEAR_TEAMS_HINT: Msg = msg("pickup-scope-linear-teams-hint");
pub(crate) const LINEAR_PROJECTS: Msg = msg("pickup-scope-linear-projects");
pub(crate) const LINEAR_PROJECTS_ALL: Msg = msg("pickup-scope-linear-projects-all");
pub(crate) const KANEO_PROJECTS: Msg = msg("pickup-scope-kaneo-projects");
pub(crate) const ADD_TEAM: Msg = msg("pickup-scope-add-team");
pub(crate) const ADD_LINEAR_PROJECT: Msg = msg("pickup-scope-add-linear-project");
pub(crate) const ADD_KANEO_PROJECT: Msg = msg("pickup-scope-add-kaneo-project");
pub(crate) const FROM_APP: Msg = msg("pickup-scope-from-app");
pub(crate) const MERGED_NONE: Msg = msg("pickup-scope-merged-none");
pub(crate) const UNKNOWN: Msg = msg("pickup-scope-unknown");
pub(crate) const REPOSITORY: Msg = msg("pickup-scope-repository");
pub(crate) const MARKED: Msg = msg("pickup-row-marked");
pub(crate) const CHANGED: Msg = msg("pickup-row-changed");
pub(crate) const LINKS_CHANGED: Msg = msg("pickup-row-links-changed");
pub(crate) const NOT_MERGED: Msg = msg("pickup-row-not-merged");
pub(crate) const SWITCH_NOT_MERGED: Msg = msg("pickup-row-switch-not-merged");
pub(crate) const FORM_ADD_TITLE: Msg = msg("pickup-form-add-title");
pub(crate) const FORM_NAME: Msg = msg("pickup-form-name");
pub(crate) const FORM_PROMPT: Msg = msg("pickup-form-prompt");
pub(crate) const FORM_PROMPT_HINT: Msg = msg("pickup-form-prompt-hint");
pub(crate) const FORM_EVERY: Msg = msg("pickup-form-every");
pub(crate) const FORM_AT_MOST: Msg = msg("pickup-form-at-most");
pub(crate) const FORM_AT_MOST_UNIT: Msg = msg("pickup-form-at-most-unit");
pub(crate) const FORM_AT_MOST_UNIT_BATCHED: Msg = msg("pickup-form-at-most-unit-batched");
pub(crate) const FORM_BATCH: Msg = msg("pickup-form-batch");
pub(crate) const BATCHED: Msg = msg("pickup-row-batched");
pub(crate) const UNBATCHED: Msg = msg("pickup-row-unbatched");
pub(crate) const FORM_TURNS_OFF: Msg = msg("pickup-form-turns-off");
pub(crate) const FORM_STALE: Msg = msg("pickup-form-stale");
pub(crate) const FORM_ADD: Msg = msg("pickup-form-add");
pub(crate) const FORM_SAVE: Msg = msg("pickup-form-save");
pub(crate) const FORM_SAVING: Msg = msg("pickup-form-saving");
pub(crate) const READING_STATUSES: Msg = msg("pickup-choices-reading");
pub(crate) const NO_TEAM: Msg = msg("pickup-choices-no-team");
pub(crate) const NO_PROJECT: Msg = msg("pickup-choices-no-project");
pub(crate) const REMOVE_OK: Msg = msg("pickup-remove-ok");
pub(crate) const SHOW_RUN: Msg = msg("pickup-run-show");
pub(crate) const STARTED: Msg = msg("pickup-run-started");
pub(crate) const LEFT_OUT: Msg = msg("pickup-run-left-out");
pub(crate) const TAKEN: Msg = msg("pickup-run-taken");
pub(crate) const OVER_LIMIT: Msg = msg("pickup-run-over-limit");
pub(crate) const INTERRUPTED: Msg = msg("pickup-run-interrupted");
pub(crate) const NONE_READY: Msg = msg("pickup-run-none-ready");
pub(crate) const LOOKING: Msg = msg("pickup-run-looking");
pub(crate) const STARTING: Msg = msg("pickup-run-starting");
pub(crate) const GONE: Msg = msg("pickup-run-gone");

/// A list with nothing in it, naming the tracker that picks up nothing.
pub(crate) fn scope_none(source: IssueSource) -> String {
    tr_with("pickup-scope-none", &[("tracker", source.name().into())])
}

/// Under a list of the file that the links picked for `source` replace.
pub(crate) fn scope_picked(source: IssueSource) -> String {
    tr_with("pickup-scope-picked", &[("tracker", source.name().into())])
}

/// The × button of the chip `name`.
pub(crate) fn remove_tip(name: &str) -> String {
    tr_with("pickup-scope-remove-tip", &[("name", name.into())])
}

/// What the Base branch names where the Workspace's list differs.
pub(crate) fn scope_merged(entries: &str) -> String {
    tr_with("pickup-scope-merged", &[("entries", entries.into())])
}

/// How many are at work of how many allowed.
pub(crate) fn at_work(active: u32, limit: u8) -> String {
    tr_with(
        "pickup-row-at-work",
        &[
            ("active", active.into()),
            ("limit", u32::from(limit).into()),
        ],
    )
}

/// A changed limit, under After merges.
pub(crate) fn at_most(limit: u8) -> String {
    tr_with("pickup-row-at-most", &[("limit", u32::from(limit).into())])
}

/// What the batch switch does, with the most issues one Session takes.
pub(crate) fn batch_help() -> String {
    let count = u64::try_from(BATCH_MAX).unwrap_or(u64::MAX);
    tr_with("pickup-form-batch-help", &[("count", count.into())])
}

/// Why a pickup run ended: the daemon's code for an archive check in the
/// catalogue's words, any other `reason` as the daemon wrote it.
pub(crate) fn run_reason(reason: &str) -> String {
    if reason == ARCHIVE_CHECK_REASON {
        tr("pickup-run-archive-check").to_owned()
    } else {
        reason.to_owned()
    }
}

/// A latest run that only checked for archive, `ago` a span.
pub(crate) fn checked(ago: &str) -> String {
    tr_with("pickup-row-latest-checked", &[("ago", ago.into())])
}

/// The latest run's counts, `ago` a span.
pub(crate) fn latest(ago: &str, started: usize, left: usize) -> String {
    if started == 0 && left == 0 {
        return tr_with("pickup-row-latest-none", &[("ago", ago.into())]);
    }
    tr_with(
        "pickup-row-latest",
        &[
            ("ago", ago.into()),
            ("started", started.into()),
            ("left", left.into()),
        ],
    )
}

/// Over the keys `branch` changes.
pub(crate) fn after_merge(branch: &str) -> String {
    tr_with("pickup-row-after-merge", &[("branch", branch.into())])
}

/// A pickup `branch` removes.
pub(crate) fn removed(branch: &str) -> String {
    tr_with("pickup-row-removed", &[("branch", branch.into())])
}

/// Why the Base branch's scope skips issues, from the daemon's notices.
/// The ones a Machine row or the run's record says are `None`.
pub(crate) fn skip(notice: &PickupNotice) -> Option<String> {
    Some(match notice {
        PickupNotice::NoScope {
            tracker: IssueSource::Kaneo,
        } => tr("pickup-skip-kaneo").to_owned(),
        PickupNotice::NoScope { .. } => tr("pickup-skip-linear").to_owned(),
        PickupNotice::LinksUnreadable { tracker } => tr_with(
            "pickup-skip-links-unreadable",
            &[("tracker", tracker.name().into())],
        ),
        PickupNotice::Ambiguous {
            tracker: IssueSource::Kaneo,
            key,
        } => tr_with(
            "pickup-skip-project-ambiguous",
            &[("key", key.as_str().into())],
        ),
        PickupNotice::Ambiguous { key, .. } => tr_with(
            "pickup-skip-team-ambiguous",
            &[("key", key.as_str().into())],
        ),
        PickupNotice::UnknownLink { tracker, name } => tr_with(
            "pickup-skip-unknown-link",
            &[
                ("tracker", tracker.name().into()),
                ("name", name.as_str().into()),
            ],
        ),
        PickupNotice::UnknownMarker { marker, trackers } => {
            let trackers: Vec<&str> = trackers.iter().map(|tracker| tracker.name()).collect();
            tr_with(
                "pickup-skip-unknown-marker",
                &[
                    ("marker", marker.as_str().into()),
                    ("trackers", trackers.join(", ").into()),
                ],
            )
        }
        PickupNotice::ForgeUnknown => tr("pickup-forge-unknown").to_owned(),
        PickupNotice::NotConnected { .. }
        | PickupNotice::Unread { .. }
        | PickupNotice::RepositoryChanged { .. }
        | PickupNotice::Truncated { .. } => return None,
    })
}

/// A run's notice, in its record.
pub(crate) fn run_notice(notice: &PickupNotice) -> String {
    match notice {
        PickupNotice::NoScope { .. }
        | PickupNotice::LinksUnreadable { .. }
        | PickupNotice::Ambiguous { .. }
        | PickupNotice::UnknownLink { .. }
        | PickupNotice::UnknownMarker { .. }
        | PickupNotice::ForgeUnknown => skip(notice).unwrap_or_default(),
        PickupNotice::RepositoryChanged { .. } => repository_changed(notice).unwrap_or_default(),
        PickupNotice::NotConnected { tracker: source } => tr_with(
            "pickup-run-not-connected",
            &[("tracker", source.name().into())],
        ),
        PickupNotice::Truncated { tracker: source } => {
            tr_with("pickup-run-truncated", &[("tracker", source.name().into())])
        }
        PickupNotice::Unread {
            tracker: source,
            problem,
        } => unread(*source, problem),
    }
}

/// What a pickup that is off for its repository says: the one it was turned on
/// for and the one there is now. `None` for any other notice.
pub(crate) fn repository_changed(notice: &PickupNotice) -> Option<String> {
    let PickupNotice::RepositoryChanged { approved, now } = notice else {
        return None;
    };
    Some(match (approved, now) {
        (Some(approved), Some(now)) => tr_with(
            "pickup-repository-changed",
            &[
                ("approved", approved.as_str().into()),
                ("now", now.as_str().into()),
            ],
        ),
        (Some(approved), None) => tr_with(
            "pickup-repository-gone",
            &[("approved", approved.as_str().into())],
        ),
        (None, now) => tr_with(
            "pickup-repository-new",
            &[("now", now.as_deref().unwrap_or_default().into())],
        ),
    })
}

/// Why `source` couldn't be read.
fn unread(source: IssueSource, problem: &SourceProblem) -> String {
    let tracker = source.name();
    let tool = match source {
        IssueSource::Gitlab => "glab",
        _ => "gh",
    };
    let args = [("tracker", tracker.into()), ("tool", tool.into())];
    match problem {
        SourceProblem::GhMissing | SourceProblem::GlabMissing => {
            tr_with("pickup-run-unread-missing", &args)
        }
        SourceProblem::GhNotAuthenticated | SourceProblem::GlabNotAuthenticated { .. } => {
            tr_with("pickup-run-unread-signed-out", &args)
        }
        SourceProblem::GhRateLimited | SourceProblem::GlabRateLimited => {
            tr_with("pickup-run-unread-limited", &[("tracker", tracker.into())])
        }
        _ => tr_with("pickup-run-unread", &[("tracker", tracker.into())]),
    }
}

/// The dialog's title for `name`.
pub(crate) fn form_edit_title(name: &str) -> String {
    tr_with("pickup-form-edit-title", &[("name", name.into())])
}

/// The marker field's label.
pub(crate) fn marker_label(kind: MarkerKind) -> &'static str {
    match kind {
        MarkerKind::Status => tr("pickup-form-status"),
        MarkerKind::Label => tr("pickup-form-label"),
        MarkerKind::StatusOrLabel => tr("pickup-form-status-or-label"),
    }
}

/// Where the dialog saves.
pub(crate) fn saved_in(workspace: &str) -> String {
    tr_with("pickup-form-saved-in", &[("workspace", workspace.into())])
}

/// What is wrong with a field.
pub(crate) fn problem(problem: Problem) -> &'static str {
    match problem {
        Problem::Name => tr("pickup-problem-name"),
        Problem::NameTaken => tr("pickup-problem-name-taken"),
        Problem::Marker => tr("pickup-problem-marker"),
        Problem::Prompt => tr("pickup-problem-prompt"),
        Problem::Goal => tr("pickup-problem-goal"),
        Problem::Every => tr("pickup-problem-every"),
        Problem::EveryShort => tr("pickup-problem-every-short"),
        Problem::AtMost => tr("pickup-problem-at-most"),
    }
}

/// A forge's group in the marker menu.
pub(crate) fn labels_group(forge: Forge) -> String {
    tr_with("pickup-choices-labels", &[("forge", forge.name().into())])
}

/// Why a marker group is short.
pub(crate) fn held(held: Held, source: IssueSource) -> String {
    match held {
        Held::Reading => match source {
            IssueSource::Linear | IssueSource::Kaneo => READING_STATUSES.get().to_owned(),
            IssueSource::Github | IssueSource::Gitlab => {
                tr("pickup-choices-reading-labels").to_owned()
            }
        },
        Held::Unreadable => tr_with(
            "pickup-choices-failed",
            &[("tracker", source.name().into())],
        ),
        Held::NoTeam => NO_TEAM.get().to_owned(),
        Held::NoProject => NO_PROJECT.get().to_owned(),
        Held::NonePicked => tr_with(
            "pickup-choices-none-picked",
            &[("tracker", source.name().into())],
        ),
        Held::LinksUnreadable => tr_with(
            "pickup-skip-links-unreadable",
            &[("tracker", source.name().into())],
        ),
    }
}

/// What the typed marker is missing from.
pub(crate) fn missing(missing: &Missing) -> String {
    match missing {
        Missing::Status(source) => tr_with(
            "pickup-choices-no-status",
            &[("tracker", source.name().into())],
        ),
        Missing::Label(source) => tr_with(
            "pickup-choices-no-label",
            &[("tracker", source.name().into())],
        ),
        Missing::Partly { source, keys } => {
            let keys = keys.join(", ");
            match source {
                IssueSource::Kaneo => tr_with(
                    "pickup-choices-partly-projects",
                    &[("projects", keys.into())],
                ),
                _ => tr_with("pickup-choices-partly", &[("teams", keys.into())]),
            }
        }
    }
}

/// The removal question's title.
pub(crate) fn remove_title(name: &str) -> String {
    tr_with("pickup-remove-title", &[("name", name.into())])
}

/// The removal question's body; `merged` says the pickup runs on.
pub(crate) fn remove_body(workspace: &str, merged: bool) -> String {
    let args = [("workspace", workspace.into())];
    if merged {
        tr_with("pickup-remove-body", &args)
    } else {
        tr_with("pickup-remove-body-unmerged", &args)
    }
}

/// The record panel's title.
pub(crate) fn run_title(name: &str) -> String {
    tr_with("pickup-run-title", &[("name", name.into())])
}

/// A Workspace that wasn't made, and why.
pub(crate) fn not_created(reason: &str) -> String {
    tr_with("pickup-run-not-created", &[("reason", reason.into())])
}

/// An agent that didn't start, and why.
pub(crate) fn not_started(reason: &str) -> String {
    tr_with("pickup-run-not-started", &[("reason", reason.into())])
}

/// A Workspace that is archived, by its name.
pub(crate) fn archived(workspace: &str) -> String {
    tr_with("pickup-run-archived", &[("workspace", workspace.into())])
}

/// How many more identifiers a list holds than it shows.
pub(crate) fn more(count: usize) -> String {
    tr_with("pickup-run-more", &[("count", count.into())])
}

/// How many issues the record itself dropped.
pub(crate) fn more_left_out(count: u32) -> String {
    tr_with("pickup-run-more-left-out", &[("count", count.into())])
}
