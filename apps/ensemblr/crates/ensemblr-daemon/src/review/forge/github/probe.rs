//! GitHub's probes (ADR 0241): the repository's recently updated pull
//! requests, a pull request, and a commit's check suites and combined
//! status, each a conditional `gh api` request that costs nothing against
//! the primary rate limit when it answers 304. This module builds their
//! paths and reads their JSON; the scheduler is [`super::super::probe`].

use ensemblr_core::forge::ForgeRepo;
use ensemblr_core::review::pr::{PrSnapshot, PrState};
use serde::Deserialize;

/// How many pull requests the repository probe asks for.
const PULLS_PER_PAGE: u32 = 50;

/// The repository probe's path: its pull requests, most recently updated
/// first.
pub(in crate::review) fn pulls_path(repo: &ForgeRepo) -> String {
    format!(
        "repos/{}/pulls?state=all&sort=updated&direction=desc&per_page={PULLS_PER_PAGE}",
        repo.path
    )
}

/// One pull request's path.
pub(in crate::review) fn pull_path(repo: &ForgeRepo, number: u64) -> String {
    format!("repos/{}/pulls/{number}", repo.path)
}

/// The path of the check suites of commit `sha`.
pub(in crate::review) fn suites_path(repo: &ForgeRepo, sha: &str) -> String {
    format!(
        "repos/{}/commits/{sha}/check-suites?per_page=100",
        repo.path
    )
}

/// The path of the combined status of commit `sha`.
pub(in crate::review) fn status_path(repo: &ForgeRepo, sha: &str) -> String {
    format!("repos/{}/commits/{sha}/status", repo.path)
}

/// Where a probed pull request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::review) enum Standing {
    /// Open or a draft.
    Open,
    /// Merged.
    Merged,
    /// Closed without merging.
    Closed,
}

/// A pull request as a probe sees it: enough to tell whether it differs from
/// the snapshot, and no more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::review) struct Probed {
    /// Its number.
    pub(in crate::review) number: u64,
    /// Whether its head repository can match a Workspace in the probed repository.
    pub(in crate::review) workspace_head: bool,
    /// Its head branch.
    pub(in crate::review) head_ref: String,
    /// Its head commit.
    pub(in crate::review) head_sha: String,
    /// The branch it merges into.
    pub(in crate::review) base_ref: String,
    /// Where it stands.
    pub(in crate::review) standing: Standing,
    /// It is a draft.
    pub(in crate::review) draft: bool,
    /// When it last changed, as the forge wrote it.
    pub(in crate::review) updated_at: String,
}

impl Probed {
    /// What a poke for this version of the pull request is remembered as.
    pub(in crate::review) fn version(&self) -> String {
        format!(
            "{}:{}:{:?}:{}:{}",
            self.number, self.head_sha, self.standing, self.draft, self.updated_at
        )
    }

    /// Whether `snapshot` is this pull request, as the probe sees it: the
    /// same number, head, standing, draft flag and time of change.
    pub(in crate::review) fn matches(&self, snapshot: &PrSnapshot) -> bool {
        let standing = match snapshot.state {
            PrState::Draft | PrState::Open => Standing::Open,
            PrState::Merged { .. } => Standing::Merged,
            PrState::Closed => Standing::Closed,
        };
        let updated = chrono::DateTime::parse_from_rfc3339(&self.updated_at)
            .ok()
            .map(|time| time.timestamp_millis());
        snapshot.pr.number == self.number
            && snapshot
                .head
                .to_string()
                .eq_ignore_ascii_case(&self.head_sha)
            && standing == self.standing
            && (self.standing != Standing::Open
                || self.draft == matches!(snapshot.state, PrState::Draft))
            && updated == Some(snapshot.updated_at)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawPull {
    number: u64,
    state: String,
    draft: bool,
    merged_at: Option<String>,
    updated_at: String,
    head: RawHead,
    base: RawBase,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawHead {
    #[serde(rename = "ref")]
    name: String,
    sha: String,
    repo: Option<RawRepo>,
}

/// The head repository identity supplied by GitHub.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawRepo {
    full_name: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawBase {
    #[serde(rename = "ref")]
    name: String,
}

impl From<RawPull> for Probed {
    /// Converts GitHub response `raw` into its scheduling identity.
    fn from(raw: RawPull) -> Self {
        let standing = match (raw.state.as_str(), raw.merged_at.is_some()) {
            ("open", _) => Standing::Open,
            (_, true) => Standing::Merged,
            _ => Standing::Closed,
        };
        Self {
            workspace_head: true,
            number: raw.number,
            head_ref: raw.head.name,
            head_sha: raw.head.sha,
            base_ref: raw.base.name,
            standing,
            draft: raw.draft,
            updated_at: raw.updated_at,
        }
    }
}

/// Reads every pull request in `body` for base-move signals, marking heads
/// from `repo` as eligible for Workspace matching; returns none for invalid JSON.
pub(in crate::review) fn pulls(body: &[u8], repo: &ForgeRepo) -> Option<Vec<Probed>> {
    let raw: Vec<RawPull> = serde_json::from_slice(body).ok()?;
    Some(
        raw.into_iter()
            .map(|pull| {
                let workspace_head = pull
                    .head
                    .repo
                    .as_ref()
                    .is_some_and(|head| head.full_name.eq_ignore_ascii_case(&repo.path));
                Probed {
                    workspace_head,
                    ..Probed::from(pull)
                }
            })
            .collect(),
    )
}

/// The pull request a pull request probe's body describes.
pub(in crate::review) fn pull(body: &[u8]) -> Option<Probed> {
    let raw: RawPull = serde_json::from_slice(body).ok()?;
    (raw.number > 0).then(|| Probed::from(raw))
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawSuites {
    total_count: u64,
    check_suites: Vec<RawSuite>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawSuite {
    status: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct RawStatus {
    state: String,
    total_count: u64,
}

/// What a commit's check suites and combined status say, in all that a
/// probe needs of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::review) struct Checks {
    /// How many check suites the commit has.
    pub(in crate::review) suites: u64,
    /// A suite or the combined status is still running.
    pub(in crate::review) pending: bool,
}

/// What the body of a check-suites probe says.
pub(in crate::review) fn suites(body: &[u8]) -> Option<Checks> {
    let raw: RawSuites = serde_json::from_slice(body).ok()?;
    Some(Checks {
        suites: raw.total_count,
        pending: raw
            .check_suites
            .iter()
            .any(|suite| suite.status != "completed"),
    })
}

/// What the body of a combined-status probe says.
pub(in crate::review) fn status(body: &[u8]) -> Option<Checks> {
    let raw: RawStatus = serde_json::from_slice(body).ok()?;
    Some(Checks {
        suites: 0,
        pending: raw.state == "pending" && raw.total_count > 0,
    })
}

#[cfg(test)]
mod tests {
    use super::{Standing, pulls, status, suites};

    #[test]
    fn a_pull_request_list_reads_each_standing() {
        let body = br#"[
          {"number":7,"state":"open","draft":true,"merged_at":null,"updated_at":"2026-12-11T10:00:00Z",
           "head":{"ref":"me/x","sha":"abc"},"base":{"ref":"main"}},
          {"number":6,"state":"closed","draft":false,"merged_at":"2026-12-10T10:00:00Z",
           "updated_at":"2026-12-10T10:00:00Z","head":{"ref":"me/y","sha":"def"},"base":{"ref":"main"}},
          {"number":5,"state":"closed","draft":false,"merged_at":null,
           "updated_at":"2026-12-09T10:00:00Z","head":{"ref":"me/z","sha":"fed"},"base":{"ref":"dev"}}
        ]"#;

        let repo = ensemblr_core::forge::ForgeRepo::new(
            ensemblr_core::forge::Forge::Github,
            "github.com",
            "o/r",
        );
        let body = String::from_utf8_lossy(body)
            .replace("\"head\":{", "\"head\":{\"repo\":{\"full_name\":\"o/r\"},");
        let list = pulls(body.as_bytes(), &repo).unwrap();

        let standings: Vec<_> = list.iter().map(|probed| probed.standing).collect();
        assert_eq!(
            standings,
            [Standing::Open, Standing::Merged, Standing::Closed]
        );
        assert!(list[0].draft && list[0].head_ref == "me/x" && list[2].base_ref == "dev");
        assert!(pulls(b"{}", &repo).is_none());
    }

    #[test]
    fn suites_and_status_say_whether_anything_still_runs() {
        let running = br#"{"total_count":2,"check_suites":[{"status":"completed"},{"status":"in_progress"}]}"#;
        let done = br#"{"total_count":1,"check_suites":[{"status":"completed"}]}"#;
        assert!(suites(running).unwrap().pending);
        assert_eq!(suites(done).unwrap().suites, 1);
        assert!(!suites(done).unwrap().pending);
        assert!(
            status(br#"{"state":"pending","total_count":2}"#)
                .unwrap()
                .pending
        );
        assert!(
            !status(br#"{"state":"pending","total_count":0}"#)
                .unwrap()
                .pending
        );
        assert!(
            !status(br#"{"state":"success","total_count":2}"#)
                .unwrap()
                .pending
        );
    }
    /// Keeps fork and deleted-head PRs for base signals without matching Workspace branches.
    #[test]
    fn repository_probes_keep_fork_merges_without_matching_workspace_heads() {
        let repo = ensemblr_core::forge::ForgeRepo::new(
            ensemblr_core::forge::Forge::Github,
            "github.com",
            "o/r",
        );
        let body = br#"[{"number":1,"head":{"ref":"work","repo":{"full_name":"o/r"}}},{"number":2,"state":"closed","merged_at":"2026-12-11T00:00:00Z","base":{"ref":"main"},"head":{"ref":"work","repo":{"full_name":"fork/r"}}},{"number":3,"head":{"ref":"work","repo":null}}]"#;
        let list = pulls(body, &repo).unwrap();
        assert_eq!(list[1].standing, Standing::Merged);
        assert_eq!(list[1].base_ref, "main");
        assert_eq!(
            pulls(body, &repo)
                .unwrap()
                .iter()
                .map(|pull| (pull.number, pull.workspace_head))
                .collect::<Vec<_>>(),
            [(1, true), (2, false), (3, false)]
        );
    }
}
