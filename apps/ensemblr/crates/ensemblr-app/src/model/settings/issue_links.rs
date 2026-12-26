//! What Repository › Issues shows (ADR 0276): what each account offers, the
//! links in effect as rows, the search over what can be linked, and the list
//! to send for each change. Plain data; the daemon decides what a link takes.

use std::collections::HashSet;

use ensemblr_client::integrations::{
    IssueMetadata, KaneoAccountInfo, KaneoAccountState, LinearAccountInfo, TrackerAccountState,
};
use ensemblr_client::settings::TrackerLinks;
use ensemblr_core::integrations::{
    IssueLink, KaneoNamed, LinkKind, LinkTracker, TrackerAccountRef,
};

/// The most Linear projects an account's answer lists. As many came back means
/// there may be more.
pub(crate) const PROJECTS_LISTED: usize = 250;

/// The most Linear teams an account's answer lists.
const TEAMS_LISTED: usize = 100;

/// The longest an id-less name is: Linear's and Kaneo's ids are longer, and no
/// key is.
const LONGEST_KEY: usize = 16;

/// Something a repository can take issues from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IssueChoice {
    /// Whether it numbers issues or is a Linear project.
    pub(crate) kind: LinkKind,
    /// The tracker's id.
    pub(crate) id: String,
    /// Its numbering prefix; empty for a Linear project.
    pub(crate) key: String,
    /// Its name.
    pub(crate) name: String,
    /// The organization it is in.
    pub(crate) organization: String,
}

impl IssueChoice {
    /// Whether `link` names this.
    fn is(&self, link: &IssueLink) -> bool {
        match self.kind {
            LinkKind::Container => link.names_container(&self.id, &self.key),
            LinkKind::Project => link.kind == LinkKind::Project && link.id == self.id,
        }
    }

    /// This as a link: its id, and its name for when no account can name it.
    fn link(&self) -> IssueLink {
        IssueLink {
            kind: self.kind,
            id: self.id.clone(),
            name: self.name.clone(),
        }
    }
}

/// Where one account's list stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Listed {
    /// It was asked.
    Loading,
    /// What it offers, and whether there are more Linear projects or teams
    /// than it lists.
    Ready {
        /// In the account's order.
        choices: Vec<IssueChoice>,
        /// The Linear projects stop at [`PROJECTS_LISTED`].
        more_projects: bool,
        /// The Linear teams stop at [`TEAMS_LISTED`].
        more_teams: bool,
    },
    /// The account has to be reconnected first, so it wasn't asked.
    Reconnect,
    /// It couldn't be read, and why.
    Failed(String),
}

/// One account and what it offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountList {
    /// The account.
    pub(crate) account: TrackerAccountRef,
    /// What the user calls it: its organization, or its Kaneo instance.
    pub(crate) name: String,
    /// Where its list stands.
    pub(crate) listed: Listed,
}

impl AccountList {
    /// The Linear account `info`, not asked yet.
    pub(crate) fn linear(info: &LinearAccountInfo) -> Self {
        Self {
            account: info.id.into(),
            name: info.organization_name.clone(),
            listed: if info.state == TrackerAccountState::ReconnectRequired {
                Listed::Reconnect
            } else {
                Listed::Loading
            },
        }
    }

    /// The Kaneo account `info`, not asked yet.
    pub(crate) fn kaneo(info: &KaneoAccountInfo) -> Self {
        Self {
            account: info.id.into(),
            name: info.label(),
            listed: if info.state == KaneoAccountState::ReconnectRequired {
                Listed::Reconnect
            } else {
                Listed::Loading
            },
        }
    }

    /// The tracker it is an account of.
    pub(crate) const fn tracker(&self) -> LinkTracker {
        match self.account {
            TrackerAccountRef::Linear(_) => LinkTracker::Linear,
            TrackerAccountRef::Kaneo(_) => LinkTracker::Kaneo,
        }
    }

    /// What `metadata`, this account's answer, offers.
    pub(crate) fn offers(&self, metadata: &IssueMetadata) -> Listed {
        let containers = metadata.containers.iter().map(|container| IssueChoice {
            kind: LinkKind::Container,
            id: container.id.clone(),
            key: container.key.clone(),
            name: container.name.clone(),
            organization: container
                .organization
                .clone()
                .unwrap_or_else(|| self.name.clone()),
        });
        let linear = self.tracker() == LinkTracker::Linear;
        let projects = metadata
            .projects
            .iter()
            .filter(|_| linear)
            .map(|project| IssueChoice {
                kind: LinkKind::Project,
                id: project.id.clone(),
                key: String::new(),
                name: project.name.clone(),
                organization: self.name.clone(),
            });
        Listed::Ready {
            choices: containers.chain(projects).collect(),
            more_projects: linear && metadata.projects.len() >= PROJECTS_LISTED,
            more_teams: linear && metadata.containers.len() >= TEAMS_LISTED,
        }
    }
}

/// The accounts of one tracker, as far as they have answered; `None` while the
/// accounts themselves are still asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Offers<'a> {
    accounts: Option<&'a [AccountList]>,
    tracker: LinkTracker,
}

impl<'a> Offers<'a> {
    /// `tracker`'s among `accounts`.
    pub(crate) const fn new(accounts: Option<&'a [AccountList]>, tracker: LinkTracker) -> Self {
        Self { accounts, tracker }
    }

    /// The tracker's accounts.
    pub(crate) fn accounts(self) -> impl Iterator<Item = &'a AccountList> {
        self.accounts
            .unwrap_or_default()
            .iter()
            .filter(move |account| account.tracker() == self.tracker)
    }

    /// Whether the accounts are known and none is this tracker's.
    pub(crate) fn unconnected(self) -> bool {
        self.accounts.is_some() && self.accounts().next().is_none()
    }

    /// Whether an answer is still on its way.
    pub(crate) fn loading(self) -> bool {
        self.accounts.is_none()
            || self
                .accounts()
                .any(|account| account.listed == Listed::Loading)
    }

    /// Whether every account has answered, so that what none of them has
    /// isn't there.
    fn complete(self) -> bool {
        !self.unconnected()
            && self.accounts.is_some()
            && self
                .accounts()
                .all(|account| matches!(account.listed, Listed::Ready { .. }))
    }

    /// Whether an account lists fewer things of `kind` than it may have.
    pub(crate) fn cut_short(self, kind: LinkKind) -> bool {
        self.accounts().any(|account| match &account.listed {
            Listed::Ready {
                more_projects,
                more_teams,
                ..
            } => match kind {
                LinkKind::Project => *more_projects,
                LinkKind::Container => *more_teams,
            },
            _ => false,
        })
    }

    /// Everything that can be linked, each thing once: projects before teams,
    /// each by name.
    pub(crate) fn choices(self) -> Vec<IssueChoice> {
        let mut seen = HashSet::new();
        let mut choices: Vec<IssueChoice> = self
            .accounts()
            .filter_map(|account| match &account.listed {
                Listed::Ready { choices, .. } => Some(choices),
                _ => None,
            })
            .flatten()
            .filter(|choice| seen.insert((choice.kind, choice.id.clone())))
            .cloned()
            .collect();
        choices.sort_by_cached_key(|choice| {
            (
                choice.kind == LinkKind::Container,
                choice.name.to_lowercase(),
                choice.organization.to_lowercase(),
            )
        });
        choices
    }
}

/// Where the links in effect come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkSource {
    /// Nothing names any: every issue is taken.
    Nowhere,
    /// The repository's settings file.
    File,
    /// The user's pick, with none in the file.
    Picked,
    /// The user's pick, instead of the file's list.
    PickedOverFile,
}

/// Where the links in effect among `links` come from.
pub(crate) const fn source(links: &TrackerLinks) -> LinkSource {
    match (&links.picked, links.file.is_empty()) {
        (None, true) => LinkSource::Nowhere,
        (None, false) => LinkSource::File,
        (Some(_), true) => LinkSource::Picked,
        (Some(_), false) => LinkSource::PickedOverFile,
    }
}

/// The links in effect: the pick, else the file's.
pub(crate) fn in_effect(links: &TrackerLinks) -> &[IssueLink] {
    links.picked.as_deref().unwrap_or(&links.file)
}

/// One link in effect, as its row shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkRow {
    /// What it names.
    pub(crate) kind: LinkKind,
    /// Its name now, else the one it was picked under or the key a file names
    /// it by; `None` when nothing says it.
    pub(crate) name: Option<String>,
    /// The numbering prefix of the one thing it names; empty for a Linear
    /// project and for a link nothing connected has.
    pub(crate) key: String,
    /// The organizations of what it names: none for a link nothing connected
    /// has, several for a key more than one of them uses.
    pub(crate) organizations: Vec<String>,
    /// Every account has answered and none has it, so it takes no issues.
    pub(crate) missing: bool,
    /// A Kaneo key more than one project has, so it takes no issues either.
    pub(crate) ambiguous: bool,
}

/// The rows of `links` in effect, named by what `offers` knows.
pub(crate) fn rows(links: &TrackerLinks, offers: Offers<'_>) -> Vec<LinkRow> {
    let choices = offers.choices();
    in_effect(links)
        .iter()
        .map(|link| row(link, &choices, offers))
        .collect()
}

/// Those of `choices` of `tracker` that `link` names, and whether it is a Kaneo
/// key several of them have. Such a key takes no issue, while a Linear one takes
/// those of every team that has it.
fn named<'a>(
    link: &IssueLink,
    choices: &'a [IssueChoice],
    tracker: LinkTracker,
) -> (Vec<&'a IssueChoice>, bool) {
    let found = choices.iter().filter(|choice| choice.is(link));
    if tracker == LinkTracker::Linear {
        return (found.collect(), false);
    }
    let projects = choices
        .iter()
        .map(|choice| (choice.id.as_str(), choice.key.as_str()));
    match link.kaneo_project(projects) {
        KaneoNamed::One(id) => (found.filter(|choice| choice.id == id).collect(), false),
        KaneoNamed::Several => (found.collect(), true),
        KaneoNamed::Nothing => (Vec::new(), false),
    }
}

/// The row of `link` over `choices`, all that `offers` has.
fn row(link: &IssueLink, choices: &[IssueChoice], offers: Offers<'_>) -> LinkRow {
    let (found, ambiguous) = named(link, choices, offers.tracker);
    let mut organizations: Vec<String> = Vec::new();
    for choice in &found {
        if !organizations.contains(&choice.organization) {
            organizations.push(choice.organization.clone());
        }
    }
    let (name, key) = match found.as_slice() {
        [one] => (Some(one.name.clone()), one.key.clone()),
        _ => (stored_name(link), String::new()),
    };
    LinkRow {
        kind: link.kind,
        name,
        key,
        organizations,
        missing: found.is_empty() && offers.complete() && !offers.cut_short(link.kind),
        ambiguous,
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

/// The choices that match every word of `text`, in a name, a key or an
/// organization; all of them for no text.
pub(crate) fn search(choices: &[IssueChoice], text: &str) -> Vec<IssueChoice> {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    choices
        .iter()
        .filter(|choice| {
            let said =
                format!("{} {} {}", choice.name, choice.key, choice.organization).to_lowercase();
            words.iter().all(|word| said.contains(word))
        })
        .cloned()
        .collect()
}

/// The kind and the id of everything `offers` has that `links` in effect name.
pub(crate) fn linked(links: &TrackerLinks, offers: Offers<'_>) -> HashSet<(LinkKind, String)> {
    let choices = offers.choices();
    in_effect(links)
        .iter()
        .map(|link| named(link, &choices, offers.tracker))
        .filter(|(_, ambiguous)| !ambiguous)
        .flat_map(|(found, _)| found)
        .map(|choice| (choice.kind, choice.id.clone()))
        .collect()
}

/// The list to send when `choice` is added to `links`: what is in effect, so a
/// first pick keeps what the file names, and `choice` after it, or in place of
/// the ambiguous Kaneo key it settles. A key that names one thing becomes that
/// thing's id, once `offers` is complete.
pub(crate) fn added(
    links: &TrackerLinks,
    choice: &IssueChoice,
    offers: Offers<'_>,
) -> Vec<IssueLink> {
    let choices = offers.choices();
    let mut there = linked(links, offers).contains(&(choice.kind, choice.id.clone()));
    let mut list = Vec::new();
    for link in in_effect(links) {
        if !choice.is(link) || !named(link, &choices, offers.tracker).1 {
            list.push(pinned(link, &choices, offers));
        } else if !there {
            list.push(choice.link());
            there = true;
        }
    }
    if !there {
        list.push(choice.link());
    }
    list
}

/// The list to send when the link in effect at `index` is removed. The last one
/// leaves an empty list, which takes every issue whatever the file names.
pub(crate) fn removed(links: &TrackerLinks, index: usize, offers: Offers<'_>) -> Vec<IssueLink> {
    let choices = offers.choices();
    in_effect(links)
        .iter()
        .enumerate()
        .filter(|(at, _)| *at != index)
        .map(|(_, link)| pinned(link, &choices, offers))
        .collect()
}

/// `link` by the id and the name of the one thing among `choices` it names, or
/// as it is while `offers` may lack another: an account that hasn't answered,
/// or one with more than it lists.
fn pinned(link: &IssueLink, choices: &[IssueChoice], offers: Offers<'_>) -> IssueLink {
    let all = offers.complete() && !offers.cut_short(link.kind);
    match named(link, choices, offers.tracker).0.as_slice() {
        [one] if one.id == link.id || all => one.link(),
        _ => link.clone(),
    }
}

#[cfg(test)]
mod tests;
