//! Repository › Issues' words (ADR 0278): the links of each tracker, where
//! they come from, and the dialog that adds one.

use ensemblr_client::integrations::{LinkChoice, LinkReach, LinkRow, LinkSource, LinkState};
use ensemblr_core::integrations::{LinkKind, LinkTracker};
use ensemblr_lang::Msg;

use crate::strings::{msg, tr, tr_with};

/// Opens the dialog that adds a link.
pub(crate) const ADD: Msg = msg("issue-links-add");
/// Removes a link.
pub(crate) const REMOVE: Msg = msg("issue-links-remove");
/// A section whose pick the daemon can't read.
pub(crate) const UNREADABLE: Msg = msg("issue-links-unreadable");
pub(crate) const REMOVE_LAST: Msg = msg("issue-links-remove-last-title");
pub(crate) const OPEN_AUTOMATIONS: Msg = msg("issue-links-open-automations");
/// Drops the pick, so the settings file is in effect again.
pub(crate) const USE_FILE: Msg = msg("issue-links-use-file");
/// Why links of one clone can be shared: the Share button's tooltip.
pub(crate) const SHARE_TIP: Msg = msg("issue-links-share-tip");
/// Gives those links to every clone.
pub(crate) const SHARE: Msg = msg("issue-links-share");
/// Under the list when Linear may have more projects than it gave.
pub(crate) const CUT_SHORT: Msg = msg("issue-links-cut-short");
/// Why an account that must be reconnected lists nothing.
const RECONNECT: Msg = msg("issue-links-reconnect");

/// A tracker's section title.
pub(crate) fn tracker(tracker: LinkTracker) -> &'static str {
    match tracker {
        LinkTracker::Linear => tr("issue-links-linear"),
        LinkTracker::Kaneo => tr("issue-links-kaneo"),
    }
}

/// What a screen reader calls [`ADD`] in `tracker`'s section.
pub(crate) fn add_to(tracker: LinkTracker) -> &'static str {
    match tracker {
        LinkTracker::Linear => tr("issue-links-add-linear"),
        LinkTracker::Kaneo => tr("issue-links-add-kaneo"),
    }
}

/// What a screen reader calls [`USE_FILE`] in `tracker`'s section.
pub(crate) fn use_file(tracker: LinkTracker) -> &'static str {
    match tracker {
        LinkTracker::Linear => tr("issue-links-use-file-linear"),
        LinkTracker::Kaneo => tr("issue-links-use-file-kaneo"),
    }
}

/// What a screen reader calls [`SHARE`] in `tracker`'s section.
pub(crate) fn share(tracker: LinkTracker) -> String {
    tr_with(
        "issue-links-share-of",
        &[("tracker", self::tracker(tracker).into())],
    )
}

/// What a screen reader calls [`REMOVE`] on the `row` of `tracker`: with the
/// link's name, and what it is and whose, since two may share a name.
pub(crate) fn remove(row: &LinkRow, tracker: LinkTracker) -> String {
    let name = name(row, tracker);
    match row_line(row, tracker) {
        Some(line) => tr_with(
            "issue-links-remove-of",
            &[("name", name.into()), ("about", line.into())],
        ),
        None => tr_with("issue-links-remove-named", &[("name", name.into())]),
    }
}

/// What a screen reader calls the dialog's row of `choice` of `tracker`: its
/// name, what it is and whose, and whether it is linked already.
pub(crate) fn choice(choice: &LinkChoice, tracker: LinkTracker) -> String {
    let named = [
        ("name", choice.link.name.as_str().into()),
        (
            "about",
            choice_line(choice, tracker).unwrap_or_default().into(),
        ),
    ];
    if choice.linked {
        tr_with("issue-links-choice-linked", &named)
    } else {
        tr_with("issue-links-choice", &named)
    }
}

/// Under the link of `row` when it takes no issues: no connected account has
/// it, or it is a key several Kaneo projects have.
pub(crate) fn takes_nothing(row: &LinkRow) -> Option<&'static str> {
    match row.state {
        LinkState::Ambiguous => Some(tr("issue-links-ambiguous")),
        LinkState::Missing => Some(tr("issue-links-missing")),
        LinkState::Found | LinkState::Unknown => None,
    }
}

/// A section with no link: every issue is taken.
pub(crate) fn everything(tracker: LinkTracker) -> &'static str {
    match tracker {
        LinkTracker::Linear => tr("issue-links-everything-linear"),
        LinkTracker::Kaneo => tr("issue-links-everything-kaneo"),
    }
}

/// A section whose tracker has no account.
pub(crate) fn unconnected(tracker: LinkTracker) -> &'static str {
    match tracker {
        LinkTracker::Linear => tr("issue-links-unconnected-linear"),
        LinkTracker::Kaneo => tr("issue-links-unconnected-kaneo"),
    }
}

/// Where the links of `tracker` come from and how far they reach, over them;
/// `None` when there is nothing to say. File names are in backticks.
///
/// # Arguments
///
/// * `tracker` - The tracker.
/// * `source` - Where its links come from.
/// * `reach` - How far a pick goes.
/// * `this_clone` - Whether this pick stays with one clone.
pub(crate) fn source(
    tracker: LinkTracker,
    source: LinkSource,
    reach: LinkReach,
    this_clone: bool,
) -> Option<String> {
    Some(match source {
        LinkSource::Nowhere | LinkSource::Unreadable => return None,
        LinkSource::File => tr_with(
            "issue-links-from-file",
            &[("tracker", self::tracker(tracker).into())],
        ),
        LinkSource::Picked if this_clone => tr("issue-links-this-clone").to_owned(),
        LinkSource::Picked if reach == LinkReach::Shared => tr("issue-links-over-file").to_owned(),
        LinkSource::Picked => tr("issue-links-over-file-here").to_owned(),
    })
}

/// Which copy of the settings file the page reads: the one in the repository's
/// folder `path`.
pub(crate) fn file_at(path: &str) -> String {
    tr_with("issue-links-file-at", &[("path", path.into())])
}

/// What the question over the last link of `tracker` says.
pub(crate) fn remove_last(tracker: LinkTracker) -> String {
    tr_with(
        "issue-links-remove-last-body",
        &[("tracker", self::tracker(tracker).into())],
    )
}

/// The alert while the pickups `names` are stopped for their changed links.
pub(crate) fn stopped(names: &[String]) -> String {
    tr_with(
        "issue-links-stopped",
        &[
            ("names", names.join(", ").into()),
            ("count", names.len().into()),
        ],
    )
}

/// What the dialog's field searches.
pub(crate) const fn search(tracker: LinkTracker) -> Msg {
    match tracker {
        LinkTracker::Linear => msg("issue-links-search-linear"),
        LinkTracker::Kaneo => msg("issue-links-search-kaneo"),
    }
}

/// The dialog's list with nothing in it, with `typed` or not.
pub(crate) fn nothing(tracker: LinkTracker, typed: bool) -> &'static str {
    match (typed, tracker) {
        (true, _) => tr("issue-links-nothing-typed"),
        (false, LinkTracker::Linear) => tr("issue-links-nothing-linear"),
        (false, LinkTracker::Kaneo) => tr("issue-links-nothing-kaneo"),
    }
}

/// That `account` couldn't be read, and `reason`; `None` when it has to be
/// reconnected.
pub(crate) fn unread(account: &str, reason: Option<&str>) -> String {
    tr_with(
        "issue-links-unread",
        &[
            ("account", account.into()),
            (
                "reason",
                reason.unwrap_or_else(|| RECONNECT.get()).to_owned().into(),
            ),
        ],
    )
}

/// How many links a folded list holds.
pub(crate) fn count(count: usize) -> String {
    tr_with("issue-links-count", &[("count", count.into())])
}

/// The name of a row's link of `tracker`; one that nothing names says what it
/// was.
pub(crate) fn name(row: &LinkRow, tracker: LinkTracker) -> String {
    match (&row.name, tracker, row.kind) {
        (Some(name), ..) => name.clone(),
        (None, LinkTracker::Linear, LinkKind::Container) => {
            tr("issue-links-unknown-team").to_owned()
        }
        (None, ..) => tr("issue-links-unknown-project").to_owned(),
    }
}

/// What a row's link of `tracker` is and whose, and the teams it is narrowed to;
/// `None` for a Kaneo project nothing connected has.
pub(crate) fn row_line(row: &LinkRow, tracker: LinkTracker) -> Option<String> {
    let whose = row.organizations.join(", ");
    let about = line(row.kind, &row.key, &whose, tracker)?;
    if row.teams.is_empty() {
        return Some(about);
    }
    Some(tr_with(
        "issue-links-in-teams",
        &[
            ("about", about.into()),
            ("teams", row.teams.join(", ").into()),
        ],
    ))
}

/// What `choice` of `tracker` is and whose, at the right of its row.
pub(crate) fn choice_line(choice: &LinkChoice, tracker: LinkTracker) -> Option<String> {
    line(choice.link.kind, &choice.key, &choice.organization, tracker)
}

/// What a link of `kind` with `key` is, and `whose`, where either is known.
fn line(kind: LinkKind, key: &str, whose: &str, tracker: LinkTracker) -> Option<String> {
    let organization = [("organization", whose.into())];
    match (tracker, kind) {
        (LinkTracker::Linear, LinkKind::Project) if whose.is_empty() => {
            Some(tr("issue-links-project").to_owned())
        }
        (LinkTracker::Linear, LinkKind::Project) => {
            Some(tr_with("issue-links-project-of", &organization))
        }
        (LinkTracker::Linear, LinkKind::Container) if whose.is_empty() => {
            Some(tr("issue-links-team").to_owned())
        }
        (LinkTracker::Linear, LinkKind::Container) => {
            Some(tr_with("issue-links-team-of", &organization))
        }
        (LinkTracker::Kaneo, _) if whose.is_empty() => None,
        (LinkTracker::Kaneo, _) if key.is_empty() => Some(whose.to_owned()),
        (LinkTracker::Kaneo, _) => Some(tr_with(
            "issue-links-kaneo-project-of",
            &[("key", key.into()), ("organization", whose.into())],
        )),
    }
}
