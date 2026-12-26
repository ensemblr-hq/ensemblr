//! A Project's Issue links as Settings shows them (ADR 0276): the finished
//! answer, judged over everything the accounts here have cached, which is what
//! the Backlog, Create and Setup judge over too.

use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{
    IssueLink, KaneoNamed, LinkKind, LinkTracker, TrackerAccountRef,
};
use ensemblr_protocol::{
    Failure, IntegrationsFailure, IntegrationsResponse, IssueLinksInfo, KaneoAccountState,
    LinkAccount, LinkChoice, LinkReach, LinkRow, LinkSource, LinkState, Listed, Response,
    TrackerLinksInfo, TrackerProblem,
};
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout_at};

use super::{Found, Pick, Picks, named_by, origin, root_of};
use crate::fleet::items;
use crate::integrations::tracker::{TrackerAccounts as _, TrackerRegistry};
use crate::integrations::{feed, kaneo, linear};
use crate::settings;
use crate::shared::Shared;

/// The longest an id-less name is: Linear's and Kaneo's ids are longer, and no
/// key is.
const LONGEST_KEY: usize = 16;

/// Everything the accounts of one tracker have cached, a failed one's and one's
/// that has to be reconnected included.
#[derive(Debug, Default)]
pub(crate) struct Offered {
    /// Each thing that can be linked, once per account that has it.
    pub(crate) choices: Vec<LinkChoice>,
    /// An account has more Linear projects than it lists.
    pub(crate) more_projects: bool,
    /// An account has more Linear teams than it lists.
    pub(crate) more_teams: bool,
}

/// `IssueLinks`: which teams and projects `project` of `shared` takes issues
/// from, and what else its accounts offer.
///
/// # Errors
///
/// `unknown_project`.
pub(crate) async fn answer(shared: &Arc<Shared>, project: ProjectId) -> Result<Response, Failure> {
    let root = root_of(shared, project)?;
    let (on_linear, on_kaneo) = tokio::join!(
        listed(shared, linear_accounts(shared)),
        listed(shared, kaneo_accounts(shared))
    );
    let origin = origin(shared, project, &root);
    let picks = Picks::read(shared);
    let committed = settings::read(&root).settings;
    let part = |tracker, accounts, offered| {
        let found = picks.find(project, origin.as_deref(), tracker);
        tracker_info(
            tracker,
            found,
            named_by(&committed, tracker),
            accounts,
            offered,
        )
    };
    let linear = part(LinkTracker::Linear, on_linear, linear::offered(shared));
    let kaneo = part(LinkTracker::Kaneo, on_kaneo, kaneo::offered(shared));
    let reach = if linear.this_clone || kaneo.this_clone {
        LinkReach::ThisClone
    } else if items::me(shared).is_none() {
        LinkReach::OutsideFleet
    } else if origin.is_none() {
        LinkReach::NoRemote
    } else {
        LinkReach::Shared
    };
    Ok(Response::Integrations(IntegrationsResponse::IssueLinks {
        info: Box::new(IssueLinksInfo {
            reach,
            linear,
            kaneo,
        }),
    }))
}

/// An account to ask what it has.
struct Asked {
    /// It.
    account: TrackerAccountRef,
    /// What the user calls it.
    name: String,
    /// Whether it has to be reconnected first.
    reconnect: bool,
    /// Whether its cache already says all there is.
    fresh: bool,
}

/// The Linear accounts of `shared`, to ask.
fn linear_accounts(shared: &Shared) -> Vec<Asked> {
    linear::accounts::all(shared)
        .into_iter()
        .map(|row| Asked {
            account: row.id.into(),
            name: row.organization_name,
            reconnect: row.reconnect,
            fresh: false,
        })
        .collect()
}

/// The Kaneo accounts of `shared`, to ask. One that synced lately isn't: with
/// nothing in it, each question would run another whole sync.
fn kaneo_accounts(shared: &Shared) -> Vec<Asked> {
    kaneo::accounts::all(shared)
        .into_iter()
        .map(|account| Asked {
            account: account.id.into(),
            name: account.label(),
            reconnect: account.state == KaneoAccountState::ReconnectRequired,
            fresh: kaneo::synced_lately(shared, account.id),
        })
        .collect()
}

/// Asks each of `accounts` of `shared` for what it has, all at once, and says
/// how each went. One that takes longer than `Config::issue_choices_wait` counts
/// as unreachable, and its read goes on: when it succeeds the apps are told, so
/// that they ask again and are answered from the cache. One that fails says
/// nothing, or asking would never end.
async fn listed(shared: &Arc<Shared>, accounts: Vec<Asked>) -> Vec<LinkAccount> {
    let deadline = Instant::now() + shared.config.issue_choices_wait;
    let asked: Vec<_> = accounts
        .into_iter()
        .map(|asked| {
            let answer = (!asked.reconnect && !asked.fresh).then(|| ask(shared, asked.account));
            (asked, answer)
        })
        .collect();
    let mut listed = Vec::new();
    for (asked, answer) in asked {
        let went = match answer {
            None if asked.reconnect => Listed::Reconnect,
            None => Listed::Listed,
            Some(answer) => match timeout_at(deadline, answer).await {
                Ok(Ok(Ok(()))) => Listed::Listed,
                Ok(Ok(Err(failure))) => Listed::Failed { failure },
                Ok(Err(_)) | Err(_) => Listed::Failed {
                    failure: unreachable(asked.account),
                },
            },
        };
        listed.push(LinkAccount {
            name: asked.name,
            listed: went,
        });
    }
    listed
}

/// Has `account` of `shared` list what it has into its cache, on a task of its
/// own → how it went. Once nobody waits for that, a success is told to the apps.
fn ask(shared: &Arc<Shared>, account: TrackerAccountRef) -> oneshot::Receiver<Result<(), Failure>> {
    let (sender, answer) = oneshot::channel();
    let asking = Arc::clone(shared);
    shared.tasks.spawn(async move {
        let went = TrackerRegistry
            .metadata(&asking, account, false)
            .await
            .map(drop);
        if let Err(Ok(())) = sender.send(went) {
            feed::linear_changed(&asking, None);
        }
    });
    answer
}

/// The failure of `account` when it takes too long.
const fn unreachable(account: TrackerAccountRef) -> Failure {
    Failure::Integrations(match account {
        TrackerAccountRef::Linear(_) => IntegrationsFailure::LinearUnreachable,
        TrackerAccountRef::Kaneo(_) => IntegrationsFailure::Tracker {
            tracker: TrackerProblem::Unreachable,
        },
    })
}

/// The part of `tracker`: the pick `found` over the settings file's `file`,
/// judged over what is `offered` by its `accounts`.
fn tracker_info(
    tracker: LinkTracker,
    found: Found,
    file: Vec<IssueLink>,
    accounts: Vec<LinkAccount>,
    offered: Offered,
) -> TrackerLinksInfo {
    let source = source(&found, &file);
    let this_clone = found.this_clone;
    let links = found.over(file).unwrap_or_default();
    let choices = once(offered.choices);
    let all_listed = !accounts.is_empty()
        && accounts
            .iter()
            .all(|account| account.listed == Listed::Listed);
    let judged: Vec<_> = links
        .iter()
        .map(|link| (link, named(tracker, link, &choices)))
        .collect();
    let rows = judged
        .iter()
        .map(|(link, (names, ambiguous))| {
            let cut = match link.kind {
                LinkKind::Project => offered.more_projects,
                LinkKind::Container => offered.more_teams,
            };
            let state = match (names.is_empty(), ambiguous) {
                (_, true) => LinkState::Ambiguous,
                (false, false) => LinkState::Found,
                (true, false) if all_listed && !cut => LinkState::Missing,
                (true, false) => LinkState::Unknown,
            };
            row(link, names, state)
        })
        .collect();
    let linked: Vec<IssueLink> = judged
        .iter()
        .filter(|(_, (_, ambiguous))| !ambiguous)
        .flat_map(|(_, (names, _))| names.iter().map(|choice| choice.link.clone()))
        .collect();
    TrackerLinksInfo {
        source,
        this_clone,
        rows,
        choices: choices
            .into_iter()
            .map(|choice| LinkChoice {
                linked: linked.contains(&choice.link),
                ..choice
            })
            .collect(),
        accounts,
        more_projects: offered.more_projects,
    }
}

/// Where the links in effect come from: the pick `found`, or the settings file's
/// `file`.
fn source(found: &Found, file: &[IssueLink]) -> LinkSource {
    match (&found.pick, file.is_empty()) {
        (None | Some(Pick::FollowFile), true) => LinkSource::Nowhere,
        (None | Some(Pick::FollowFile), false) => LinkSource::File,
        (Some(Pick::Links(_)), true) => LinkSource::Picked,
        (Some(Pick::Links(_)), false) => LinkSource::PickedOverFile,
        (Some(Pick::Unreadable), _) => LinkSource::Unreadable,
    }
}

/// `choices` with each thing once, however many accounts have it: projects
/// before teams, each by name.
fn once(mut choices: Vec<LinkChoice>) -> Vec<LinkChoice> {
    let mut seen = std::collections::HashSet::new();
    choices.retain(|choice| seen.insert((choice.link.kind, choice.link.id.clone())));
    choices.sort_by_cached_key(|choice| {
        (
            choice.link.kind == LinkKind::Container,
            choice.link.name.to_lowercase(),
            choice.organization.to_lowercase(),
        )
    });
    choices
}

/// Those of `choices` of `tracker` that `link` names, and whether it is a Kaneo
/// key several of them have. Such a key takes no issue, while a Linear one takes
/// those of every team that has it.
fn named<'a>(
    tracker: LinkTracker,
    link: &IssueLink,
    choices: &'a [LinkChoice],
) -> (Vec<&'a LinkChoice>, bool) {
    let by_id_or_key = choices.iter().filter(|choice| match choice.link.kind {
        LinkKind::Container => link.names_container(&choice.link.id, &choice.key),
        LinkKind::Project => link.kind == LinkKind::Project && link.id == choice.link.id,
    });
    if tracker == LinkTracker::Linear {
        return (by_id_or_key.collect(), false);
    }
    let projects = choices
        .iter()
        .map(|choice| (choice.link.id.as_str(), choice.key.as_str()));
    match link.kaneo_project(projects) {
        KaneoNamed::One(id) => (
            by_id_or_key.filter(|choice| choice.link.id == id).collect(),
            false,
        ),
        KaneoNamed::Several => (by_id_or_key.collect(), true),
        KaneoNamed::Nothing => (Vec::new(), false),
    }
}

/// The row of `link`, which `names` these and stands at `state`.
fn row(link: &IssueLink, names: &[&LinkChoice], state: LinkState) -> LinkRow {
    let mut organizations: Vec<String> = Vec::new();
    for choice in names {
        if !organizations.contains(&choice.organization) {
            organizations.push(choice.organization.clone());
        }
    }
    let (name, key) = match names {
        [one] => (Some(one.link.name.clone()), one.key.clone()),
        _ => (stored_name(link), String::new()),
    };
    LinkRow {
        kind: link.kind,
        id: link.id.clone(),
        name,
        key,
        organizations,
        state,
    }
}

/// What `link` says by itself: the name it was picked under, or its key; `None`
/// for a bare id, which means nothing to a reader.
fn stored_name(link: &IssueLink) -> Option<String> {
    if link.name.is_empty() {
        (link.id.chars().count() <= LONGEST_KEY).then(|| link.id.clone())
    } else {
        Some(link.name.clone())
    }
}

#[cfg(test)]
mod tests;
