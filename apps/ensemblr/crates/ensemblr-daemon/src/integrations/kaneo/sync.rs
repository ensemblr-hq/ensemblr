//! Coalesced refresh with a resumable project/page cursor and atomic pruning.
use super::{
    Arc, Failure, HashMap, KaneoAccountId, Shared, accounts, cache, call, changed, problem,
};
use ensemblr_kaneo::{
    model::{BoardPage, BoardTask, Task},
    spec,
};
use ensemblr_protocol::{IntegrationsNotice, KaneoAccountState, TrackerProblem};
use std::time::Duration;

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
pub(super) struct Progress {
    last: Option<tokio::time::Instant>,
    full_at: Option<tokio::time::Instant>,
    full: bool,
    requested: RefreshRequest,
    tables: Option<cache::Tables>,
    metadata_ready: bool,
    organization: usize,
    organization_stage: OrganizationStage,
    column: usize,
    project: usize,
    page: usize,
    related_page: usize,
    staged: Vec<Task>,
    revisions: HashMap<String, Option<String>>,
    current_revision: Option<String>,
}
/// Refreshes `id` in `shared`, checking the spec on every full sync.
/// # Errors
/// Returns typed failures; a paced pause preserves the cursor and old cache.
pub(super) async fn refresh(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    force: bool,
) -> Result<(), Failure> {
    let lane = Arc::clone(
        crate::state::lock(&shared.integrations.kaneo.syncs)
            .entry(id)
            .or_default(),
    );
    let mut progress = lane.lock().await;
    let full = force
        || progress.requested == RefreshRequest::Full
        || progress
            .full_at
            .is_none_or(|at| at.elapsed() >= Duration::from_secs(300));
    if !full
        && accounts::get(shared, id)?.state == KaneoAccountState::Connected
        && progress
            .last
            .is_some_and(|at| at.elapsed() < Duration::from_secs(30))
        && progress.tables.is_none()
    {
        return Ok(());
    }
    progress.requested = if full {
        RefreshRequest::Full
    } else {
        RefreshRequest::Delta
    };
    let result = run(shared, id, full, &mut progress).await;
    cache::put_source(shared, id, result.as_ref().err().map(problem::code))?;
    if let Err(failure) = &result {
        if !matches!(
            problem::code(failure),
            TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. }
        ) {
            progress.tables = None;
            progress.requested = RefreshRequest::Full;
        }
        failed(shared, id, failure)?;
    }
    changed(shared);
    result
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
        TrackerProblem::SpecRefused => return Ok(()),
        TrackerProblem::ReconnectRequired => KaneoAccountState::ReconnectRequired,
        TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. } => {
            super::super::feed::notice(shared, None, IntegrationsNotice::KaneoSyncPaused);
            return Ok(());
        }
        _ => KaneoAccountState::Unreachable,
    };
    accounts::state(shared, id, health)
}
/// Verifies `id`'s published REST contract in `shared`, emitting actionable refusal details.
/// # Errors
/// Returns transport, malformed-spec or shared `SpecRefused` failures.
pub(super) async fn check_spec(shared: &Arc<Shared>, id: KaneoAccountId) -> Result<(), Failure> {
    let document = call::request(shared, id, "GET", "/openapi", None).await?;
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
/// Completes organization and project metadata requests as `id` in `shared`, advancing `p` and `tables` after each success.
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
            tables.projects.extend(
                call::request::<Vec<ensemblr_kaneo::model::KaneoProject>>(
                    shared,
                    id,
                    "GET",
                    &format!("/project?workspaceId={}", call::segment(&organization.id)),
                    None,
                )
                .await?,
            );
            p.organization_stage = OrganizationStage::Members;
        }
        if p.organization_stage == OrganizationStage::Members {
            let members = call::request::<Vec<ensemblr_kaneo::model::Member>>(
                shared,
                id,
                "GET",
                &format!("/workspace/{}/members", call::segment(&organization.id)),
                None,
            )
            .await?;
            tables
                .organization_users
                .insert(organization.id.clone(), members.clone());
            tables.users.extend(members);
            p.organization_stage = OrganizationStage::Labels;
        }
        let labels = call::request::<Vec<ensemblr_kaneo::model::Label>>(
            shared,
            id,
            "GET",
            &format!("/label/workspace/{}", call::segment(&organization.id)),
            None,
        )
        .await?;
        tables
            .organization_labels
            .insert(organization.id.clone(), labels.clone());
        tables.labels.extend(labels);
        p.organization += 1;
        p.organization_stage = OrganizationStage::Projects;
    }
    while let Some(project) = tables.projects.get(p.column) {
        tables.columns.extend(
            call::request::<Vec<_>>(
                shared,
                id,
                "GET",
                &format!("/column/{}", call::segment(&project.id)),
                None,
            )
            .await?,
        );
        p.column += 1;
    }
    *tables = cache::save_tables(shared, id, tables)?;
    p.revisions
        .retain(|project, _| tables.projects.iter().any(|current| current.id == *project));
    p.metadata_ready = true;
    Ok(())
}
/// Reloads and persists current organization membership for `id` in `shared`.
/// # Errors
/// Returns REST, account lookup or storage failures.
async fn refresh_memberships(shared: &Arc<Shared>, id: KaneoAccountId) -> Result<(), Failure> {
    let organizations: Vec<ensemblr_kaneo::model::Organization> =
        call::request(shared, id, "GET", "/workspace", None).await?;
    let account = accounts::get(shared, id)?;
    accounts::save(
        shared,
        &ensemblr_protocol::KaneoAccountInfo {
            organizations: organizations
                .into_iter()
                .map(|o| ensemblr_protocol::KaneoOrganization {
                    id: o.id,
                    name: o.name,
                    slug: o.slug,
                })
                .collect(),
            ..account
        },
        accounts::kind(shared, id)?,
    )?;
    Ok(())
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
    let tables = cache::Tables {
        issue_labels: cache::tables(shared, id)?.issue_labels,
        ..cache::Tables::default()
    };
    p.tables = Some(tables);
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
    }
    p.requested = RefreshRequest::Delta;
    accounts::state(shared, id, KaneoAccountState::Connected)?;
    Ok(())
}
/// Reads one board page for `project` as `id` in `shared`, advancing `p` only after successful work.
/// # Errors
/// Returns service or storage errors, leaving old project rows intact until the last page.
async fn project_page(
    shared: &Arc<Shared>,
    id: KaneoAccountId,
    project: &ensemblr_kaneo::model::KaneoProject,
    p: &mut Progress,
) -> Result<(), Failure> {
    let page: BoardPage = call::request(
        shared,
        id,
        "GET",
        &format!(
            "/task/tasks/{}?page={}&limit=100&relatedPage={}",
            call::segment(&project.id),
            p.page,
            p.related_page
        ),
        None,
    )
    .await?;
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
    let tasks = page
        .data
        .columns
        .into_iter()
        .flat_map(|c| c.tasks)
        .chain(page.data.planned_tasks)
        .chain(page.data.archived_tasks);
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
    if f64::from(u32::try_from(p.related_page).unwrap_or(u32::MAX))
        < page.pagination.related_total_pages
    {
        p.related_page += 1;
        return Ok(());
    }
    if f64::from(u32::try_from(p.page).unwrap_or(u32::MAX)) >= page.pagination.total_pages {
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
    } else {
        p.page += 1;
        p.related_page = 1;
    }
    Ok(())
}
/// Converts a board `task` without fetching its deferred description.
fn from_board(task: BoardTask) -> Task {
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
