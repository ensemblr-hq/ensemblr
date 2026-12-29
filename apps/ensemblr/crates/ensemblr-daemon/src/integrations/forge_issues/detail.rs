//! One issue read in full, asked of the forge each time (ADR 0314).

mod github;
mod gitlab;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_core::forge::{Forge, GITHUB_HOST, parse_issue_url};
use ensemblr_core::integrations::Person;
use ensemblr_protocol::{Failure, ForgeIssueDetail, ForgeIssueRefusal};

use super::call::{self, Ask, Viewer};
use super::index::{self, Repository};
use super::{refresh, refused};
use crate::shared::Shared;

/// The most pages of comments one issue reads, a hundred a page.
const PAGES: usize = 5;

/// An issue of one repository, found by its page.
pub(super) struct Target {
    pub(super) repository: Repository,
    pub(super) number: u64,
    /// The checkout the CLI runs in.
    pub(super) dir: PathBuf,
}

/// An issue as it was read, with what only a write needs.
pub(super) struct Read {
    pub(super) detail: ForgeIssueDetail,
    /// GitLab's numeric id of the project, which a write is addressed to: a
    /// path may have been renamed.
    pub(super) project: Option<u64>,
    /// GitLab's numeric user ids, by login.
    pub(super) ids: HashMap<String, u64>,
}

/// The issue whose page is `url`, when it is of a Project's repository.
///
/// # Errors
///
/// [`ForgeIssueRefusal::UnknownRepository`] for any other address.
pub(super) async fn target(shared: &Arc<Shared>, url: &str) -> Result<Target, Failure> {
    let index = refresh::named(shared, |index| index.issue(url).is_some()).await;
    let unknown = || refused(ForgeIssueRefusal::UnknownRepository);
    let (repository, number) = index.issue(url).ok_or_else(unknown)?;
    let dir = index::checkout(shared, repository).ok_or_else(unknown)?;
    Ok(Target {
        repository: repository.clone(),
        number,
        dir,
    })
}

/// [`target`] for a read of a page, which waits for a Project still being
/// named no longer than `Config::forge_issues_wait`. An edit and a picture
/// wait for [`target`]'s own answer.
///
/// # Errors
///
/// As [`target`], and [`ForgeIssueRefusal::Unread`] when no repository named
/// in that time holds the page, which says nothing of whose it is.
pub(super) async fn linked(shared: &Arc<Shared>, url: &str) -> Result<Target, Failure> {
    let wait = shared.config.forge_issues_wait;
    let found = tokio::time::timeout(wait, target(shared, url)).await;
    found.unwrap_or_else(|_| {
        let page = parse_issue_url(url);
        let gitlab = page.is_some_and(|page| page.host != GITHUB_HOST);
        let forge = if gitlab { Forge::Gitlab } else { Forge::Github };
        let problem = call::failed(forge);
        Err(refused(ForgeIssueRefusal::Unread { problem }))
    })
}

/// Reads `target` anew.
///
/// # Errors
///
/// The refusal for an issue that is gone, is no issue, or couldn't be read.
pub(super) async fn read(shared: &Arc<Shared>, target: &Target) -> Result<Read, ForgeIssueRefusal> {
    let ask = Ask {
        shared,
        dir: &target.dir,
        waited: true,
    };
    let read = match target.repository.repo.forge {
        Forge::Github => github::read(ask, target).await?,
        Forge::Gitlab => gitlab::read(ask, target).await?,
    };
    let issue = &read.detail.row.issue;
    super::learn(shared, &target.repository, &issue.url, target.number);
    if let Some(login) = issue.viewer.clone() {
        let viewer = Viewer { login, id: None };
        refresh::checked(shared, &target.repository.repo.host, &Ok(viewer));
    }
    Ok(read)
}

/// `first`, then whoever of `more` isn't in it yet.
fn joined(first: Vec<Person>, more: impl IntoIterator<Item = Person>) -> Vec<Person> {
    let mut people = first;
    for person in more {
        if people.iter().all(|held| held.id != person.id) {
            people.push(person);
        }
    }
    people
}
