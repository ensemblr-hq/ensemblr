//! Forges (phase 27; ADR 0239): which service a Project's code is hosted
//! on, how its pages are addressed, and what a host can do. Pure, no I/O.
//!
//! A Project has at most one [`Forge`], decided by [`classify`] from its
//! `origin`, the hosts `glab` is signed in to and the `git.forge` setting.
//! The URL rules of each forge sit here as functions, so no caller builds a
//! pull request's page by hand.

use serde::{Deserialize, Serialize};

/// The host GitHub's pull requests live on. No other host is GitHub (ADR
/// 0239).
pub const GITHUB_HOST: &str = "github.com";

/// The hosted GitLab, which is GitLab without `glab` knowing it.
pub const GITLAB_HOST: &str = "gitlab.com";

/// A service a Project's code is hosted on and reviewed through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Forge {
    /// GitHub, on `github.com`, reached through `gh`.
    Github,
    /// GitLab, on gitlab.com or a self-managed host, reached through `glab`.
    Gitlab,
}

impl Forge {
    /// The forge's name as a user reads it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Github => "GitHub",
            Self::Gitlab => "GitLab",
        }
    }

    /// The forge CLI's program name: `gh` or `glab`.
    #[must_use]
    pub const fn cli(self) -> &'static str {
        match self {
            Self::Github => "gh",
            Self::Gitlab => "glab",
        }
    }
}

/// A repository on a forge. `path` keeps every namespace segment, so
/// `group/sub/project` is one path and `owner/repo` is a path of two.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ForgeRepo {
    /// Which forge.
    pub forge: Forge,
    /// Its host, `github.com` or `git.example.test`.
    pub host: String,
    /// Its path on the host, without a leading or trailing slash.
    pub path: String,
    /// Its page, `https://<host>/<path>`.
    pub web_url: String,
}

impl ForgeRepo {
    /// The repository `path` on `host` of `forge`, with its page written
    /// out.
    #[must_use]
    pub fn new(forge: Forge, host: &str, path: &str) -> Self {
        let host = host.to_ascii_lowercase();
        let path = path.trim_matches('/').to_owned();
        Self {
            forge,
            web_url: format!("https://{host}/{path}"),
            host,
            path,
        }
    }

    /// `host/path`, the way a GitLab tracker key and `--repo` name it.
    #[must_use]
    pub fn host_path(&self) -> String {
        format!("{}/{}", self.host, self.path)
    }

    /// The explicit repository argument for prompts: GitHub's slug or a hosted URL.
    #[must_use]
    pub fn prompt_argument(&self) -> &str {
        match self.forge {
            Forge::Github if self.host == GITHUB_HOST => &self.path,
            Forge::Github | Forge::Gitlab => &self.web_url,
        }
    }

    /// The path the way `gh` names a repository, `owner/name`; the whole
    /// path on GitLab.
    #[must_use]
    pub fn slug(&self) -> &str {
        &self.path
    }
}

/// The `git.forge` setting: which forge a Project is on, when the host
/// doesn't say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForgeSetting {
    /// Decide from the host ([`classify`]).
    #[default]
    Auto,
    /// GitHub. Only `github.com` is, as without the setting.
    Github,
    /// GitLab, on whatever host `origin` names.
    Gitlab,
    /// No forge, whatever the host.
    None,
}

impl ForgeSetting {
    /// Its word in `settings.toml`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Github => "github",
            Self::Gitlab => "gitlab",
            Self::None => "none",
        }
    }

    /// The setting a `settings.toml` word names; `None` for any other.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "auto" => Self::Auto,
            "github" => Self::Github,
            "gitlab" => Self::Gitlab,
            "none" => Self::None,
            _ => return None,
        })
    }
}

/// A forge's forge, host and path, as [`classify`] decides them.
pub type Classified = (Forge, String, String);

/// Decides a Project's forge (ADR 0239).
///
/// `origin_key` is the Project's `origin` as `host/path`, written as
/// [`crate::project_key::normalize`] writes it (or with the path's case kept;
/// only the host is compared). `gitlab_hosts` are the hosts `glab` is signed
/// in to and the one `GITLAB_HOST` names.
///
/// 1. `setting` first: [`ForgeSetting::None`] gives nothing,
///    [`ForgeSetting::Gitlab`] makes any host GitLab, and
///    [`ForgeSetting::Github`] accepts `github.com` only.
/// 2. `github.com` is GitHub.
/// 3. `gitlab.com` and any host in `gitlab_hosts` are GitLab.
/// 4. Any other host has no forge.
///
/// A host matches whole and without regard to case, so `evilgithub.com` and
/// `github.com.evil` are no GitHub. `None` too when the key has no path of
/// two segments or more.
#[must_use]
pub fn classify(
    origin_key: &str,
    setting: ForgeSetting,
    gitlab_hosts: &[String],
) -> Option<Classified> {
    let (host, path) = origin_key.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let path = path.trim_matches('/');
    if host.is_empty() || path.split('/').count() < 2 || path.split('/').any(str::is_empty) {
        return None;
    }
    let forge = match setting {
        ForgeSetting::Gitlab => Forge::Gitlab,
        ForgeSetting::Github | ForgeSetting::Auto if host == GITHUB_HOST => Forge::Github,
        ForgeSetting::Auto
            if host == GITLAB_HOST
                || gitlab_hosts
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(&host)) =>
        {
            Forge::Gitlab
        }
        ForgeSetting::None | ForgeSetting::Github | ForgeSetting::Auto => return None,
    };
    if forge == Forge::Github && path.split('/').count() != 2 {
        return None;
    }
    Some((forge, host, path.to_owned()))
}

/// The page of pull request or merge request `number` of `repo`.
#[must_use]
pub fn change_url(repo: &ForgeRepo, number: u64) -> String {
    match repo.forge {
        Forge::Github => format!("{}/pull/{number}", repo.web_url),
        Forge::Gitlab => format!("{}/-/merge_requests/{number}", repo.web_url),
    }
}

/// The page of issue `number` of `repo`.
#[must_use]
pub fn issue_url(repo: &ForgeRepo, number: u64) -> String {
    match repo.forge {
        Forge::Github => format!("{}/issues/{number}", repo.web_url),
        Forge::Gitlab => format!("{}/-/issues/{number}", repo.web_url),
    }
}

/// The page that starts a new pull request or merge request from `head`,
/// into `base` when given: GitHub's compare page with `expand=1`, GitLab's
/// new merge request page with both branches filled in.
///
/// - `repo`: the repository the page belongs to.
/// - `base`: the branch to merge into; the repository's default without one.
/// - `head`: the branch to merge.
///
/// Returns the URL, the branch names percent-encoded: `#` and `%` are legal
/// in a branch name and would otherwise read as a fragment or an escape.
#[must_use]
pub fn new_change_url(repo: &ForgeRepo, base: Option<&str>, head: &str) -> String {
    match repo.forge {
        Forge::Github => {
            let head = encode(head);
            match base.map(encode) {
                Some(base) => format!("{}/compare/{base}...{head}?expand=1", repo.web_url),
                None => format!("{}/compare/{head}?expand=1", repo.web_url),
            }
        }
        Forge::Gitlab => {
            let mut url = format!(
                "{}/-/merge_requests/new?merge_request[source_branch]={}",
                repo.web_url,
                encode(head)
            );
            if let Some(base) = base {
                url.push_str("&merge_request[target_branch]=");
                url.push_str(&encode(base));
            }
            url
        }
    }
}

/// `value` percent-encoded for a URL's path or query: everything but
/// unreserved characters and `/`, which branch names keep.
fn encode(value: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            out.push(char::from(byte));
        } else {
            let _infallible = write!(out, "%{byte:02X}");
        }
    }
    out
}

/// A pull request, merge request or issue a page names.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ForgeLink {
    /// Which forge the page's shape says.
    pub forge: Forge,
    /// Its host, lowercased.
    pub host: String,
    /// The repository's path.
    pub path: String,
    /// The number: GitHub's, or GitLab's project-scoped `iid`.
    pub number: u64,
}

impl ForgeLink {
    /// The repository the page belongs to.
    #[must_use]
    pub fn repo(&self) -> ForgeRepo {
        ForgeRepo::new(self.forge, &self.host, &self.path)
    }
}

/// One issue on a forge, however its repository is reached or named now
/// (ADR 0271).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeIssue {
    page: ForgeLink,
    id: Option<String>,
}

impl ForgeIssue {
    /// The issue whose page is `url`, with its forge's own `id` when known.
    /// `None` when `url` is no issue's page.
    #[must_use]
    pub fn new(url: &str, id: Option<String>) -> Option<Self> {
        Some(Self {
            page: parse_issue_url(url)?,
            id,
        })
    }

    /// Its number in its repository, which a rename keeps.
    #[must_use]
    pub const fn number(&self) -> u64 {
        self.page.number
    }

    /// Whether both are one issue: the same host and id when both have an id,
    /// else the same page.
    #[must_use]
    pub fn is(&self, other: &Self) -> bool {
        match (&self.id, &other.id) {
            (Some(id), Some(other_id)) => self.page.host == other.page.host && id == other_id,
            _ => self.page == other.page,
        }
    }
}

/// Reads a pull request's or merge request's page: `/pull/N` on GitHub,
/// `/-/merge_requests/N` on GitLab, nested groups included. The query and the
/// fragment are ignored. `None` for anything else, a trailing path such as
/// `/pull/7/files` included.
#[must_use]
pub fn parse_change_url(url: &str) -> Option<ForgeLink> {
    let (host, rest) = split_url(url)?;
    if let Some((path, number)) = rest.rsplit_once("/-/merge_requests/") {
        return link(Forge::Gitlab, &host, path, number);
    }
    let (path, number) = rest.rsplit_once("/pull/")?;
    link(Forge::Github, &host, path, number)
}

/// Reads an issue's page: `/issues/N` (GitHub; also GitLab's older form),
/// `/-/issues/N` and `/-/work_items/N` (GitLab), nested groups included. The
/// query and the fragment are ignored.
#[must_use]
pub fn parse_issue_url(url: &str) -> Option<ForgeLink> {
    let (host, rest) = split_url(url)?;
    for marker in ["/-/issues/", "/-/work_items/"] {
        if let Some((path, number)) = rest.rsplit_once(marker) {
            return link(Forge::Gitlab, &host, path, number);
        }
    }
    let (path, number) = rest.rsplit_once("/issues/")?;
    let forge = if host == GITHUB_HOST {
        Forge::Github
    } else {
        Forge::Gitlab
    };
    link(forge, &host, path, number)
}

/// The host and the path of an `http` or `https` page, query and fragment
/// dropped; `None` for another scheme or no path.
fn split_url(url: &str) -> Option<(String, String)> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let rest = rest.split(['?', '#']).next()?;
    let (host, path) = rest.split_once('/')?;
    (!host.is_empty() && !host.contains('@')).then(|| (host.to_ascii_lowercase(), path.to_owned()))
}

/// The page `path` and `number` name on `host`, when both are well formed.
fn link(forge: Forge, host: &str, path: &str, number: &str) -> Option<ForgeLink> {
    let path = path.trim_matches('/');
    let valid = path.split('/').count() >= 2 && path.split('/').all(|part| !part.is_empty());
    let number = number.parse::<u64>().ok()?;
    (valid && number > 0 && (forge != Forge::Github || path.split('/').count() == 2)).then(|| {
        ForgeLink {
            forge,
            host: host.to_owned(),
            path: path.to_owned(),
            number,
        }
    })
}

/// Whether a host's feature is there, absent, or not found out yet. Unknown
/// shows as unknown, never as passing (ADR 0239).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// The host or project has it.
    Supported,
    /// It doesn't, such as a paid feature on a free plan or a version too
    /// old.
    Unsupported,
    /// Not found out: the call that would say wasn't made or failed.
    #[default]
    Unknown,
}

/// What a host and project were found to support.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct ForgeCapabilities {
    /// Merge request approvals and approval rules.
    pub approvals: Capability,
    /// Merge trains.
    pub merge_trains: Capability,
    /// `detailed_merge_status` on a merge request.
    pub detailed_merge_status: Capability,
    /// The merge call's `auto_merge` parameter, which older servers spell
    /// `merge_when_pipeline_succeeds`.
    pub auto_merge_param: Capability,
    /// Deployments and environments.
    pub deployments: Capability,
    /// External status checks.
    pub external_status_checks: Capability,
}

#[cfg(test)]
mod tests;
