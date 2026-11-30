//! Opening the files a Task shows, and its directories, in the system's
//! apps (`crate::desktop`). Its dialogs belong to the window the user
//! clicked in, and what went wrong shows in the Main window's notice.

use concierge_core::TaskId;
use ensemblr_lang::Msg;
use gpui::{Context, Window};

use super::{AppState, failed};
use crate::desktop::{self, Action, Parent};
use crate::model::file_menu::TaskPlace;
use crate::model::status::{Connection, Notice, claude_failure_notice, hotkey_notice, notices};
use crate::words::{msg, tr, tr_with};

/// What the notice says when a place the daemon keeps is gone.
const NOT_IN_A_PROJECT: Msg = msg("app-this-task-isnt-in-a-project-any");

impl AppState {
    /// The banners the Main window shows.
    pub(crate) fn notices(&self) -> Vec<Notice> {
        let mut shown = notices(
            &self.connection,
            self.supervisor.as_ref().map(|_| &self.service_start),
            self.claude.as_ref(),
            &self.harnesses,
            &self.tray,
            self.can_return(),
        );
        if self.connection == Connection::Ready {
            shown.extend(self.claude_failure.as_deref().map(claude_failure_notice));
            shown.extend(self.skew_notice());
        }
        if !self.hotkey_notice_hidden {
            shown.extend(hotkey_notice(&self.hotkey));
        }
        shown
    }

    /// Does `action` in the system's apps, its dialogs belonging to
    /// `window`.
    pub(crate) fn open_on_desktop(
        &mut self,
        action: Action,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.perform(action, Parent::of(window), cx);
    }

    /// Opens `place` of `task` in the file manager. The daemon says where
    /// the Scratch and the Project's directory are, and makes them first.
    pub(crate) fn open_task_place(
        &mut self,
        task: TaskId,
        place: TaskPlace,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let project = match place {
            TaskPlace::Folder(path) => {
                return self.perform(Action::OpenDirectory(path), Parent::of(window), cx);
            }
            TaskPlace::Scratch => false,
            TaskPlace::ProjectDirectory => true,
        };
        self.request(
            tr("app-couldnt-open-the-file-manager"),
            move |client| async move { client.task_directories(task).await },
            move |this, directories, cx| {
                let directory = if project {
                    directories.project
                } else {
                    Some(directories.scratch)
                };
                match directory {
                    // No parent: the window's raw handles may name a
                    // surface that closed while the daemon answered.
                    Some(directory) => this.perform(Action::OpenDirectory(directory), None, cx),
                    None => this.report(NOT_IN_A_PROJECT.to_string(), cx),
                }
            },
            |_| {},
            cx,
        );
    }

    /// What the user asked the system's apps to do since the app started.
    #[cfg(test)]
    pub(crate) fn desktop_asked(&self) -> &[Action] {
        &self.desktop_asked
    }

    /// Does `action` off the UI thread, once it is prepared, and reports it
    /// when it fails. Nothing happens when the user cancelled preparing it.
    fn perform(&mut self, action: Action, parent: Option<Parent>, cx: &mut Context<'_, Self>) {
        // Tests read what was asked and leave the system's apps alone.
        #[cfg(test)]
        self.desktop_asked.push(action.clone());
        if cfg!(test) {
            return;
        }
        let failure = failure(&action);
        let prepared = desktop::prepare(action, parent, cx);
        let io = self.io.clone();
        cx.spawn(async move |this, cx| {
            let done = match prepared.await {
                None => return,
                Some(Ok(prepared)) => io.run(desktop::perform(prepared)).await,
                Some(Err(error)) => Some(Err(error)),
            };
            if let Some(Err(error)) = done {
                let _gone = this.update(cx, |this, cx| {
                    this.report(failure_line(failure, &error), cx);
                });
            }
        })
        .detach();
    }
}

/// What the notice says when an action on a file failed: a file that is no
/// longer there says so by its name, with nothing to try again; anything
/// else says what failed, then why.
fn failure_line(failure: &str, error: &desktop::DesktopError) -> String {
    match error {
        desktop::DesktopError::Missing(path) => {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            );
            tr_with("app-file-gone", &[("name", name.into())])
        }
        _ => failed(failure, error),
    }
}

/// What the notice says before why `action` failed.
fn failure(action: &Action) -> &'static str {
    match action {
        Action::Open(_) | Action::OpenWith(_) => tr("app-couldnt-open-the-file"),
        Action::ShowInFolder(_) => tr("app-couldnt-show-the-file-in-its-folder"),
        Action::OpenDirectory(_) => tr("app-couldnt-open-the-file-manager"),
    }
}
