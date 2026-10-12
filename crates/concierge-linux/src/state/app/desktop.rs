//! Opening the files a Task shows, and its directories, in the desktop's
//! apps (`crate::desktop`). The portal's dialogs belong to the window the
//! user clicked in, and what went wrong shows in the Main window's notice.

use ashpd::WindowIdentifier;
use concierge_core::TaskId;
use gpui::{Context, Window};
use raw_window_handle::{
    HasDisplayHandle as _, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};

use super::AppState;
use crate::desktop::{self, Action};
use crate::model::file_menu::TaskPlace;

/// What the notice says when a place the daemon keeps is gone.
const NOT_IN_A_PROJECT: &str = "This Task isn't in a Project any more.";

/// The window a portal dialog belongs to, by its raw handles. They are
/// turned into the portal's name for it only when a dialog needs it.
#[derive(Clone, Copy)]
struct Parent {
    window: RawWindowHandle,
    display: RawDisplayHandle,
}

impl Parent {
    /// `window`'s handles, where GPUI has them.
    fn of(window: &Window) -> Option<Self> {
        Some(Self {
            // GPUI's own `window_handle` names the window, not its surface.
            window: HasWindowHandle::window_handle(window).ok()?.as_raw(),
            display: window.display_handle().ok()?.as_raw(),
        })
    }

    /// The portal's name for the window: its X11 id, or on Wayland a handle
    /// exported through xdg-foreign, which lasts as long as the identifier.
    async fn identify(self) -> Option<WindowIdentifier> {
        WindowIdentifier::from_raw_handle(&self.window, Some(&self.display)).await
    }
}

impl AppState {
    /// Does `action` in the desktop's apps, its dialogs belonging to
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
        let parent = Parent::of(window);
        let project = match place {
            TaskPlace::Folder(path) => {
                return self.perform(Action::OpenDirectory(path), parent, cx);
            }
            TaskPlace::Scratch => false,
            TaskPlace::ProjectDirectory => true,
        };
        self.request(
            "Couldn't open the file manager",
            move |client| async move { client.task_directories(task).await },
            move |this, directories, cx| {
                let directory = if project {
                    directories.project
                } else {
                    Some(directories.scratch)
                };
                match directory {
                    Some(directory) => this.perform(Action::OpenDirectory(directory), parent, cx),
                    None => this.report(NOT_IN_A_PROJECT.to_owned(), cx),
                }
            },
            |_| {},
            cx,
        );
    }

    /// Does `action` off the UI thread, and reports it when it fails.
    fn perform(&mut self, action: Action, parent: Option<Parent>, cx: &mut Context<'_, Self>) {
        let failure = failure(&action);
        let io = self.io.clone();
        cx.spawn(async move |this, cx| {
            let parent = match parent {
                Some(parent) => parent.identify().await,
                None => None,
            };
            if let Some(Err(error)) = io.run(desktop::perform(action, parent)).await {
                let _gone = this.update(cx, |this, cx| {
                    this.report(format!("{failure}: {error}"), cx);
                });
            }
        })
        .detach();
    }
}

/// What the notice says before why `action` failed.
const fn failure(action: &Action) -> &'static str {
    match action {
        Action::Open(_) | Action::OpenWith(_) => "Couldn't open the file",
        Action::ShowInFolder(_) => "Couldn't show the file in its folder",
        Action::OpenDirectory(_) => "Couldn't open the file manager",
    }
}
