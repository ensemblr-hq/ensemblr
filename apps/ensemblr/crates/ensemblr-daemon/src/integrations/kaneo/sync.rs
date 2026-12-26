//! Coalesced refresh with a resumable project/page cursor and atomic pruning.
use super::{Arc, Failure, HashMap, KaneoAccountId, Shared, accounts, cache, call, problem};
use ensemblr_kaneo::{
    Endpoints,
    model::{BoardPage, BoardTask, Task},
    spec,
};
use ensemblr_protocol::{IntegrationsNotice, KaneoAccountInfo, KaneoAccountState, TrackerProblem};
use std::{collections::HashSet, sync::atomic::Ordering, time::Duration};

/// Whether a requested full refresh remains pending across paced retries.
#[derive(Debug, Default, PartialEq, Eq)]
enum RefreshRequest {
    #[default]
    Delta,
    Full,
}

/// The next metadata request within the current organization.
#[derive(Debug, Default, PartialEq, Eq)]
enum OrganizationStage {
    #[default]
    Projects,
    Members,
    Labels,
}

/// The cursor survives a paced pause without exposing a partial project replacement.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    last: Option<tokio::time::Instant>,
    full_at: Option<tokio::time::Instant>,
    full: bool,
    requested: RefreshRequest,
    tables: Option<cache::Tables>,
    metadata_ready: bool,
    organization: usize,
    organization_stage: OrganizationStage,
    column: usize,
    /// Projects whose cached columns a delta keeps.
    known: HashSet<String>,
    /// The `mark` the last successful full sync left, 0 before one.
    synced_as: u64,
    project: usize,
    page: usize,
    related_page: usize,
    staged: Vec<Task>,
    revisions: HashMap<String, Option<String>>,
    current_revision: Option<String>,
}
/// Returns `id`'s pending sync in `shared`. A sync holds it while it runs.
/// Whoever takes two of this lane, `connecting` and a call lane takes them in
/// that order. A sign-out doesn't take this one.
pub(crate) fn lane(shared: &Shared, id: KaneoAccountId) -> Arc<tokio::sync::Mutex<Progress>> {
    Arc::clone(
        crate::state::lock(&shared.integrations.kaneo.syncs)
            .entry(id)
            .or_default(),
    )
}

/// Returns how many full syncs have succeeded in `shared`. A request takes it
/// as it is asked, so that a forced refresh knows a later sync answers it.
pub(crate) fn mark(shared: &Shared) -> u64 {
    shared.integrations.kaneo.full_syncs.load(Ordering::SeqCst)
}

/// Refreshes `id` in `shared`, asked now. `force` asks for a full sync.
/// # Errors
/// Returns typed failures; a paced pause preserves the cursor and old cache.
pub(super) async fn refresh(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
) -> Result<(), Failure> {
    refresh_since(shared, id, force, mark(shared)).await
}

/// Refreshes `id` in `shared` for a request made when the full-sync mark was
/// `asked`, checking the spec on every full sync. A forced refresh is already
/// answered when a full sync has succeeded since then. An account signed out
/// while the request waited for its lane is refused with nothing written. One
/// signed out while the sync runs ends it at its next request, and no write of
/// the sync brings a row of it back.
/// # Errors
/// Returns typed failures, Reconnect required for an account that is gone; a
/// paced pause preserves the cursor and old cache.
pub(super) async fn refresh_since(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
    asked: u64,
) -> Result<(), Failure> {
    let lane = lane(shared, id);
    let mut progress = lane.lock().await;
    accounts::get(shared, id)?;
    if answered(shared, id, force, asked, &progress)? {
        return Ok(());
    }
    let full = force
        || progress.requested == RefreshRequest::Full
        || progress
            .full_at
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(300));
    progress.requested = if full {
        RefreshRequest::Full
    } else {
        RefreshRequest::Delta
    };
    let before = Seen::read(shared, id);
    let result = run(shared, id, full, &mut progress).await;
    cache::put_source(shared, id, result.as_ref().err().map(problem::code))?;
    if let Err(failure) = &result {
        if !problem::paced(problem::code(failure)) {
            progress.tables = None;
            progress.requested = RefreshRequest::Full;
        }
        failed(shared, id, failure)?;
    }
    announce(shared, id, &before);
    result
}
/// Returns whether the refresh of `id` in `shared` needs no requests: a forced
/// one when `progress` holds a full sync newer than `asked`, another when the
/// account was synced within 30 seconds and nothing is pending.
/// # Errors
/// Returns account lookup failures.
fn answered(
    shared: &Shared,
    id: KaneoAccountId,
    force: bool,
    asked: u64,
    progress: &Progress,
) -> Result<bool, Failure> {
    let fresh = if force {
        progress.synced_as > asked
    } else {
        progress.requested == RefreshRequest::Delta
            && progress.tables.is_none()
            && progress
                .full_at
                .is_some_and(|at| at.elapsed() < Duration::from_secs(300))
            && progress
                .last
                .is_some_and(|at| at.elapsed() < Duration::from_secs(30))
    };
    Ok(fresh && accounts::get(shared, id)?.state == KaneoAccountState::Connected)
}

/// An account's record and cache as a sync found them.
#[derive(PartialEq)]
struct Seen {
    record: Option<KaneoAccountInfo>,
    cache: Option<serde_json::Value>,
}

impl Seen {
    /// Reads `id`'s record and cache in `shared`; an unreadable one is `None`.
    fn read(shared: &Shared, id: KaneoAccountId) -> Self {
        Self {
            record: accounts::get(shared, id).ok(),
            // shortcut: the whole cache is read twice per sync; have the writes report what changed if a cache of thousands of issues makes this slow.
            cache: cache::snapshot(shared, id)
                .inspect_err(|error| tracing::warn!(%error, "couldn't read the Kaneo cache"))
                .ok(),
        }
    }
}

/// Tells the app what a sync of `id` in `shared` moved since `before`: the
/// accounts only when this one's record changed, since the app answers that
/// with another refresh, and the issue list only when it or the cache did.
fn announce(shared: &Arc<Shared>, id: KaneoAccountId, before: &Seen) {
    let now = Seen::read(shared, id);
    if now.record != before.record {
        super::super::feed::changed(shared);
    }
    if now != *before {
        super::super::feed::linear_changed(shared, None);
    }
    super::super::trackers::changed(shared);
}
/// Records `failure` for `id` in `shared`, preserving spec-refusal details and paced health.
/// # Errors
/// Returns account storage errors.
fn failed(shared: &Arc<Shared>, id: KaneoAccountId, failure: &Failure) -> Result<(), Failure> {
    if matches!(
        accounts::get(shared, id)?.state,
        KaneoAccountState::SpecRefused { .. }
    ) {
        return Ok(());
    }
    let code = problem::code(failure);
    let health = match code {
        TrackerProblem::SpecRefused
        | TrackerProblem::SyncPaused
        | TrackerProblem::RateLimited { .. } => return Ok(()),
        TrackerProblem::ReconnectRequired => KaneoAccountState::ReconnectRequired,
        _ => KaneoAccountState::Unreachable,
    };
    accounts::state(shared, id, health)
}
/// Verifies `id`'s published REST contract in `shared`, emitting actionable refusal details.
/// # Errors
/// Returns transport, malformed-spec or shared `SpecRefused` failures.
pub(super) async fn check_spec(shared: &Arc<Shared>, id: KaneoAccountId) -> Result<(), Failure> {
    let document = call::for_sync(shared, id, "/openapi").await?;
    match spec::check(&document) {
        Ok(()) => {
            if matches!(
                accounts::get(shared, id)?.state,
                KaneoAccountState::SpecRefused { .. }
            ) {
                accounts::state(shared, id, KaneoAccountState::Connected)?;
            }
            Ok(())
        }
        Err(ensemblr_kaneo::KaneoError::SpecMismatch { missing, floor }) => {
            super::super::feed::notice(
                shared,
                None,
                IntegrationsNotice::KaneoSpecRefused {
                    missing: missing.clone(),
                    floor: floor.into(),
                },
            );
            accounts::state(
                shared,
                id,
                KaneoAccountState::SpecRefused {
                    missing,
                    floor: floor.into(),
                },
            )?;
            Err(problem::shared_failure(TrackerProblem::SpecRefused))
        }
        Err(error) => Err(problem::failure(&error)),
    }
}
/// Advances resumable metadata for `id` in `shared`, keeping successful requests in `p`.
/// # Errors
/// Returns REST failures without replacing the existing complete metadata.
async fn metadata(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    p: &mut Progress,
) -> Result<(), Failure> {
    let mut tables = p.tables.take().ok_or(Failure::Internal)?;
    let result = metadata_steps(shared, id, p, &mut tables).await;
    p.tables = Some(tables);
    result
}
/// Completes the metadata requests as `id` in `shared`, advancing `p` and
/// `tables` after each success. A full sync reads each organization's
/// projects, members and labels and every project's columns; a delta reads the
/// project lists and the columns of projects the cache doesn't have.
/// # Errors
/// Returns REST or storage failures while preserving progress for the next refresh.
async fn metadata_steps(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    p: &mut Progress,
    tables: &mut cache::Tables,
) -> Result<(), Failure> {
    let account = accounts::get(shared, id)?;
    while let Some(organization) = account.organizations.get(p.organization) {
        if p.organization_stage == OrganizationStage::Projects {
            let path = format!("/project?workspaceId={}", call::segment(&organization.id));
            tables.projects.extend(
                call::for_sync::<Vec<ensemblr_kaneo::model::KaneoProject>>(shared, id, &path)
                    .await?,
            );
            p.organization_stage = OrganizationStage::Members;
        }
        if p.full {
            organization_steps(shared, id, &organization.id, p, tables).await?;
        }
        p.organization += 1;
        p.organization_stage = OrganizationStage::Projects;
    }
    while let Some(project) = tables.projects.get(p.column) {
        if !p.known.contains(&project.id) {
            let path = format!("/column/{}", call::segment(&project.id));
            tables
                .columns
                .extend(call::for_sync::<Vec<_>>(shared, id, &path).await?);
        }
        p.column += 1;
    }
    tables.columns.retain(|column| {
        tables
            .projects
            .iter()
            .any(|project| project.id == column.project_id)
    });
    *tables = cache::save_tables(shared, id, tables)?;
    p.revisions
        .retain(|project, _| tables.projects.iter().any(|current| current.id == *project));
    p.metadata_ready = true;
    Ok(())
}
/// Reads `organization`'s members, unless `p` has them, and its labels into
/// `tables`, as `id` in `shared`.
/// # Errors
/// Returns REST failures, keeping the step reached.
async fn organization_steps(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    organization: &str,
    p: &mut Progress,
    tables: &mut cache::Tables,
) -> Result<(), Failure> {
    if p.organization_stage == OrganizationStage::Members {
        let path = format!("/workspace/{}/members", call::segment(organization));
        let members =
            call::for_sync::<Vec<ensemblr_kaneo::model::Member>>(shared, id, &path).await?;
        tables
            .organization_users
            .insert(organization.to_owned(), members.clone());
        tables.users.extend(members);
        p.organization_stage = OrganizationStage::Labels;
    }
    let path = format!("/label/workspace/{}", call::segment(organization));
    let labels = call::for_sync::<Vec<ensemblr_kaneo::model::Label>>(shared, id, &path).await?;
    tables
        .organization_labels
        .insert(organization.to_owned(), labels.clone());
    tables.labels.extend(labels);
    Ok(())
}
/// Reloads and persists current organization membership, and the instance's
/// name, for `id` in `shared`. An unread name keeps the one held.
/// # Errors
/// Returns REST, account lookup or storage failures.
async fn refresh_memberships(shared: &Arc<Shared>, id: KaneoAccountId) -> Result<(), Failure> {
    let organizations: Vec<ensemblr_kaneo::model::Organization> =
        call::for_sync(shared, id, "/workspace").await?;
    let row = accounts::get(shared, id)?;
    let name = super::connect::instance_name(&Endpoints {
        web: row.address,
        api: row.api_address,
    })
    .await;
    let account = accounts::get(shared, id)?;
    accounts::update(
        shared,
        &KaneoAccountInfo {
            organizations: super::connect::organizations(organizations),
            instance_name: name.or_else(|| account.instance_name.clone()),
            ..account
        },
    )
}

/// Revalidates memberships before resuming `p`'s full sync for `id` in `shared`.
/// Discards pending metadata when its organization snapshot changed or it belonged to a delta.
/// # Errors
/// Returns REST, account lookup or storage failures without consuming the pending cursor.
async fn reconcile_full(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    p: &mut Progress,
) -> Result<(), Failure> {
    if p.tables.is_none() {
        return Ok(());
    }
    if !p.full {
        p.tables = None;
        return Ok(());
    }
    let previous = accounts::get(shared, id)?.organizations;
    refresh_memberships(shared, id).await?;
    if accounts::get(shared, id)?.organizations != previous {
        p.tables = None;
    }
    Ok(())
}

/// Readies `p` for `id` in `shared`: reconciles a resumed cycle when `force`,
/// and starts a new cycle when none is pending.
///
/// # Errors
/// Returns service or storage errors.
async fn start(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
    p: &mut Progress,
) -> Result<(), Failure> {
    let mut spec_checked = false;
    if force {
        if matches!(
            accounts::get(shared, id)?.state,
            KaneoAccountState::SpecRefused { .. }
        ) {
            check_spec(shared, id).await?;
            spec_checked = true;
        }
        reconcile_full(shared, id, p).await?;
    }
    if p.tables.is_some() {
        return Ok(());
    }
    p.full = force;
    if force {
        if !spec_checked {
            check_spec(shared, id).await?;
        }
        refresh_memberships(shared, id).await?;
    }
    seed(p, cache::tables(shared, id)?);
    p.metadata_ready = false;
    p.organization = 0;
    p.organization_stage = OrganizationStage::Projects;
    p.column = 0;
    p.project = 0;
    p.page = 1;
    p.related_page = 1;
    p.staged.clear();
    p.current_revision = None;
    Ok(())
}

/// Starts `p`'s cycle from `cached`: a full sync keeps only the issue labels,
/// a delta everything but the project list, which it reads again.
fn seed(p: &mut Progress, cached: cache::Tables) {
    let (tables, known) = if p.full {
        let tables = cache::Tables {
            issue_labels: cached.issue_labels,
            ..cache::Tables::default()
        };
        (tables, HashSet::new())
    } else {
        let known = cached.projects.iter().map(|p| p.id.clone()).collect();
        let tables = cache::Tables {
            projects: Vec::new(),
            ..cached
        };
        (tables, known)
    };
    p.tables = Some(tables);
    p.known = known;
}

/// Advances `p` for `id` in `shared`, checking the full contract when `force` is true; returns completion.
/// # Errors
/// Returns service or storage errors, preserving pending page data for retry.
async fn run(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
    p: &mut Progress,
) -> Result<(), Failure> {
    start(shared, id, force, p).await?;
    if !p.metadata_ready {
        metadata(shared, id, p).await?;
    }
    let tables = p.tables.clone().ok_or(Failure::Internal)?;
    while let Some(project) = tables.projects.get(p.project) {
        project_page(shared, id, project, p).await?;
    }
    cache::save_tables(shared, id, p.tables.as_ref().ok_or(Failure::Internal)?)?;
    p.tables = None;
    p.last = Some(tokio::time::Instant::now());
    if p.full {
        p.full_at = p.last;
        p.synced_as = shared
            .integrations
            .kaneo
            .full_syncs
            .fetch_add(1, Ordering::SeqCst)
            + 1;
    }
    p.requested = RefreshRequest::Delta;
    accounts::state(shared, id, KaneoAccountState::Connected)?;
    Ok(())
}
/// Reads one board page for `project` as `id` in `shared`, advancing `p` only
/// after successful work. A page without a task ends the project whatever page
/// count it names, so that no answer can make a sync endless.
/// # Errors
/// Returns service or storage errors, leaving old project rows intact until the last page.
async fn project_page(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    project: &ensemblr_kaneo::model::KaneoProject,
    p: &mut Progress,
) -> Result<(), Failure> {
    let path = format!(
        "/task/tasks/{}?page={}&limit=100&relatedPage={}",
        call::segment(&project.id),
        p.page,
        p.related_page
    );
    let page: BoardPage = call::for_sync(shared, id, &path).await?;
    if p.page == 1
        && p.related_page == 1
        && !p.full
        && page.pagination.revision.is_some()
        && p.revisions.get(&project.id) == Some(&page.pagination.revision)
    {
        p.project += 1;
        return Ok(());
    }
    p.current_revision = page.pagination.revision;
    let tasks: Vec<BoardTask> = page
        .data
        .columns
        .into_iter()
        .flat_map(|c| c.tasks)
        .chain(page.data.planned_tasks)
        .chain(page.data.archived_tasks)
        .collect();
    let empty = tasks.is_empty();
    stage(project, tasks, p)?;
    if !empty && below(p.related_page, page.pagination.related_total_pages) {
        p.related_page += 1;
    } else if !empty && below(p.page, page.pagination.total_pages) {
        p.page += 1;
        p.related_page = 1;
    } else {
        finish_project(shared, id, project, p)?;
    }
    Ok(())
}
/// Returns whether `page` comes before the last of `total` pages.
fn below(page: usize, total: f64) -> bool {
    f64::from(u32::try_from(page).unwrap_or(u32::MAX)) < total
}
/// Adds `tasks` of `project` and their labels to `p`'s staged rows; a task
/// staged by an earlier page keeps its row and gains the labels.
/// # Errors
/// Returns Internal without the cycle's tables.
fn stage(
    project: &ensemblr_kaneo::model::KaneoProject,
    tasks: Vec<BoardTask>,
    p: &mut Progress,
) -> Result<(), Failure> {
    for task in tasks {
        let already_staged = p.staged.iter().any(|t| t.id == task.id);
        let labels: Vec<_> = task
            .labels
            .iter()
            .map(|label| ensemblr_kaneo::model::Label {
                id: label.id.clone(),
                name: label.name.clone(),
                color: label.color.clone(),
                created_at: String::new(),
                updated_at: String::new(),
                deletion_started_at: None,
                task_id: Some(task.id.clone()),
                workspace_id: Some(project.workspace_id.clone()),
            })
            .collect();
        let issue_labels = &mut p.tables.as_mut().ok_or(Failure::Internal)?.issue_labels;
        if already_staged {
            let known = issue_labels.entry(task.id.clone()).or_default();
            for label in labels {
                if !known.iter().any(|l| l.id == label.id) {
                    known.push(label);
                }
            }
        } else {
            issue_labels.insert(task.id.clone(), labels);
            p.staged.push(from_board(task));
        }
    }
    Ok(())
}
/// Replaces `project`'s cached rows of `id` in `shared` with the ones `p`
/// staged, and moves `p` to the next project.
/// # Errors
/// Returns storage errors, keeping the staged rows.
fn finish_project(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    project: &ensemblr_kaneo::model::KaneoProject,
    p: &mut Progress,
) -> Result<(), Failure> {
    let tables = cache::replace(
        shared,
        id,
        &project.id,
        &p.staged,
        p.tables.as_ref().ok_or(Failure::Internal)?,
    )?;
    p.tables = Some(tables);
    p.revisions
        .insert(project.id.clone(), p.current_revision.clone());
    p.staged.clear();
    p.project += 1;
    p.page = 1;
    p.related_page = 1;
    Ok(())
}
/// Converts a board `task` without fetching its deferred description.
pub(super) fn from_board(task: BoardTask) -> Task {
    Task {
        id: task.id,
        project_id: task.project_id,
        position: task.position,
        number: task.number,
        user_id: task.user_id,
        title: task.title,
        description: task.description,
        description_deferred: task.description_deferred,
        status: task.status,
        priority: task.priority,
        start_date: task.start_date,
        due_date: task.due_date,
        recurrence: Some(task.recurrence),
        created_at: task.created_at,
        custom_fields: None,
    }
}

/// Sets `id`'s completed full-sync age in `shared` for the cross-tracker boundary assertions.
#[cfg(test)]
pub(crate) async fn set_age(shared: &Shared, id: KaneoAccountId, age: Duration) {
    let lane = Arc::clone(
        crate::state::lock(&shared.integrations.kaneo.syncs)
            .get(&id)
            .unwrap(),
    );
    let mut progress = lane.lock().await;
    progress.full_at = tokio::time::Instant::now().checked_sub(age);
    progress.last = progress.full_at;
}
