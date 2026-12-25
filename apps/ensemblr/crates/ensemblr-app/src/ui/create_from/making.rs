//! Making the Workspace a New Workspace dialog asked for, and what that does
//! to the dialog (ADR 0263). Create from… and the Issues view's picker share
//! it.

use ensemblr_client::{ClientError, Failure, SourceRequest};
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::review::CommitId;
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use ensemblr_ui::dialog;
use gpui::{AnyWindowHandle, App, Context, Entity, SharedString, Task};

use crate::model::environment::{At, ProjectAt};
use crate::state::app::AppState;
use crate::strings::{create_from as words, failures};

/// Why no Workspace was made.
#[derive(Debug)]
pub(crate) struct NotMade {
    /// The words for the dialog, or for a toast once it is left.
    pub(crate) words: String,
    /// What the daemon wants answered before it makes one.
    pub(crate) asks: Option<ForkQuestion>,
}

/// Another repository's pull request, whose code the user has to agree to
/// run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ForkQuestion {
    /// The request's number.
    pub(crate) number: u64,
    /// `owner/name`, `None` when it can't be named.
    pub(crate) repository: Option<String>,
    /// Its author's login.
    pub(crate) author: String,
    /// The head commit the answer is about.
    pub(crate) commit: CommitId,
}

impl From<String> for NotMade {
    /// A refusal that asks nothing, saying `words`.
    fn from(words: String) -> Self {
        Self { words, asks: None }
    }
}

impl NotMade {
    /// What `error` from a create says and asks.
    fn of(error: &ClientError) -> Self {
        let asks = match error {
            ClientError::Daemon(Failure::ForkAsks {
                number,
                repository,
                author,
                commit,
            }) => Some(ForkQuestion {
                number: *number,
                repository: repository.clone(),
                author: author.clone(),
                commit: *commit,
            }),
            _ => None,
        };
        Self {
            words: failures::of(error),
            asks,
        }
    }
}

/// Clones the repository of `project` to `destination` through `app`, then
/// makes the Workspace `id` there from `source`, as [`make`]; `cloned` tells
/// the view once the clone is done. An issue's account on `destination` is
/// found first, so a Machine that isn't signed in clones nothing. A dialog
/// the user has left gets no Workspace; a clone under way goes on and stays.
pub(crate) fn clone_then_make<V: 'static>(
    app: &Entity<AppState>,
    source: Result<SourceRequest, Box<TrackerIssue>>,
    (project, destination, id): (ProjectId, EnvironmentId, WorkspaceId),
    handle: AnyWindowHandle,
    cloned: impl FnOnce(&mut V) + 'static,
    cx: &mut Context<'_, V>,
) -> Task<Result<Option<WorkspaceId>, NotMade>> {
    let resolved = source
        .as_ref()
        .err()
        .map(|issue| app.update(cx, |app, cx| app.issue_source_on(destination, issue, cx)));
    let app = app.clone();
    let view = cx.entity_id();
    cx.spawn(async move |this, cx| {
        let placed = async {
            let resolved = match resolved {
                Some(asked) => Some(asked.await?),
                None => None,
            };
            if !dialog::working(view) {
                return Ok(None);
            }
            let asked = app.update(cx, |app, cx| app.project_on(project, destination, cx));
            match asked.await {
                Ok(there) => Ok(Some((At::new(destination, there), resolved))),
                Err(error) => {
                    Err(app.read_with(cx, |app, _| app.clone_failed(destination, &error)))
                }
            }
        }
        .await;
        let made = this.update(cx, |this, cx| {
            cloned(this);
            cx.notify();
            if !dialog::working(view) {
                return Task::ready(Ok(None));
            }
            match placed {
                Ok(Some((there, resolved))) => {
                    make(&app, (source, resolved), (there, id), handle, cx)
                }
                Ok(None) => Task::ready(Ok(None)),
                Err(why) => Task::ready(Err(why.into())),
            }
        });
        match made {
            Ok(made) => made.await,
            Err(_) => Ok(None),
        }
    })
}

/// Makes the Workspace `id` in the clone `at` from `source`, a branch's or
/// pull request's, or else an issue, whose account `resolved` already names
/// when the dialog asked: the new Workspace, `None` while another is being
/// made there, or why not.
pub(crate) fn make(
    app: &Entity<AppState>,
    (source, resolved): (
        Result<SourceRequest, Box<TrackerIssue>>,
        Option<SourceRequest>,
    ),
    (at, id): (ProjectAt, WorkspaceId),
    handle: AnyWindowHandle,
    cx: &mut App,
) -> Task<Result<Option<WorkspaceId>, NotMade>> {
    match source {
        Ok(source) => {
            let made = app.update(cx, |app, cx| {
                app.create_picked(at, (id, source), Some(handle), cx)
            });
            cx.spawn(async move |_| made.await.map_err(|error| NotMade::of(&error)))
        }
        Err(issue) => {
            let made = crate::state::trackers::create_issue(
                app,
                &issue,
                (at, Some(id), resolved),
                Some(handle),
                cx,
            );
            cx.spawn(async move |_| made.await.map(Some).map_err(|why| why.words().into()))
        }
    }
}

/// What the dialog showing this view answers its submit once `made` is known:
/// a Workspace closes it. While it waits, why nothing was made goes to
/// `failed`, which shows it in the view or asks its question, and it stays;
/// once the user has left it, the words are handed back to be said in a toast.
pub(crate) fn answer<V: 'static>(
    made: Task<Result<Option<WorkspaceId>, NotMade>>,
    failed: impl FnOnce(&mut V, NotMade, &mut Context<'_, V>) + 'static,
    cx: &mut Context<'_, V>,
) -> Task<Result<bool, SharedString>> {
    let view = cx.entity_id();
    cx.spawn(async move |this, cx| {
        let why = match made.await {
            Ok(Some(_)) => return Ok(true),
            Ok(None) if dialog::working(view) => words::ONE_AT_A_TIME.to_string().into(),
            Ok(None) => return Ok(false),
            Err(why) => why,
        };
        if !dialog::working(view) {
            return Err(why.words.into());
        }
        let _gone = this.update(cx, |this, cx| {
            failed(this, why, cx);
            cx.notify();
        });
        Ok(false)
    })
}
