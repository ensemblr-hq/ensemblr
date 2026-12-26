//! GitLab review reads and writes through the signed-in `glab api`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use ensemblr_core::BranchName;
use ensemblr_core::forge::{Capability, ForgeCapabilities, ForgeRepo};
use ensemblr_core::review::CommitId;
use ensemblr_core::review::merge::MergeMethod;
use ensemblr_core::review::pr::{Check, ForgeThread, PrSnapshot, PrState, ReviewDecision};
use ensemblr_protocol::{Failure, MergeRefusal, ReviewFailure, ReviewGlab};
use serde_json::Value;

use super::parse;
use crate::config::Config;
use crate::forge::api::ApiAnswer;
use crate::glab;
use crate::review::forge::fetch::in_history;
use crate::review::forge::store::Repo;
use crate::review::run::Ran;
use crate::state::lock;

/// The largest REST page requested and the finite maximum number of pages.
const PAGE_SIZE: usize = 100;
/// Stops a broken server or a fixture that repeats pages from looping forever.
const MAX_PAGES: usize = 100;
/// How many pages of successful deployments, newest first, are searched for
/// a head's: GitLab can't filter them by commit, and a project's whole
/// history is far too much to read on every refresh.
const DEPLOYMENT_PAGES: usize = 10;
/// Version facts expire daily and hold no credential or account data.
type HostKey = (PathBuf, String);
static VERSIONS: OnceLock<Mutex<HashMap<HostKey, (Instant, Capability)>>> = OnceLock::new();
/// Endpoint facts scoped to the executable, host and project, never a token.
type ProjectKey = (PathBuf, String, String);
static CAPABILITIES: OnceLock<Mutex<HashMap<ProjectKey, ForgeCapabilities>>> = OnceLock::new();

/// Returns the non-secret cache identity for `config` and `repo`.
fn capability_key(config: &Config, repo: &Repo) -> ProjectKey {
    (
        config.glab.clone(),
        repo.forge.host.clone(),
        project_path(repo),
    )
}

/// Records an observed endpoint `status` in `repo` using `select` to choose the capability.
fn observe(
    config: &Config,
    repo: &Repo,
    status: u16,
    select: fn(&mut ForgeCapabilities) -> &mut Capability,
) {
    let capability = match status {
        200..=299 => Capability::Supported,
        403 | 404 => Capability::Unsupported,
        _ => return,
    };
    let mut cache = lock(CAPABILITIES.get_or_init(Mutex::default));
    let facts = cache.entry(capability_key(config, repo)).or_default();
    *select(facts) = capability;
}

/// Returns `repo`'s capabilities merged with endpoint facts observed through `config`.
pub(in crate::review) fn capabilities(config: &Config, repo: &Repo) -> ForgeCapabilities {
    let observed = lock(CAPABILITIES.get_or_init(Mutex::default))
        .get(&capability_key(config, repo))
        .copied()
        .unwrap_or_default();
    let merge = |old, new| if new == Capability::Unknown { old } else { new };
    ForgeCapabilities {
        approvals: merge(repo.capabilities.approvals, observed.approvals),
        merge_trains: merge(repo.capabilities.merge_trains, observed.merge_trains),
        detailed_merge_status: merge(
            repo.capabilities.detailed_merge_status,
            observed.detailed_merge_status,
        ),
        auto_merge_param: merge(
            repo.capabilities.auto_merge_param,
            observed.auto_merge_param,
        ),
        deployments: merge(repo.capabilities.deployments, observed.deployments),
        external_status_checks: merge(
            repo.capabilities.external_status_checks,
            observed.external_status_checks,
        ),
    }
}

/// Encodes `text` as a single URL path or query component.
pub(in crate::review) fn encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}

/// Returns the API project path for `repo`, preferring its numeric id.
pub(in crate::review) fn project_path(repo: &Repo) -> String {
    format!(
        "projects/{}",
        repo.project_id
            .map_or_else(|| encode(&repo.forge.path), |id| id.to_string())
    )
}

/// Returns the API path of merge request `number` in `repo`.
pub(in crate::review) fn mr_path(repo: &Repo, number: u64) -> String {
    format!("{}/merge_requests/{number}", project_path(repo))
}

/// Creates a typed failure for `command` with optional HTTP `status`.
fn failure(command: ReviewGlab, status: Option<u16>) -> Failure {
    Failure::Review(ReviewFailure::GlabFailed {
        command,
        status: status.map(i32::from),
    })
}

/// Checks `answer` from `host` for `command`, retaining typed rate and auth errors.
fn successful(answer: ApiAnswer, host: &str, command: ReviewGlab) -> Result<Vec<u8>, Failure> {
    if answer.ok() {
        return Ok(answer.body);
    }
    if answer.rate_limited() {
        return Err(Failure::Review(ReviewFailure::GlabRateLimited {
            retry_after_s: answer.rate.retry_after_s,
        }));
    }
    if answer.status == 401 {
        return Err(Failure::Review(ReviewFailure::GlabNotAuthenticated {
            host: host.to_owned(),
        }));
    }
    Err(failure(command, Some(answer.status)))
}

/// Reads `path` on `repo` for `command`, rejecting HTTP and malformed JSON failures.
async fn get(
    config: &Config,
    repo: &Repo,
    path: &str,
    command: ReviewGlab,
) -> Result<Value, Failure> {
    let answer = glab::api(config, &repo.forge.host, "GET", path, &[], None).await?;
    let bytes = successful(answer, &repo.forge.host, command)?;
    serde_json::from_slice(&bytes).map_err(|_| failure(command, None))
}

/// Reads every array page at `path` for `command`; repeated or excessive pages fail.
async fn pages(
    config: &Config,
    repo: &Repo,
    path: &str,
    command: ReviewGlab,
) -> Result<Vec<Value>, Failure> {
    let separator = if path.contains('?') { '&' } else { '?' };
    let mut result = Vec::new();
    let mut previous = Vec::new();
    for page in 1..=MAX_PAGES {
        let path = format!("{path}{separator}per_page={PAGE_SIZE}&page={page}");
        let value = get(config, repo, &path, command).await?;
        let items = value.as_array().ok_or_else(|| failure(command, None))?;
        if !items.is_empty() && *items == previous {
            return Err(failure(command, None));
        }
        result.extend(items.iter().cloned());
        if items.len() < PAGE_SIZE {
            return Ok(result);
        }
        previous = items.clone();
    }
    Err(failure(command, None))
}

/// Reads the host version once daily using `config` and `host`, returning auto-merge support.
async fn auto_merge_capability(config: &Config, host: &str) -> Capability {
    let cache = VERSIONS.get_or_init(Mutex::default);
    if let Some((at, capability)) = lock(cache)
        .get(&(config.glab.clone(), host.to_owned()))
        .copied()
        && at.elapsed() < Duration::from_hours(24)
    {
        return capability;
    }
    let capability = match glab::api(config, host, "GET", "version", &[], None).await {
        Ok(answer) if answer.ok() => serde_json::from_slice::<Value>(&answer.body)
            .ok()
            .and_then(|raw| {
                let mut parts = parse::text(&raw, "version").split('.');
                Some((
                    parts.next()?.parse::<u32>().ok()?,
                    parts.next()?.parse::<u32>().ok()?,
                ))
            })
            .map_or(Capability::Unknown, |version| {
                if version >= (17, 11) {
                    Capability::Supported
                } else {
                    Capability::Unsupported
                }
            }),
        Ok(answer) if matches!(answer.status, 403 | 404) => Capability::Unsupported,
        _ => Capability::Unknown,
    };
    lock(cache).insert(
        (config.glab.clone(), host.to_owned()),
        (Instant::now(), capability),
    );
    capability
}

/// Reads repository metadata for `forge` using `config`; `root` is unused by REST.
///
/// # Errors
///
/// Returns typed HTTP or metadata parse errors.
pub(in crate::review) async fn repo_view(
    config: &Config,
    _root: &Path,
    forge: &ForgeRepo,
) -> Result<Repo, Failure> {
    let answer = glab::api(
        config,
        &forge.host,
        "GET",
        &format!("projects/{}", encode(&forge.path)),
        &[],
        None,
    )
    .await?;
    let bytes = successful(answer, &forge.host, ReviewGlab::Project)?;
    let mut repo = parse::repo(&bytes, forge).ok_or_else(|| failure(ReviewGlab::Project, None))?;
    repo.capabilities.auto_merge_param = auto_merge_capability(config, &forge.host).await;
    let approvals = glab::api(
        config,
        &forge.host,
        "GET",
        &format!("{}/approvals", project_path(&repo)),
        &[],
        None,
    )
    .await?;
    observe(config, &repo, approvals.status, |caps| &mut caps.approvals);
    if !matches!(approvals.status, 403 | 404) {
        successful(approvals, &forge.host, ReviewGlab::Project)?;
    }
    repo.capabilities = capabilities(config, &repo);
    Ok(repo)
}

/// Reads `branch`'s newest matching MR in `repo` using `config` and checkout `dir`.
/// Finished requests must belong to this branch's history; forks are excluded.
///
/// # Errors
///
/// Returns typed endpoint or parse errors.
pub(in crate::review) async fn pr_view(
    config: &Config,
    dir: &Path,
    repo: &Repo,
    branch: &BranchName,
) -> Result<Option<PrSnapshot>, Failure> {
    let path = format!(
        "{}/merge_requests?source_branch={}&state=all&order_by=updated_at&sort=desc",
        project_path(repo),
        encode(branch.as_str())
    );
    let candidates = pages(config, repo, &path, ReviewGlab::MergeRequest).await?;
    for candidate in candidates {
        if parse::text(&candidate, "source_branch") != branch.as_str()
            || candidate.get("source_project_id").and_then(Value::as_u64) != repo.project_id
        {
            continue;
        }
        let number = candidate
            .get("iid")
            .and_then(Value::as_u64)
            .ok_or_else(|| failure(ReviewGlab::MergeRequest, None))?;
        let raw = get(
            config,
            repo,
            &mr_path(repo, number),
            ReviewGlab::MergeRequest,
        )
        .await?;
        let mut snapshot = parse::pull_request(
            &serde_json::to_vec(&raw).map_err(|_| failure(ReviewGlab::MergeRequest, None))?,
        )
        .ok_or_else(|| failure(ReviewGlab::MergeRequest, None))?;
        observe(
            config,
            repo,
            if raw
                .get("detailed_merge_status")
                .and_then(Value::as_str)
                .is_some()
            {
                200
            } else {
                404
            },
            |caps| &mut caps.detailed_merge_status,
        );
        if snapshot.pr.head != *branch {
            continue;
        }
        if matches!(snapshot.state, PrState::Merged { .. } | PrState::Closed)
            && !in_history(dir, branch, snapshot.head).await
        {
            continue;
        }
        let approvals = glab::api(
            config,
            &repo.forge.host,
            "GET",
            &format!("{}/approvals", mr_path(repo, number)),
            &[],
            None,
        )
        .await?;
        observe(config, repo, approvals.status, |caps| &mut caps.approvals);
        if !matches!(approvals.status, 403 | 404) {
            let bytes = successful(approvals, &repo.forge.host, ReviewGlab::MergeRequest)?;
            snapshot.approvals = Some(
                parse::approvals(&bytes).ok_or_else(|| failure(ReviewGlab::MergeRequest, None))?,
            );
            if snapshot.review_decision != Some(ReviewDecision::ChangesRequested) {
                snapshot.review_decision = snapshot.approvals.map(|a| {
                    if a.approved {
                        ReviewDecision::Approved
                    } else {
                        ReviewDecision::ReviewRequired
                    }
                });
            }
        }
        return Ok(Some(snapshot));
    }
    Ok(None)
}

/// Reads all jobs, bridges and external statuses for MR `number` in `repo`.
/// `required` requests pipeline-required jobs; `head` pins the expected snapshot commit.
///
/// # Errors
///
/// Returns typed HTTP or check parse errors; `dir` is unused by REST.
pub(in crate::review) async fn pr_checks(
    config: &Config,
    _dir: &Path,
    repo: &Repo,
    number: u64,
    required: bool,
    head: CommitId,
) -> Result<Vec<Check>, Failure> {
    let raw = get(config, repo, &mr_path(repo, number), ReviewGlab::Pipeline).await?;
    let sha = raw
        .get("sha")
        .and_then(Value::as_str)
        .filter(|sha| sha.parse::<CommitId>().is_ok())
        .ok_or_else(|| failure(ReviewGlab::Pipeline, None))?;
    let actual = sha
        .parse::<CommitId>()
        .map_err(|_| failure(ReviewGlab::Pipeline, None))?;
    if actual != head {
        return Err(Failure::Review(ReviewFailure::HeadMoved {
            expected: head,
            actual,
        }));
    }
    let mut items = Vec::new();
    let pipeline_required = if required {
        let project = get(config, repo, &project_path(repo), ReviewGlab::Project).await?;
        project
            .get("only_allow_merge_if_pipeline_succeeds")
            .and_then(Value::as_bool)
            .ok_or_else(|| failure(ReviewGlab::Project, None))?
    } else {
        true
    };
    let pipeline = raw
        .get("head_pipeline")
        .ok_or_else(|| failure(ReviewGlab::Pipeline, None))?;
    if let Some(pipeline) = (!pipeline.is_null() && pipeline_required).then_some(pipeline) {
        let id = pipeline
            .get("id")
            .and_then(Value::as_u64)
            .ok_or_else(|| failure(ReviewGlab::Pipeline, None))?;
        let pid = pipeline
            .get("project_id")
            .and_then(Value::as_u64)
            .or_else(|| raw.get("source_project_id").and_then(Value::as_u64))
            .or(repo.project_id)
            .ok_or_else(|| failure(ReviewGlab::Pipeline, None))?;
        for kind in ["jobs", "bridges"] {
            items.extend(
                pages(
                    config,
                    repo,
                    &format!("projects/{pid}/pipelines/{id}/{kind}"),
                    ReviewGlab::Pipeline,
                )
                .await?,
            );
        }
    }
    if pipeline_required {
        items.extend(
            pages(
                config,
                repo,
                &format!("{}/repository/commits/{sha}/statuses", project_path(repo)),
                ReviewGlab::Pipeline,
            )
            .await?,
        );
    }
    let mut seen = HashSet::new();
    items
        .iter()
        .filter(|item| {
            item.get("id")
                .and_then(Value::as_u64)
                .is_none_or(|id| seen.insert(id))
        })
        .filter(|item| {
            !required || item.get("allow_failure").and_then(Value::as_bool) != Some(true)
        })
        .map(|item| {
            parse::check(item, required.then_some(true))
                .ok_or_else(|| failure(ReviewGlab::Pipeline, None))
        })
        .collect()
}

/// Reads resolvable discussions in `repo` using `config`, pinned to `snapshot`'s URL and head.
///
/// # Errors
///
/// Returns typed HTTP or malformed discussion failures.
pub(in crate::review) async fn threads(
    config: &Config,
    repo: &Repo,
    snapshot: &PrSnapshot,
) -> Result<Vec<ForgeThread>, Failure> {
    let path = mr_path(repo, snapshot.pr.number);
    let url = &snapshot.pr.url;
    let head = snapshot.head.to_string();
    let discussions = pages(
        config,
        repo,
        &format!("{path}/discussions"),
        ReviewGlab::Discussions,
    )
    .await?;
    if discussions
        .iter()
        .any(|d| d.get("notes").and_then(Value::as_array).is_none())
    {
        return Err(failure(ReviewGlab::Discussions, None));
    }
    Ok(discussions
        .iter()
        .filter_map(|raw| parse::thread(raw, url, &head))
        .collect())
}

/// The newest successful deployment of `head` in `repo`, read page by page
/// and no further than the page holding it, or [`DEPLOYMENT_PAGES`].
///
/// # Errors
///
/// Returns typed HTTP or parse failures.
async fn newest_deployment(
    config: &Config,
    repo: &Repo,
    head: CommitId,
) -> Result<Option<Value>, Failure> {
    let head = head.to_string();
    let command = ReviewGlab::Deployments;
    for page in 1..=DEPLOYMENT_PAGES {
        let path = format!(
            "{}/deployments?order_by=id&sort=desc&status=success&per_page={PAGE_SIZE}&page={page}",
            project_path(repo)
        );
        let value = get(config, repo, &path, command).await?;
        let items = value.as_array().ok_or_else(|| failure(command, None))?;
        let found = items
            .iter()
            .find(|raw| parse::text(raw, "sha") == head && parse::text(raw, "status") == "success");
        if found.is_some() || items.len() < PAGE_SIZE {
            return Ok(found.cloned());
        }
    }
    Ok(None)
}

/// Reads the newest successful deployment at `head` in `repo` using `config`.
/// Returns its environment URL.
///
/// # Errors
///
/// Returns typed HTTP or parse failures.
pub(in crate::review) async fn deployment(
    config: &Config,
    repo: &Repo,
    head: CommitId,
) -> Result<Option<String>, Failure> {
    let found = newest_deployment(config, repo, head).await;
    match &found {
        Ok(_) => observe(config, repo, 200, |caps| &mut caps.deployments),
        Err(Failure::Review(ReviewFailure::GlabFailed {
            status: Some(status),
            ..
        })) if matches!(status, 403 | 404) => {
            observe(
                config,
                repo,
                u16::try_from(*status).unwrap_or_default(),
                |caps| &mut caps.deployments,
            );
            return Ok(None);
        }
        _ => {}
    }
    let Some(found) = found? else {
        return Ok(None);
    };
    let env = found
        .pointer("/environment/id")
        .and_then(Value::as_u64)
        .ok_or_else(|| failure(ReviewGlab::Deployments, None))?;
    let answer = glab::api(
        config,
        &repo.forge.host,
        "GET",
        &format!("{}/environments/{env}", project_path(repo)),
        &[],
        None,
    )
    .await?;
    observe(config, repo, answer.status, |caps| &mut caps.deployments);
    if matches!(answer.status, 403 | 404) {
        return Ok(None);
    }
    let bytes = successful(answer, &repo.forge.host, ReviewGlab::Deployments)?;
    let environment: Value =
        serde_json::from_slice(&bytes).map_err(|_| failure(ReviewGlab::Deployments, None))?;
    if !environment.is_object() || environment.get("external_url").is_none() {
        return Err(failure(ReviewGlab::Deployments, None));
    }
    Ok(environment
        .get("external_url")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())
        .map(str::to_owned))
}

/// Merges MR `number` at `head` in `repo` with `method` using `config`.
/// `admin` and Rebase are refused; `dir` is unused. HTTP 2xx becomes exit 0,
/// refusals retain their HTTP status and JSON body for merge orchestration.
///
/// # Errors
///
/// Returns CLI failures or refuses unsupported merge methods and administrator bypass.
pub(in crate::review) async fn pr_merge(
    config: &Config,
    _dir: &Path,
    repo: &Repo,
    (number, head): (u64, CommitId),
    method: MergeMethod,
    admin: bool,
) -> Result<Ran, Failure> {
    if admin || method == MergeMethod::Rebase || !repo.methods.contains(&method) {
        return Err(Failure::Review(ReviewFailure::MergeRefused {
            reason: MergeRefusal::Policy,
        }));
    }
    let head = head.to_string();
    let auto = if repo.capabilities.auto_merge_param == Capability::Supported {
        "auto_merge"
    } else {
        "merge_when_pipeline_succeeds"
    };
    let squash = if method == MergeMethod::Squash {
        "true"
    } else {
        "false"
    };
    let answer = glab::api(
        config,
        &repo.forge.host,
        "PUT",
        &format!("{}/merge", mr_path(repo, number)),
        &[("sha", &head), ("squash", squash), (auto, "false")],
        None,
    )
    .await?;
    Ok(Ran {
        status: Some(if answer.ok() {
            0
        } else {
            i32::from(answer.status)
        }),
        stdout: answer.body,
        stderr: String::new(),
    })
}

/// Removes every consecutive GitLab draft marker from `title`, returning its ready title.
fn ready_title(title: &str) -> String {
    let mut ready = title;
    loop {
        let lower = ready.to_ascii_lowercase();
        let Some(prefix) = ["draft:", "[draft]", "(draft)"]
            .into_iter()
            .find(|prefix| lower.starts_with(prefix))
        else {
            return ready.to_owned();
        };
        ready = ready.get(prefix.len()..).unwrap_or(ready).trim_start();
    }
}

/// Marks MR `number` in `repo` ready through a title update using `config`.
/// `dir` is unused.
///
/// # Errors
///
/// Returns typed HTTP or title parse errors.
pub(in crate::review) async fn pr_ready(
    config: &Config,
    _dir: &Path,
    repo: &Repo,
    number: u64,
) -> Result<(), Failure> {
    let path = mr_path(repo, number);
    let mr = get(config, repo, &path, ReviewGlab::Ready).await?;
    let title = mr
        .get("title")
        .and_then(Value::as_str)
        .ok_or_else(|| failure(ReviewGlab::Ready, None))?;
    let title = ready_title(title);
    let answer = glab::api(
        config,
        &repo.forge.host,
        "PUT",
        &path,
        &[("title", &title)],
        None,
    )
    .await?;
    successful(answer, &repo.forge.host, ReviewGlab::Ready).map(|_| ())
}

/// Retargets MR `number` in `repo` to `base` using `config`; `dir` is unused.
///
/// # Errors
///
/// Returns typed HTTP failures or rejects an invalid branch name.
pub(in crate::review) async fn pr_edit_base(
    config: &Config,
    _dir: &Path,
    repo: &Repo,
    number: u64,
    base: &str,
) -> Result<(), Failure> {
    BranchName::new(base).map_err(|_| failure(ReviewGlab::Edit, None))?;
    let answer = glab::api(
        config,
        &repo.forge.host,
        "PUT",
        &mr_path(repo, number),
        &[("target_branch", base)],
        None,
    )
    .await?;
    successful(answer, &repo.forge.host, ReviewGlab::Edit).map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use ensemblr_core::forge::{Forge, ForgeCapabilities, ForgeRepo};
    use ensemblr_core::paths::Places;
    use ensemblr_core::review::CommitId;

    use super::deployment;
    use crate::config::Config;
    use crate::review::forge::store::Repo;

    /// GitLab applies draft markers repeatedly but leaves ordinary Draft and WIP titles alone.
    #[test]
    fn ready_titles_remove_only_repeated_gitlab_markers() {
        for (title, ready) in [
            ("Draft: [DRAFT] (draft) Draft: Ready", "Ready"),
            ("Draft notes for X", "Draft notes for X"),
            ("WIP: Ready", "WIP: Ready"),
            ("[wip] Ready", "[wip] Ready"),
            ("Draft:", ""),
        ] {
            assert_eq!(super::ready_title(title), ready);
        }
    }

    /// A `glab` that has one full page of deployments and fails on any page after
    /// it, so reading past the page holding the head's shows.
    const ONE_PAGE_GLAB: &str = r#"#!/bin/sh
for last; do :; done
case "$last" in
*"/deployments?"*"&page=1")
    printf 'HTTP/2.0 200 OK\r\n\r\n'
    cat "$(dirname "$0")/page.json" ;;
*"/environments/5")
    printf 'HTTP/2.0 200 OK\r\n\r\n{"external_url":"https://preview.example.test"}' ;;
*) exit 1 ;;
esac
"#;

    #[tokio::test]
    async fn a_deployment_on_the_first_page_is_found_without_reading_the_history() {
        let dir = tempfile::tempdir().unwrap();
        let glab = dir.path().join("glab");
        fs::write(&glab, ONE_PAGE_GLAB).unwrap();
        fs::set_permissions(&glab, fs::Permissions::from_mode(0o755)).unwrap();
        let head = "1111111111111111111111111111111111111111";
        let page: Vec<_> = (0..100)
            .map(|index| {
                let sha = if index == 3 {
                    head
                } else {
                    "0000000000000000000000000000000000000000"
                };
                serde_json::json!({"sha": sha, "status": "success", "environment": {"id": 5}})
            })
            .collect();
        fs::write(
            dir.path().join("page.json"),
            serde_json::to_vec(&page).unwrap(),
        )
        .unwrap();
        let mut config = Config::new(Places::under(dir.path())).without_file_watching();
        config.glab = glab;
        let repo = Repo {
            forge: ForgeRepo::new(Forge::Gitlab, "gitlab.example.test", "group/project"),
            project_id: Some(42),
            methods: Vec::new(),
            merge_policy: None,
            capabilities: ForgeCapabilities::default(),
        };

        let url = deployment(&config, &repo, head.parse::<CommitId>().unwrap()).await;

        assert_eq!(url, Ok(Some("https://preview.example.test".to_owned())));
    }
}
