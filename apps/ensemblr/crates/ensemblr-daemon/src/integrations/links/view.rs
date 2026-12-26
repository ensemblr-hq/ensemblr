//! A Project's Issue links as Settings shows them (ADR 0278): the finished
//! answer, judged over everything the accounts here have cached, which is what
//! the Backlog, Create and Setup judge over too.

use std::sync::Arc;

use ensemblr_core::ProjectId;
use ensemblr_core::integrations::{
    IssueLink, KaneoNamed, LinkKind, LinkTracker, TrackerAccountRef, names_team,
};
use ensemblr_core::settings::RepoSettings;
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
    let (committed, file) = settings::read_with_state(&root);
    let fallbacks = fallbacks(shared, project, origin.as_deref(), &committed.settings);
    let part = |tracker, accounts, offered| {
        let found = picks.find(project, origin.as_deref(), tracker);
        let named = fallbacks
            .iter()
            .any(|file| !named_by(file, tracker).is_empty());
        tracker_info(
            tracker,
            (found, named),
            named_by(&committed.settings, tracker),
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
            file,
            reach,
            linear,
            kaneo,
        }),
    }))
}

/// Every settings file whose lists count again somewhere in `shared` once the
/// pick for `project` is dropped: its checkout's, read as `committed`, and the
/// verified Base branch's that issue pickup goes by (ADR 0275), and the same two
/// of every other clone of its `origin`, which share the pick.
fn fallbacks(
    shared: &Shared,
    project: ProjectId,
    origin: Option<&str>,
    committed: &RepoSettings,
) -> Vec<RepoSettings> {
    let clones: Vec<_> = shared
        .state
        .records()
        .projects
        .values()
        .filter(|entry| entry.project.id != project)
        .map(|entry| (entry.project.id, entry.place.path.clone()))
        .collect();
    let others = clones.into_iter().filter(|(id, root)| {
        origin.is_some() && super::origin(shared, *id, root).as_deref() == origin
    });
    let verified = |id| {
        let settings = shared.automations.cached(shared, id).settings;
        settings.map(|settings| (*settings).clone())
    };
    let mut files = vec![committed.clone()];
    files.extend(verified(project));
    for (id, root) in others {
        files.push(settings::read(&root).settings);
        files.extend(verified(id));
    }
    files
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
/// judged over what is `offered` by its `accounts`. `falls_back` says that some
/// settings file names links that count again without the pick.
fn tracker_info(
    tracker: LinkTracker,
    (found, falls_back): (Found, bool),
    file: Vec<IssueLink>,
    accounts: Vec<LinkAccount>,
    offered: Offered,
) -> TrackerLinksInfo {
    let source = source(&found, !file.is_empty(), falls_back);
    let this_clone = found.this_clone;
    let links = found.over(file).unwrap_or_default();
    let all_listed = !accounts.is_empty()
        && accounts
            .iter()
            .all(|account| account.listed == Listed::Listed);
    let whole = |kind| {
        all_listed
            && match kind {
                LinkKind::Project => !offered.more_projects,
                LinkKind::Container => !offered.more_teams,
            }
    };
    let choices = once(offered.choices);
    let judged: Vec<_> = links
        .iter()
        .map(|link| named(tracker, link, &choices))
        .collect();
    let rows = links
        .iter()
        .zip(&judged)
        .map(|(link, judged)| {
            let state = state(judged, whole(link.kind));
            row(link, &judged.names, state, &choices)
        })
        .collect();
    let linked = linked(&judged);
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

/// How a link stands that was `judged` over the choices, which are the `whole`
/// list of its kind or not.
const fn state(judged: &Named<'_>, whole: bool) -> LinkState {
    match (judged.names.is_empty(), judged.ambiguous) {
        (_, true) => LinkState::Ambiguous,
        (false, false) => LinkState::Found,
        (true, false) if whole => LinkState::Missing,
        (true, false) => LinkState::Unknown,
    }
}

/// What the links that were `judged` take issues from: nothing for an ambiguous
/// one, so that any of what it names can still be added.
fn linked(judged: &[Named<'_>]) -> Vec<IssueLink> {
    judged
        .iter()
        .filter(|judged| !judged.ambiguous)
        .flat_map(|judged| judged.names.iter().map(|choice| choice.link.clone()))
        .collect()
}

/// Where the links in effect come from: the pick `found`, or the checkout's
/// settings file when it is `named` in there. With `falls_back` some settings
/// file, that one or another, names links the pick stands over.
const fn source(found: &Found, named: bool, falls_back: bool) -> LinkSource {
    match &found.pick {
        None | Some(Pick::FollowFile) if named => LinkSource::File,
        None | Some(Pick::FollowFile) => LinkSource::Nowhere,
        Some(Pick::Links(_)) if falls_back => LinkSource::PickedOverFile,
        Some(Pick::Links(_)) => LinkSource::Picked,
        Some(Pick::Unreadable) => LinkSource::Unreadable,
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

/// What a link names among the choices.
struct Named<'a> {
    /// Each of them.
    names: Vec<&'a LinkChoice>,
    /// It is a Kaneo key several of them have. Such a key takes no issue, while a
    /// Linear one takes those of every team that has it.
    ambiguous: bool,
}

/// What `link` names among `choices` of `tracker`.
fn named<'a>(tracker: LinkTracker, link: &IssueLink, choices: &'a [LinkChoice]) -> Named<'a> {
    let by_id_or_key = choices.iter().filter(|choice| match choice.link.kind {
        LinkKind::Container => link.names_container(&choice.link.id, &choice.key),
        LinkKind::Project => link.names_project(Some(&choice.link.id), Some(&choice.link.name)),
    });
    let one_of = |names, ambiguous| Named { names, ambiguous };
    if tracker == LinkTracker::Linear {
        return one_of(by_id_or_key.collect(), false);
    }
    let projects = choices
        .iter()
        .map(|choice| (choice.link.id.as_str(), choice.key.as_str()));
    match link.kaneo_project(projects) {
        KaneoNamed::One(id) => one_of(
            by_id_or_key.filter(|choice| choice.link.id == id).collect(),
            false,
        ),
        KaneoNamed::Several => one_of(by_id_or_key.collect(), true),
        KaneoNamed::Nothing => one_of(Vec::new(), false),
    }
}

/// The row of `link`, which `names` these and stands at `state`; the teams it is
/// narrowed to go by their keys among `choices`.
fn row(
    link: &IssueLink,
    names: &[&LinkChoice],
    state: LinkState,
    choices: &[LinkChoice],
) -> LinkRow {
    let key_of = |named: &String| {
        choices
            .iter()
            .filter(|choice| choice.link.kind == LinkKind::Container)
            .find(|choice| names_team(named, &choice.link.id, &choice.key))
            .map_or_else(|| named.clone(), |choice| choice.key.clone())
    };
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
        teams: link.teams.iter().map(key_of).collect(),
        organizations,
        state,
    }
}

/// What `link` says by itself: the name it was picked under, else the key or the
/// Linear project's name a settings file has; `None` for a bare id, which means
/// nothing to a reader.
fn stored_name(link: &IssueLink) -> Option<String> {
    if link.name.is_empty() {
        let says = match link.kind {
            LinkKind::Container => link.id.chars().count() <= LONGEST_KEY,
            LinkKind::Project => uuid::Uuid::parse_str(&link.id).is_err(),
        };
        says.then(|| link.id.clone())
    } else {
        Some(link.name.clone())
    }
}

#[cfg(test)]
mod tests;
