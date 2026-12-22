//! Making the Workspace a New Workspace dialog asked for, and what that does
//! to the dialog (ADR 0263). Create from… and the Issues view's picker share
//! it.

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_client::SourceRequest;
use ensemblr_core::integrations::TrackerIssue;
use ensemblr_core::{EnvironmentId, ProjectId, WorkspaceId};
use ensemblr_ui::dialog::Opened;
use gpui::{AnyWindowHandle, App, Context, Entity, Task, Window};

use crate::model::environment::{At, ProjectAt};
use crate::state::app::AppState;
use crate::strings::{create_from as words, failures};

/// What a New Workspace dialog knows of the dialog that holds it. Clones
/// share it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Own {
    /// Set as the user dismisses the dialog, which fades out after that with
    /// its view still alive.
    dismissed: Rc<Cell<bool>>,
    /// The dialog, once it is open.
    opened: Rc<Cell<Option<Opened>>>,
}

impl Own {
    /// Marks the dialog dismissed: nothing not yet asked for gets made.
    pub(crate) fn dismiss(&self) {
        self.dismissed.set(true);
    }

    /// Whether the user dismissed the dialog.
    pub(crate) fn dismissed(&self) -> bool {
        self.dismissed.get()
    }

    /// Takes the dialog opened last as this one.
    pub(crate) fn hold_newest(&self) {
        self.opened.set(Some(ensemblr_ui::dialog::newest()));
    }

    /// Closes this dialog of `window` through `cx`, once it is the top one.
    fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(opened) = self.opened.get() {
            opened.close(window, cx);
        }
    }
}

/// Clones the repository of `project` to `destination` through `app`, then
/// makes the Workspace `id` there from `source`, as [`make`]; `cloned` tells
/// the view once the clone is done. An issue's account on `destination` is
/// found first, so a Machine that isn't signed in clones nothing. A dialog
/// `own` says is dismissed gets no Workspace; a clone under way goes on and
/// stays.
pub(crate) fn clone_then_make<V: 'static>(
    app: &Entity<AppState>,
    source: Result<SourceRequest, Box<TrackerIssue>>,
    (project, destination, id): (ProjectId, EnvironmentId, WorkspaceId),
    (handle, own): (AnyWindowHandle, Own),
    cloned: impl FnOnce(&mut V) + 'static,
    cx: &mut Context<'_, V>,
) -> Task<Result<Option<WorkspaceId>, String>> {
    let resolved = source
        .as_ref()
        .err()
        .map(|issue| app.update(cx, |app, cx| app.issue_source_on(destination, issue, cx)));
    let app = app.clone();
    cx.spawn(async move |this, cx| {
        let placed = async {
            let resolved = match resolved {
                Some(asked) => Some(asked.await?),
                None => None,
            };
            if own.dismissed() {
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
            if own.dismissed() {
                return Task::ready(Ok(None));
            }
            match placed {
                Ok(Some((there, resolved))) => {
                    make(&app, (source, resolved), (there, id), handle, cx)
                }
                Ok(None) => Task::ready(Ok(None)),
                Err(why) => Task::ready(Err(why)),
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
/// made there, or the words of why not.
pub(crate) fn make(
    app: &Entity<AppState>,
    (source, resolved): (
        Result<SourceRequest, Box<TrackerIssue>>,
        Option<SourceRequest>,
    ),
    (at, id): (ProjectAt, WorkspaceId),
    handle: AnyWindowHandle,
    cx: &mut App,
) -> Task<Result<Option<WorkspaceId>, String>> {
    match source {
        Ok(source) => {
            let made = app.update(cx, |app, cx| {
                app.create_picked(at, (id, source), Some(handle), cx)
            });
            cx.spawn(async move |_| made.await.map_err(|error| failures::of(&error)))
        }
        Err(issue) => {
            let made = crate::state::trackers::create_issue(
                app,
                &issue,
                (at, Some(id), resolved),
                Some(handle),
                cx,
            );
            cx.spawn(async move |_| made.await.map(Some).map_err(|why| why.words()))
        }
    }
}

/// Waits for `made`. A Workspace closes the dialog `own` holds in `handle`,
/// which stays inert until it can; `failed` hands the view why nothing was
/// made. A dialog the user dismissed gets a failure as a toast.
pub(crate) fn close_on_made<V: 'static>(
    made: Task<Result<Option<WorkspaceId>, String>>,
    (handle, own): (AnyWindowHandle, Own),
    failed: impl FnOnce(&mut V, String, &mut Context<'_, V>) + 'static,
    cx: &mut Context<'_, V>,
) {
    cx.spawn(async move |this, cx| {
        let made = made.await;
        let shown = !own.dismissed() && this.upgrade().is_some();
        let why = match made {
            Ok(Some(_)) if shown => {
                let _closed = handle.update(cx, |_, window, cx| own.close(window, cx));
                return;
            }
            Ok(None) if shown => words::ONE_AT_A_TIME.to_string(),
            Ok(_) => return,
            Err(why) => why,
        };
        if shown {
            let _gone = this.update(cx, |this, cx| {
                failed(this, why, cx);
                cx.notify();
            });
        } else {
            cx.update(|cx| crate::state::toast::error(handle, why, cx));
        }
    })
    .detach();
}
