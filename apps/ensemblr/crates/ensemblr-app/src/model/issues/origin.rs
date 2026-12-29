//! What the Issues view's first two menus pick: where the issues come from,
//! and one of that source's teams or repositories, never both.

use ensemblr_client::integrations::{ForgeRepository, IssueScope};
use ensemblr_core::forge::{Forge, GITLAB_HOST};
use ensemblr_core::integrations::{
    ContainerId, IssueAccountId, IssueCapabilities, IssueState, TrackerIssue, TrackerKey,
};

use super::IssuesModel;
use crate::model::trackers::SourceFacet;
use crate::strings::integrations::forge_issues as forge_words;
use crate::strings::integrations::trackers as words;

/// What the source menu picks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum IssueOrigin {
    /// Every account and forge.
    #[default]
    All,
    /// One Tracker account.
    Account(IssueAccountId),
    /// One forge's repositories.
    Forge(Forge),
}

/// What the second menu picks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IssueContainerPick {
    /// A Linear team or a Kaneo project.
    Team(ContainerId),
    /// A GitHub or GitLab repository.
    Repository(ContainerId),
}

/// The forge `issue` is on, `None` for a Tracker account's.
pub(crate) fn forge_of(issue: &TrackerIssue) -> Option<Forge> {
    match issue.key {
        TrackerKey::Github { .. } => Some(Forge::Github),
        TrackerKey::Gitlab { .. } => Some(Forge::Gitlab),
        TrackerKey::Linear { .. } | TrackerKey::Kaneo { .. } => None,
    }
}

/// What `repository` is called in the menu: its path, with the host before a
/// self-managed GitLab's.
fn repository_label(repository: &ForgeRepository) -> String {
    let container = &repository.container;
    let host = container.id.split('/').next().unwrap_or_default();
    if repository.forge == Forge::Gitlab && host != GITLAB_HOST {
        format!("{host}/{}", container.key)
    } else {
        container.key.clone()
    }
}

/// The longest repository path a filter's button reads whole.
const WHOLE_PATH: usize = 24;

/// Returns the repository path `label` as a filter's button reads it: whole
/// while it is short, else its last part, which tells repositories apart where
/// a cut at the end would leave only their owner.
pub(crate) fn short_path(label: &str) -> String {
    if label.chars().count() <= WHOLE_PATH {
        return label.to_owned();
    }
    label
        .rsplit_once('/')
        .map_or_else(|| label.to_owned(), |(_, name)| name.to_owned())
}

impl IssuesModel {
    /// The source menu's pick.
    pub(crate) fn origin(&self) -> IssueOrigin {
        match (self.forge_filter, self.filter.account) {
            (Some(forge), _) => IssueOrigin::Forge(forge),
            (None, Some(account)) => IssueOrigin::Account(account),
            (None, None) => IssueOrigin::All,
        }
    }

    /// Picks the source; the team and repository filters start again. A forge
    /// has no started state, so picking one shows the Recent window.
    pub(crate) fn set_origin(&mut self, origin: IssueOrigin) {
        (self.filter.account, self.forge_filter) = match origin {
            IssueOrigin::All => (None, None),
            IssueOrigin::Account(account) => (Some(account), None),
            IssueOrigin::Forge(forge) => (None, Some(forge)),
        };
        if matches!(origin, IssueOrigin::Forge(_)) {
            self.filter.scope = IssueScope::Window;
        }
        self.filter.team = None;
        self.repository = None;
        self.drop_search_hits();
    }

    /// The forges that have a repository listed, GitHub first.
    pub(crate) fn forges_listed(&self) -> Vec<Forge> {
        let repositories = self.forges.repositories();
        [Forge::Github, Forge::Gitlab]
            .into_iter()
            .filter(|forge| repositories.iter().any(|held| held.forge == *forge))
            .collect()
    }

    /// Returns the source menu's choices: everything, each account, then each
    /// forge. Without a forge, everything is named "All organizations", as the
    /// accounts' menu always was.
    pub(crate) fn origin_options(&self) -> Vec<(IssueOrigin, String)> {
        let accounts = self
            .account_options()
            .into_iter()
            .filter_map(|(account, name)| Some((IssueOrigin::Account(account?), name)));
        let forges = self.forges_listed().into_iter().map(|forge| {
            let facet = match forge {
                Forge::Github => SourceFacet::Github,
                Forge::Gitlab => SourceFacet::Gitlab,
            };
            (IssueOrigin::Forge(forge), words::source(facet).to_owned())
        });
        let everything = if self.forges_listed().is_empty() {
            crate::strings::integrations::linear::ALL_ORGANIZATIONS.to_string()
        } else {
            words::source(SourceFacet::All).to_owned()
        };
        std::iter::once((IssueOrigin::All, everything))
            .chain(accounts)
            .chain(forges)
            .collect()
    }

    /// Whether the source menu shows: with one source it would only repeat
    /// the title.
    pub(crate) fn offers_origin_filter(&self) -> bool {
        self.origin_options().len() > 2
    }

    /// Whether the window menu (Recent, Started) shows: it narrows Tracker
    /// accounts, and a forge has no started state.
    pub(crate) fn offers_scope(&self) -> bool {
        self.connected() && self.forge_filter.is_none()
    }

    /// The second menu's choices beside its own "all" entry: the teams and
    /// the repositories the source picked has. Fewer than two need no menu.
    pub(crate) fn container_options(&self) -> Vec<(IssueContainerPick, String)> {
        let forge = self.forge_filter;
        let teams = self
            .team_options()
            .into_iter()
            .filter(|_| forge.is_none())
            .filter_map(|(team, label)| Some((IssueContainerPick::Team(team?), label)));
        let mut repositories: Vec<_> = self
            .forges
            .repositories()
            .into_iter()
            .filter(|_| self.filter.account.is_none())
            .filter(|repository| forge.is_none_or(|forge| repository.forge == forge))
            .map(|repository| {
                let id = ContainerId::from(repository.container.id.clone());
                (
                    IssueContainerPick::Repository(id),
                    repository_label(repository),
                )
            })
            .collect();
        repositories.sort_by(|(_, left), (_, right)| left.cmp(right));
        teams.chain(repositories).collect()
    }

    /// Returns the second menu's choices, its "all" entry first, or `None`
    /// when the menu has nothing to choose and is hidden.
    ///
    /// Without a forge, or with an account picked, it is the accounts' team
    /// menu. Otherwise it lists the teams and repositories the source picked
    /// has, and needs two of them. While the repositories of somebody known to
    /// have no account are on their way, there is no team to name either.
    pub(crate) fn container_menu(&self) -> Option<Vec<(Option<IssueContainerPick>, String)>> {
        let teams_only = match self.origin() {
            IssueOrigin::Account(_) => true,
            IssueOrigin::All => self.forges.repositories().is_empty(),
            IssueOrigin::Forge(_) => false,
        };
        if teams_only {
            if self.info.is_some() && !self.connected() {
                return None;
            }
            let teams = self.team_options().into_iter();
            return self
                .offers_in_view(|capabilities| capabilities.container_filter)
                .then(|| {
                    teams
                        .map(|(team, label)| (team.map(IssueContainerPick::Team), label))
                        .collect()
                });
        }
        let choices = self.container_options();
        if choices.len() < 2 {
            return None;
        }
        let has_teams = choices
            .iter()
            .any(|(pick, _)| matches!(pick, IssueContainerPick::Team(_)));
        let everything = if has_teams {
            forge_words::ALL_CONTAINERS
        } else {
            forge_words::ALL_REPOSITORIES
        };
        Some(
            std::iter::once((None, everything.to_string()))
                .chain(choices.into_iter().map(|(pick, label)| (Some(pick), label)))
                .collect(),
        )
    }

    /// Returns the source `pick` of the second menu belongs to, whose mark its
    /// row draws when the menu mixes sources; `None` when it can't be told.
    pub(crate) fn container_source(&self, pick: &IssueContainerPick) -> Option<IssueOrigin> {
        match pick {
            IssueContainerPick::Team(team) => self
                .known_teams
                .get(team)
                .and_then(|team| team.account)
                .map(IssueOrigin::Account),
            IssueContainerPick::Repository(id) => self
                .forges
                .repositories()
                .into_iter()
                .find(|repository| repository.container.id == id.as_str())
                .map(|repository| IssueOrigin::Forge(repository.forge)),
        }
    }

    /// The second menu's pick.
    pub(crate) fn container(&self) -> Option<IssueContainerPick> {
        self.repository
            .clone()
            .map(IssueContainerPick::Repository)
            .or_else(|| self.filter.team.clone().map(IssueContainerPick::Team))
    }

    /// Picks a team, a repository or neither.
    pub(crate) fn set_container(&mut self, pick: Option<IssueContainerPick>) {
        (self.filter.team, self.repository) = match pick {
            Some(IssueContainerPick::Team(team)) => (Some(team), None),
            Some(IssueContainerPick::Repository(repository)) => (None, Some(repository)),
            None => (None, None),
        };
        self.drop_search_hits();
    }

    /// The repositories with more open issues than are listed, among those
    /// the filters show, by their menu labels.
    pub(crate) fn capped_repositories(&self) -> Vec<String> {
        if self.filter.account.is_some() || self.filter.team.is_some() {
            return Vec::new();
        }
        let cut = self.forges.cut(!self.search_text().is_empty());
        self.forges
            .repositories()
            .into_iter()
            .filter(|repository| {
                let id = &repository.container.id;
                cut.iter().any(|cut| cut.as_str() == id)
                    && self.forge_filter.is_none_or(|f| repository.forge == f)
                    && self.repository.as_ref().is_none_or(|r| r.as_str() == id)
            })
            .map(repository_label)
            .collect()
    }

    /// Drops a forge or repository filter nothing has any more. Only once
    /// every Environment listed: until then it may still be on its way.
    pub(crate) fn prune_forge_filters(&mut self) {
        if !self.forges.all_listed() {
            return;
        }
        let repositories = self.forges.repositories();
        let gone_forge = self
            .forge_filter
            .is_some_and(|forge| repositories.iter().all(|held| held.forge != forge));
        let gone_repository = self.repository.as_ref().is_some_and(|picked| {
            repositories
                .iter()
                .all(|held| held.container.id != picked.as_str())
        });
        if gone_forge {
            self.forge_filter = None;
        }
        if gone_forge || gone_repository {
            self.repository = None;
            self.drop_search_hits();
        }
    }

    /// Whether the source and container picks let `issue` through, and, for a
    /// forge issue, the window: Started holds none, Unstarted the open ones.
    pub(super) fn picked(&self, issue: &TrackerIssue) -> bool {
        let Some(forge) = forge_of(issue) else {
            return self.forge_filter.is_none()
                && self.repository.is_none()
                && self
                    .filter
                    .account
                    .is_none_or(|account| issue.account == Some(account));
        };
        let in_window = match self.filter.scope {
            _ if !self.offers_scope() => true,
            IssueScope::Window => true,
            IssueScope::Unstarted => issue.state == IssueState::Open,
            IssueScope::Started => false,
        };
        in_window
            && self.filter.account.is_none()
            && self.filter.team.is_none()
            && self.forge_filter.is_none_or(|picked| picked == forge)
            && self.repository.as_ref().is_none_or(|picked| {
                issue
                    .container
                    .as_ref()
                    .is_some_and(|held| held.id == picked.as_str())
            })
    }

    /// Whether `issue`'s source can do what `capability` reads.
    pub(crate) fn offers_issue(
        &self,
        issue: &TrackerIssue,
        capability: fn(&IssueCapabilities) -> bool,
    ) -> bool {
        match forge_of(issue) {
            Some(_) => capability(&IssueCapabilities::FORGE),
            None => self.offers(issue.account, capability),
        }
    }
}
