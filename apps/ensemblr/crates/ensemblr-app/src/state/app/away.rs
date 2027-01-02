//! Closing the open Workspace when the Machine it is on goes away (PS-527).
//!
//! The sidebar and the Board drop a Machine's Workspaces as soon as its
//! connection does. The open one waits a little: a short network drop or a
//! daemon that restarts would close it for nothing.

use std::time::Duration;

use ensemblr_core::EnvironmentId;
use ensemblr_host::awake::SLEEP;
use gpui::Context;

use super::AppState;

/// How long the open Workspace waits for its Machine to come back. The
/// connection ends about 4 seconds after this computer wakes, and the network
/// can need longer than 10 more to return (ADR 0334).
const AWAY_WAIT: Duration = Duration::from_secs(30);

impl AppState {
    /// Starts the wait that closes the open Workspace once its Environment is
    /// away, and ends it once the Environment is back or another's Workspace
    /// is open. This computer's own Workspaces never wait: they stay while its
    /// daemon restarts. `cx` runs the wait.
    ///
    /// # Remarks
    ///
    /// The timer stands still while this computer sleeps, so a wait it slept
    /// during starts over: otherwise short waits between sleeps add up and
    /// close a Workspace the network never had the time to bring back.
    pub(in crate::state) fn watch_away(&mut self, cx: &mut Context<'_, Self>) {
        let away = self.selected.map(|open| open.env).filter(|env| {
            *env != self.environments.own_key()
                && self
                    .environments
                    .get(*env)
                    .is_some_and(|conn| !conn.is_ready())
        });
        if away == self.away.as_ref().map(|(env, _)| *env) {
            return;
        }
        let slept = ensemblr_host::awake::slept;
        #[cfg(test)]
        let slept = self.slept.unwrap_or(slept);
        self.away = away.map(|env| {
            let wait = cx.spawn(async move |this, cx| {
                loop {
                    let since = slept();
                    cx.background_executor().timer(AWAY_WAIT).await;
                    if slept().saturating_sub(since) < SLEEP {
                        break;
                    }
                }
                let _gone = this.update(cx, |app, cx| app.close_away(env, cx));
            });
            (env, wait)
        });
    }

    /// Closes the open Workspace when it is on `env`, which stayed away. The
    /// view stays, so the Workspace view shows the welcome screen. Its chat
    /// tabs and unsent messages are kept for when it opens again. Notifies
    /// through `cx`.
    fn close_away(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        self.away = None;
        if let Some(open) = self.selected.take_if(|open| open.env == env) {
            self.selected_model = None;
            self.close(open.id, cx);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use ensemblr_client::{ClientError, WorkspacesEvent};
    use ensemblr_core::{Lifecycle, WorkspaceId};
    use gpui::{AppContext as _, Entity, TestAppContext};

    use super::*;
    use crate::model::settings::Route;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::model::{Connection, View};
    use crate::state::app::Feed;
    use crate::state::environments::Slot;

    /// `Studio`, the other Machine of [`AppState::two_environments`].
    const STUDIO: Slot = Slot::Other(0);

    /// The Workspace on `Studio` the tests open.
    fn theirs() -> WorkspaceId {
        workspace_id(101)
    }

    /// Everything `Studio` holds, as it says it when it is back.
    fn back() -> Feed {
        Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(101, "r")],
            workspaces: vec![workspace(101, 101, "theirs")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        })
    }

    /// Two connected Machines, with `open` open.
    fn opened(open: WorkspaceId, cx: &mut TestAppContext) -> Entity<AppState> {
        let app = cx.new(|_| AppState::two_environments());
        app.update(cx, |app, cx| app.select(open, cx));
        app
    }

    /// Hands `app` what `slot`'s pump would say.
    fn feed(app: &Entity<AppState>, slot: Slot, feed: Feed, cx: &mut TestAppContext) {
        app.update(cx, |app, cx| app.receive_from(slot, feed, cx));
    }

    /// Lets `seconds` go by.
    fn pass(seconds: u64, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_secs(seconds));
        cx.run_until_parked();
    }

    /// The open Workspace and the view `app` shows.
    fn shown(app: &Entity<AppState>, cx: &TestAppContext) -> (Option<WorkspaceId>, View) {
        app.read_with(cx, |app, _| (app.selected(), app.view()))
    }

    #[gpui::test]
    fn a_workspace_closes_thirty_seconds_after_its_machine_left(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);

        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        app.read_with(cx, |app, _| {
            assert!(
                app.store().workspace(theirs()).is_none(),
                "the sidebar and the Board drop it at once"
            );
        });
        pass(29, cx);
        feed(&app, STUDIO, Feed::Failed(ClientError::Disconnected), cx);
        assert_eq!(shown(&app, cx), (Some(theirs()), View::Workspace));

        pass(1, cx);
        assert_eq!(
            shown(&app, cx),
            (None, View::Workspace),
            "the welcome screen shows"
        );
    }

    /// How long the test below says this computer slept, in seconds.
    static SLEPT: AtomicU64 = AtomicU64::new(0);

    /// The reading of [`SLEPT`], in place of the computer's own.
    fn slept() -> Duration {
        Duration::from_secs(SLEPT.load(Ordering::SeqCst))
    }

    #[gpui::test]
    fn a_sleep_during_the_wait_starts_the_thirty_seconds_over(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);
        app.update(cx, |app, _| app.slept = Some(slept));

        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        pass(29, cx);
        SLEPT.fetch_add(600, Ordering::SeqCst);
        pass(1, cx);
        pass(29, cx);
        assert_eq!(shown(&app, cx), (Some(theirs()), View::Workspace));

        pass(1, cx);
        assert_eq!(shown(&app, cx), (None, View::Workspace));
    }

    #[gpui::test]
    fn a_workspace_closes_though_another_machine_has_an_archived_copy(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);
        let mut copy = workspace(101, 1, "theirs");
        copy.lifecycle = Lifecycle::Archived;
        feed(
            &app,
            Slot::Own,
            Feed::Event(WorkspacesEvent::WorkspaceChanged(copy)),
            cx,
        );
        assert_eq!(shown(&app, cx).0, Some(theirs()));

        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        pass(30, cx);

        assert_eq!(shown(&app, cx), (None, View::Workspace));
    }

    #[gpui::test]
    fn a_workspace_stays_open_when_its_machine_is_back_in_time(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);

        for _ in 0..3 {
            feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
            pass(29, cx);
            feed(&app, STUDIO, back(), cx);
        }
        pass(60, cx);

        assert_eq!(shown(&app, cx), (Some(theirs()), View::Workspace));
    }

    #[gpui::test]
    fn another_view_stays_and_the_workspace_view_then_shows_the_welcome_screen(
        cx: &mut TestAppContext,
    ) {
        for view in [
            View::Board,
            View::History,
            View::Issues,
            View::Settings(Route::default()),
        ] {
            let app = opened(theirs(), cx);
            app.update(cx, |app, cx| app.show(view, cx));

            feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
            pass(30, cx);
            assert_eq!(shown(&app, cx), (None, view));

            app.update(cx, |app, cx| app.show(View::Workspace, cx));
            assert_eq!(shown(&app, cx), (None, View::Workspace));
        }
    }

    #[gpui::test]
    fn a_workspace_on_a_machine_that_is_still_there_stays_open(cx: &mut TestAppContext) {
        let app = opened(workspace_id(1), cx);

        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        pass(60, cx);
        assert_eq!(shown(&app, cx).0, Some(workspace_id(1)));

        feed(&app, STUDIO, back(), cx);
        app.update(cx, |app, cx| app.select(theirs(), cx));
        feed(
            &app,
            Slot::Own,
            Feed::Event(WorkspacesEvent::Disconnected),
            cx,
        );
        pass(60, cx);
        assert_eq!(
            shown(&app, cx).0,
            Some(theirs()),
            "on the other Machine, while this one's daemon is down"
        );
    }

    #[gpui::test]
    fn this_computers_workspace_waits_for_its_daemon_however_long(cx: &mut TestAppContext) {
        let app = opened(workspace_id(1), cx);

        feed(
            &app,
            Slot::Own,
            Feed::Event(WorkspacesEvent::Disconnected),
            cx,
        );
        pass(60, cx);

        assert_eq!(shown(&app, cx).0, Some(workspace_id(1)));
    }

    #[gpui::test]
    fn a_workspace_opened_during_the_wait_is_left_alone(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);

        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        pass(5, cx);
        app.update(cx, |app, cx| app.select(workspace_id(1), cx));
        pass(60, cx);

        assert_eq!(shown(&app, cx).0, Some(workspace_id(1)));
    }

    #[gpui::test]
    fn a_machine_that_returns_lists_its_workspaces_and_they_open_again(cx: &mut TestAppContext) {
        let app = opened(theirs(), cx);
        feed(&app, STUDIO, Feed::Event(WorkspacesEvent::Disconnected), cx);
        pass(3600, cx);

        feed(&app, STUDIO, back(), cx);
        app.read_with(cx, |app, _| {
            assert_eq!(app.environments.others[0].connection, Connection::Ready);
            assert!(app.store().live().any(|held| held.id == theirs()));
        });
        assert_eq!(shown(&app, cx).0, None, "it doesn't open by itself");

        app.update(cx, |app, cx| app.select(theirs(), cx));
        pass(60, cx);
        assert_eq!(shown(&app, cx), (Some(theirs()), View::Workspace));
    }
}
