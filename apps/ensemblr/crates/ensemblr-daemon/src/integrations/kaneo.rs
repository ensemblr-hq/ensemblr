//! Kaneo accounts and the second implementation of the frozen tracker seam.
pub(crate) mod accounts;
mod assets;
mod cache;
pub(crate) mod call;
mod close_out;
mod closing;
mod comments;
pub(crate) mod connect;
pub(crate) mod control;
mod directive;
mod implementation;
mod port;
mod problem;
mod reads;
mod ready;
mod relations;
mod relay;
mod sign_in;
pub(crate) mod sync;
pub(super) mod tokens;
use crate::shared::Shared;
use ensemblr_core::integrations::{KaneoAccountId, KaneoNamed};
use ensemblr_protocol::{Failure, IntegrationsRequest, Response};
pub(crate) use implementation::{Implementation, claim_problems, repository_claims};
pub(super) use ready::carries_marker;
use std::{collections::HashMap, sync::Arc};

/// Local-only identities, metadata and issue cache; appended after schema 24.
pub(crate) const MIGRATION: &str = "
CREATE TABLE kaneo_accounts (id TEXT PRIMARY KEY, address TEXT NOT NULL, user_id TEXT NOT NULL, info TEXT NOT NULL, kind TEXT NOT NULL, UNIQUE(address, user_id)) STRICT;
CREATE TABLE kaneo_metadata (account TEXT PRIMARY KEY REFERENCES kaneo_accounts(id) ON DELETE CASCADE, data TEXT NOT NULL) STRICT;
CREATE TABLE kaneo_issues (account TEXT NOT NULL REFERENCES kaneo_accounts(id) ON DELETE CASCADE, id TEXT NOT NULL, project TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY(account,id)) STRICT;
";
/// Runtime serialization and request budgets, never persisted credentials.
#[derive(Debug, Default)]
pub(crate) struct Kaneo {
    lanes: std::sync::Mutex<
        HashMap<KaneoAccountId, Arc<tokio::sync::Mutex<ensemblr_kaneo::pacing::Pacer>>>,
    >,
    #[cfg(test)]
    callback_ports: std::sync::Mutex<Option<Vec<u16>>>,
    sign_ins: std::sync::Mutex<HashMap<ensemblr_core::integrations::SignInId, sign_in::Attempt>>,
    callbacks: super::trackers::relay::Callbacks,
    /// One install or sign-out at a time. Taken after a sync lane and before
    /// a call lane.
    pub(crate) connecting: tokio::sync::Mutex<()>,
    said: std::sync::Mutex<std::collections::HashSet<(ensemblr_core::ProjectId, String)>>,
    narrowed: std::sync::Mutex<HashMap<KaneoAccountId, ensemblr_protocol::TrackerProblem>>,
    syncs: std::sync::Mutex<HashMap<KaneoAccountId, Arc<tokio::sync::Mutex<sync::Progress>>>>,
    /// Successful full syncs so far, across accounts; see [`sync::mark`].
    full_syncs: std::sync::atomic::AtomicU64,
}
/// Dispatches Kaneo `request` using `shared`, returning its integration response.
/// # Errors
/// Returns typed connection, keyring or unsupported-operation failures.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: IntegrationsRequest,
) -> Result<Response, Failure> {
    match request {
        IntegrationsRequest::ResolveKaneoLink { account, link } => {
            let issue = control::resolve_link(shared, account, &link).await?;
            Ok(Response::Integrations(
                ensemblr_protocol::IntegrationsResponse::KaneoIssueResolved { issue },
            ))
        }
        IntegrationsRequest::KaneoConnect {
            address,
            api_address,
            key,
            kind,
            expires_at,
        } => {
            connect::connect(
                shared,
                &address,
                api_address.as_deref(),
                key,
                kind,
                expires_at,
            )
            .await
        }
        IntegrationsRequest::KaneoSignOut { account } => {
            let _guard = shared.integrations.kaneo.connecting.lock().await;
            let lane = call::lane(shared, account);
            let _account_guard = lane.lock().await;
            let turn = shared.fleet.items.lock().await;
            let change =
                accounts::get(shared, account)
                    .ok()
                    .map(|held| crate::fleet::items::Change {
                        key: connect::item(&held),
                        me: crate::fleet::items::me(shared),
                        deleted: true,
                        existing: true,
                        fresh: 0,
                    });
            shared
                .integrations
                .keyring
                .delete_prefix_and_commit(&crate::fleet::items::kaneo_family(account), || {
                    accounts::delete(shared, account, |sql| {
                        change
                            .iter()
                            .try_for_each(|change| change.record(sql, None))
                    })
                })
                .await?;
            drop(turn);
            crate::fleet::share_soon(shared);
            changed(shared);
            Ok(super::feed::overview(shared))
        }
        IntegrationsRequest::KaneoSignIn {
            address,
            api_address,
            relay: None,
        } => sign_in::start(shared, &address, api_address.as_deref()).await,
        IntegrationsRequest::KaneoSignIn {
            address,
            api_address,
            relay: Some(relay),
        } => sign_in::start_relayed(shared, relay, &address, api_address.as_deref()).await,
        IntegrationsRequest::AwaitKaneoSignIn { attempt } => sign_in::wait(shared, attempt).await,
        IntegrationsRequest::CancelKaneoSignIn { attempt } => sign_in::cancel(shared, attempt),
        request => relay::handle(shared, request).await,
    }
}
/// Publishes account and cache changes from `shared` to subscribers.
fn changed(shared: &Arc<Shared>) {
    super::feed::changed(shared);
    super::feed::linear_changed(shared, None);
    super::trackers::changed(shared);
}

#[cfg(test)]
pub(crate) mod tests;

/// Applies the user's `patch` to `issue` as `account` through `shared`, returning refreshed detail.
/// # Errors
/// Returns REST, validation or account failures.
pub(crate) async fn update_user(
    shared: &Arc<Shared>,
    account: KaneoAccountId,
    issue: &str,
    patch: &ensemblr_protocol::IssuePatch,
) -> Result<Response, Failure> {
    let change = crate::control::ops::workspace::trackers::Change {
        title: patch.title.clone(),
        description: patch.description.clone(),
        state_id: patch.state.clone(),
        priority: patch.priority,
        assignee_id: patch.assignee.as_ref().map(|a| match a {
            ensemblr_protocol::Assignee::Nobody => String::new(),
            ensemblr_protocol::Assignee::User { id } => id.clone(),
        }),
        parent_id: None,
        duplicate_of: None,
    };
    port::update(shared, account, issue, &change).await?;
    let detail = reads::detail(shared, account, issue, super::tracker::ReadDepth::Detail).await?;
    Ok(Response::Integrations(
        ensemblr_protocol::IntegrationsResponse::Issue {
            detail: Box::new(detail.wire.ok_or(Failure::Internal)?),
        },
    ))
}

/// Returns cached Kaneo rows from `shared`, excluding archived tasks and actual final columns.
pub(crate) fn backlog(shared: &Shared) -> Vec<ensemblr_core::integrations::TrackerIssue> {
    accounts::all(shared)
        .into_iter()
        .flat_map(|account| {
            let result = (|| {
                let (tables, tasks) = reads::reachable(shared, &account)?;
                tasks
                    .iter()
                    .filter(|task| {
                        task.status != "archived"
                            && !tables.columns.iter().any(|column| {
                                column.project_id == task.project_id
                                    && (column.id == task.status || column.slug == task.status)
                                    && column.is_final
                            })
                    })
                    .map(|task| reads::row(&account, &tables, task))
                    .collect::<Result<Vec<_>, Failure>>()
            })();
            match result {
                Ok(rows) => rows,
                Err(error) => {
                    tracing::warn!(%error, "couldn't read Kaneo Backlog");
                    Vec::new()
                }
            }
        })
        .collect()
}

/// Returns whether repository `project`'s Issue links `claims` take Kaneo `id`/`key` in `shared`.
/// An empty list takes every reachable project; a key must identify one project, else it is said once.
pub(crate) fn claimed(
    shared: &Shared,
    project: ensemblr_core::ProjectId,
    claims: &[ensemblr_core::integrations::IssueLink],
    id: &str,
    key: &str,
) -> bool {
    claims.is_empty()
        || claims
            .iter()
            .filter(|claim| claim.names_container(id, key))
            .any(|claim| {
                if claim.id == id {
                    return true;
                }
                match claim.kaneo_project(ids_and_keys(&projects(shared, |_| true))) {
                    KaneoNamed::One(named) => named == id,
                    KaneoNamed::Several => {
                        say_ambiguous(shared, project, &claim.id);
                        false
                    }
                    KaneoNamed::Nothing => false,
                }
            })
}
/// Says to `shared`'s apps, once per run, that `key` in repository `project`'s Issue links names several Kaneo projects.
fn say_ambiguous(shared: &Shared, project: ensemblr_core::ProjectId, key: &str) {
    let first = crate::state::lock(&shared.integrations.kaneo.said)
        .insert((project, format!("kaneo:{key}")));
    if first {
        super::feed::notice(
            shared,
            None,
            ensemblr_protocol::IntegrationsNotice::KaneoProjectKeyAmbiguous {
                project,
                key: key.to_owned(),
            },
        );
    }
}
/// Returns the Kaneo projects cached in `shared` for the accounts `which` keeps.
fn projects(
    shared: &Shared,
    which: impl Fn(&ensemblr_protocol::KaneoAccountInfo) -> bool,
) -> Vec<ensemblr_kaneo::model::KaneoProject> {
    accounts::all(shared)
        .into_iter()
        .filter(which)
        .filter_map(|account| match cache::tables(shared, account.id) {
            Ok(tables) => Some(tables.projects),
            Err(error) => {
                tracing::warn!(%error, "couldn't read Kaneo project claims");
                None
            }
        })
        .flatten()
        .collect()
}
/// Returns the id and the key of each of `projects`, as an Issue link names one.
fn ids_and_keys(
    projects: &[ensemblr_kaneo::model::KaneoProject],
) -> impl Iterator<Item = (&str, &str)> {
    projects
        .iter()
        .map(|project| (project.id.as_str(), project.slug.as_str()))
}

/// How long a sync answers for what an account has, in ms, as Linear's tables do.
const LATELY_MS: i64 = 5 * 60 * 1000;

/// Whether account `id` last synced without a failure, and no longer ago than [`LATELY_MS`], so that
/// its cache in `shared` says all there is.
pub(super) fn synced_lately(shared: &Shared, id: KaneoAccountId) -> bool {
    matches!(
        cache::source(shared, id),
        Ok((Some(at), None, _)) if super::trackers::now_ms() - at < LATELY_MS
    )
}

/// Returns every project the accounts in `shared` have cached, each with its organization, or its
/// account's name when that is unknown.
pub(super) fn offered(shared: &Shared) -> super::links::view::Offered {
    let mut choices = Vec::new();
    for account in accounts::all(shared) {
        let tables = match cache::tables(shared, account.id) {
            Ok(tables) => tables,
            Err(error) => {
                tracing::warn!(%error, "couldn't read a Kaneo account's projects");
                continue;
            }
        };
        choices.extend(tables.projects.into_iter().map(|project| {
            let organization = account
                .organizations
                .iter()
                .find(|organization| organization.id == project.workspace_id)
                .map_or_else(|| account.label(), |organization| organization.name.clone());
            ensemblr_protocol::LinkChoice {
                link: ensemblr_core::integrations::IssueLink {
                    kind: ensemblr_core::integrations::LinkKind::Container,
                    id: project.id,
                    name: project.name,
                    teams: Vec::new(),
                },
                key: project.slug,
                organization,
                linked: false,
            }
        }));
    }
    super::links::view::Offered {
        choices,
        ..Default::default()
    }
}
