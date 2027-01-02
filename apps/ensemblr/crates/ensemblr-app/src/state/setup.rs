//! The setup checks in the app (phase 15, Builder B): [`Setup`] subscribes
//! once the app is connected, and asks for a recheck on the wizard's step
//! entry, on Check again, and when the window comes back while the wizard
//! or Diagnostics shows (the user ran a fix in a terminal). Never on a
//! timer (ADR 0108), but one: git's check, every few seconds, while the
//! wizard's GitHub step or Diagnostics shows and git isn't passing, since
//! its Install is a window of macOS's own that ends without a word
//! (phase 20 §C).
//!
//! It also starts and stops an Install or a Sign-in on the daemon, and
//! keeps which runs show their output.
//!
//! The wizard and Diagnostics (Builder C) read [`Setup::report`] and call
//! [`Setup::recheck`]; they know when they show, so they recheck on step
//! entry and on the window's activation.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use ensemblr_client::settings::Followed;
use ensemblr_client::{ClientError, StartTerminal};
use ensemblr_core::WorkspaceId;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::setup::{CheckId, CheckState, FixKind, Program, SetupReport, Way};
use ensemblr_core::terminal::TerminalId;
use gpui::{AnyWindowHandle, App, AsyncApp, Context, Entity, Subscription, Task, WeakEntity};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::Connection;
use crate::model::dock::Shown;
use crate::model::setup::{
    GIT_POLL, RECHECK_LIMIT, TERMINAL_LOOKS, TERMINAL_POLL, git_poll_wanted, terminal_ended,
};
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::retry::{RETRY_FIRST, retried};
use crate::state::{dock, toast};
use crate::strings::setup as words;

/// A recheck the app asked for and the daemon hasn't answered yet.
#[derive(Debug, Clone, Copy)]
struct Asked {
    /// When it was asked.
    at: Instant,
    /// When the check last finished, as the report said at the click: the
    /// recheck is answered once the check finishes again.
    baseline: Option<u64>,
    /// Which ask noted it, so its timer and its failure forget only its own.
    token: u64,
}

/// The setup report as the daemon last said.
pub(crate) struct Setup {
    app: Entity<AppState>,
    io: Option<Io>,
    report: Option<SetupReport>,
    /// The subscription's pump, while it follows.
    pump: Option<Task<()>>,
    /// The wizard is on its forge step.
    wizard_on_forge: bool,
    /// The runs whose output shows.
    details: BTreeSet<Program>,
    /// The git poll's timer, while it runs.
    poll: Option<Task<()>>,
    /// The checks asked to run again that haven't finished since. A check
    /// that passes keeps its state while it runs again, so its state can't
    /// say it is running.
    rechecks: BTreeMap<CheckId, Asked>,
    /// The token the next ask takes.
    next_ask: u64,
    _connection: Option<Subscription>,
    _view: Subscription,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("report", &self.report)
            .field("following", &self.pump.is_some())
            .finish_non_exhaustive()
    }
}

impl Setup {
    /// Follows the checks through `app`'s client on `io`; with no `io`, it
    /// follows nothing and shows what it is given.
    pub(crate) fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        let connection = io
            .is_some()
            .then(|| cx.observe(&app, |this, _, cx| this.follow(cx)));
        // The view changing shows or hides what the git poll is for.
        let view = cx.observe(&app, |this, _, cx| this.ensure_poll(cx));
        let mut setup = Self {
            app,
            io,
            report: None,
            pump: None,
            wizard_on_forge: false,
            details: BTreeSet::new(),
            poll: None,
            rechecks: BTreeMap::new(),
            next_ask: 0,
            _connection: connection,
            _view: view,
        };
        setup.follow(cx);
        setup
    }

    /// The checks, once the daemon said.
    pub(crate) const fn report(&self) -> Option<&SetupReport> {
        self.report.as_ref()
    }

    /// Takes `report` as the daemon's latest: the one way it changes, so
    /// snapshots and tests feed it as the daemon does.
    pub(crate) fn receive(&mut self, report: SetupReport, cx: &mut Context<'_, Self>) {
        if self.report.as_ref() != Some(&report) {
            self.rechecks.retain(|id, asked| {
                report.checks.iter().any(|check| {
                    check.id == *id
                        && (check.checked_at_ms == asked.baseline
                            || check.state == CheckState::Running)
                })
            });
            self.report = Some(report);
            self.ensure_poll(cx);
            cx.notify();
        }
    }

    /// Starts `kind` of `program` on the daemon with `way`; how it goes
    /// comes on the subscription. The daemon refuses a second run of one
    /// program.
    pub(crate) fn start_fix(
        &self,
        program: Program,
        kind: FixKind,
        way: Way,
        cx: &mut Context<'_, Self>,
    ) {
        self.ask(
            "start an Install or a Sign-in",
            cx,
            move |client| async move { client.start_fix(program, kind, way).await },
        );
    }

    /// The Workspace a command typed into a Dock terminal runs in: the one
    /// selected, when this computer holds it. With none, only a command to
    /// copy is offered.
    ///
    /// The checks, and the sign-ins they ask for, are this computer's, so a
    /// Workspace of another Environment can't run them. `cx` reads the app's
    /// state. Returns the Workspace, or `None`.
    pub(crate) fn terminal_workspace(&self, cx: &App) -> Option<WorkspaceId> {
        let app = self.app.read(cx);
        let own = app.environments.own_key();
        app.selected()
            .filter(|workspace| app.key(*workspace).env == own)
    }

    /// Opens a Dock terminal in the selected Workspace with `command` typed
    /// in and run, which is how a GitLab host's sign-in starts: the program
    /// asks the user for the browser, a code or a token, so Ensemblr never
    /// sees one. Nothing happens without a [`Self::terminal_workspace`].
    ///
    /// The terminal opens behind Settings or the wizard, so `window` says in a
    /// toast which Workspace's Dock it is in, and `layout` keeps the new tab
    /// in front there. A refusal is the toast instead.
    ///
    /// `command` is the line to run, `window` the window the click was in,
    /// `layout` the Dock's saved tabs and `cx` the checks' context.
    pub(crate) fn run_in_terminal(
        &self,
        command: String,
        window: AnyWindowHandle,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(workspace) = self.terminal_workspace(cx) else {
            return;
        };
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), self.io.clone())
        else {
            toast::push(window, toast::refusal(&ClientError::Disconnected), cx);
            return;
        };
        let Some(name) = self
            .app
            .read(cx)
            .store()
            .workspace(workspace)
            .map(|summary| summary.name.to_string())
        else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let line = StartTerminal::Command { line: command };
            let started = io.run({
                let client = client.clone();
                async move { client.start_terminal(workspace, line).await }
            });
            let info = match started.await {
                Some(Ok(info)) => info,
                failed => {
                    let error = failed
                        .and_then(Result::err)
                        .unwrap_or(ClientError::Disconnected);
                    tracing::warn!(%error, "couldn't open a terminal for a sign-in");
                    cx.update(|cx| toast::push(window, toast::refusal(&error), cx));
                    return;
                }
            };
            cx.update(|cx| {
                dock::select(&layout, workspace, Shown::Terminal(info.id), cx);
                toast::info(window, words::terminal_started(&name), cx);
            });
            Self::recheck_after(this, client, &io, workspace, info.id, cx).await;
        })
        .detach();
    }

    /// Looks at `workspace`'s terminals until `terminal` ends, then asks for
    /// the GitLab sign-in check again; gives up after [`TERMINAL_LOOKS`].
    ///
    /// `this` is the checks, `client` and `io` ask the daemon, and `cx` is the
    /// spawned task's context.
    async fn recheck_after(
        this: WeakEntity<Self>,
        client: ensemblr_client::Client,
        io: &Io,
        workspace: WorkspaceId,
        terminal: TerminalId,
        cx: &mut AsyncApp,
    ) {
        for _ in 0..TERMINAL_LOOKS {
            cx.background_executor().timer(TERMINAL_POLL).await;
            let listed = io.run({
                let client = client.clone();
                async move { client.list_terminals(workspace).await }
            });
            let ended = match listed.await {
                Some(Ok(terminals)) => terminal_ended(&terminals, terminal),
                _ => false,
            };
            if ended {
                let _gone = this.update(cx, |this, cx| {
                    this.recheck(Some(vec![CheckId::GlabSignedIn]), cx);
                });
                return;
            }
        }
    }

    /// Ends `program`'s run, or clears it once it failed.
    pub(crate) fn stop_fix(&self, program: Program, cx: &mut Context<'_, Self>) {
        self.ask(
            "stop an Install or a Sign-in",
            cx,
            move |client| async move { client.stop_fix(program).await },
        );
    }

    /// Ends every run that goes on.
    pub(crate) fn stop_runs(&self, cx: &mut Context<'_, Self>) {
        let active: Vec<Program> = self
            .report
            .iter()
            .flat_map(|report| &report.runs)
            .filter(|run| run.is_active())
            .map(|run| run.program)
            .collect();
        for program in active {
            self.stop_fix(program, cx);
        }
    }

    /// Whether any run goes on.
    pub(crate) fn any_run_active(&self) -> bool {
        self.report
            .iter()
            .flat_map(|report| &report.runs)
            .any(ensemblr_core::setup::FixRun::is_active)
    }

    /// Sends `request` on the daemon's client, logging what it refuses.
    fn ask<F, Fut>(&self, what: &'static str, cx: &mut Context<'_, Self>, request: F)
    where
        F: FnOnce(ensemblr_client::Client) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), &self.io) else {
            return;
        };
        let asked = io.run(async move { request(client).await });
        cx.background_executor()
            .spawn(async move {
                if let Some(Err(error)) = asked.await {
                    tracing::warn!(%error, "couldn't {what}");
                }
            })
            .detach();
    }

    /// Whether `program`'s run shows its output.
    pub(crate) fn details_open(&self, program: Program) -> bool {
        self.details.contains(&program)
    }

    /// Shows or hides `program`'s output.
    pub(crate) fn toggle_details(&mut self, program: Program, cx: &mut Context<'_, Self>) {
        if !self.details.remove(&program) {
            self.details.insert(program);
        }
        cx.notify();
    }

    /// The wizard is on its forge step, or left it.
    pub(crate) fn set_wizard_on_forge(&mut self, on: bool, cx: &mut Context<'_, Self>) {
        if self.wizard_on_forge != on {
            self.wizard_on_forge = on;
            self.ensure_poll(cx);
        }
    }

    /// Whether the git poll has a reason to run.
    fn poll_wanted(&self, cx: &App) -> bool {
        git_poll_wanted(
            &self.app.read(cx).view(),
            self.wizard_on_forge,
            self.report.as_ref(),
        )
    }

    /// Starts the git poll when it is wanted and doesn't run: it asks for
    /// git's check again every few seconds, and ends the moment git passes
    /// or nothing shows it.
    fn ensure_poll(&mut self, cx: &mut Context<'_, Self>) {
        if self.poll.is_some() || !self.poll_wanted(cx) {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(GIT_POLL).await;
                let kept = this.update(cx, |this, cx| {
                    let wanted = this.poll_wanted(cx);
                    if wanted {
                        this.recheck(Some(vec![CheckId::Git]), cx);
                    } else {
                        this.poll = None;
                    }
                    wanted
                });
                if !matches!(kept, Ok(true)) {
                    return;
                }
            }
        }));
    }

    /// Runs the checks again, all or `only` these; the results come on the
    /// subscription, which starts again first when it had ended. The checks
    /// count as in flight only once there is a daemon to ask, and stop
    /// counting when the report shows them finished again, when the request
    /// fails or goes unanswered, or [`RECHECK_LIMIT`] after the ask, at which
    /// point the views are told. One task follows each ask that started
    /// tracking a check; asking again for a check already tracked sends the
    /// request and follows nothing.
    pub(crate) fn recheck(&mut self, only: Option<Vec<CheckId>>, cx: &mut Context<'_, Self>) {
        self.follow(cx);
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), self.io.clone())
        else {
            return;
        };
        let (token, fresh) = self.note_rechecks(only.as_deref());
        let asked = io.run(async move {
            match tokio::time::timeout(RECHECK_LIMIT, client.recheck_setup(only)).await {
                Ok(Ok(())) => true,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "couldn't ask for the setup checks again");
                    false
                }
                Err(_) => {
                    tracing::warn!("the daemon didn't answer a request for the setup checks");
                    false
                }
            }
        });
        cx.notify();
        if fresh.is_empty() {
            return;
        }
        let started = Instant::now();
        cx.spawn(async move |this, cx| {
            let executor = cx.background_executor().clone();
            let answered = matches!(asked.await, Some(true));
            if answered {
                executor
                    .timer(RECHECK_LIMIT.saturating_sub(started.elapsed()))
                    .await;
            }
            let _gone = this.update(cx, |this, cx| {
                this.rechecks.retain(|_, asked| asked.token != token);
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether any of `ids` was asked to run again and hasn't finished since,
    /// for as long as the daemon answers within [`RECHECK_LIMIT`]: a button
    /// that checks them spins meanwhile and takes no second click.
    pub(crate) fn rechecking(&self, ids: &[CheckId]) -> bool {
        ids.iter().any(|id| {
            self.rechecks
                .get(id)
                .is_some_and(|asked| asked.at.elapsed() < RECHECK_LIMIT)
        })
    }

    /// Remembers that `only` (every check, with `None`) were asked to run
    /// again, with when each last finished. Returns the token of this ask and
    /// the checks it started tracking: one already tracked keeps its entry.
    fn note_rechecks(&mut self, only: Option<&[CheckId]>) -> (u64, Vec<CheckId>) {
        self.rechecks
            .retain(|_, asked| asked.at.elapsed() < RECHECK_LIMIT);
        let token = self.next_ask;
        self.next_ask += 1;
        let Some(report) = &self.report else {
            return (token, Vec::new());
        };
        let mut noted = Vec::new();
        for check in &report.checks {
            if only.is_none_or(|ids| ids.contains(&check.id))
                && let Entry::Vacant(slot) = self.rechecks.entry(check.id)
            {
                slot.insert(Asked {
                    at: Instant::now(),
                    baseline: check.checked_at_ms,
                    token,
                });
                noted.push(check.id);
            }
        }
        (token, noted)
    }

    /// Writes `changes` through the daemon's one writer, then runs `check`
    /// again: a program chosen for a Harness. `cx` sends both.
    pub(crate) fn patch_then_recheck(
        &self,
        changes: Vec<ConfigChange>,
        check: CheckId,
        cx: &mut Context<'_, Self>,
    ) {
        self.ask(
            "keep the program chosen for a Harness",
            cx,
            move |client| async move {
                client.patch_config(changes).await?;
                client.recheck_setup(Some(vec![check])).await
            },
        );
    }

    /// Starts following once connected, unless it does already.
    fn follow(&mut self, cx: &mut Context<'_, Self>) {
        if self.pump.is_some() {
            return;
        }
        let app = self.app.read(cx);
        let (Some(client), Some(io), Connection::Ready) =
            (app.client().cloned(), &self.io, app.connection())
        else {
            return;
        };
        let mut feed = io.forward(move |sender| pump(client, sender));
        self.pump = Some(cx.spawn(async move |this, cx| {
            while let Some(report) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.receive(report, cx))
                    .is_err()
                {
                    return;
                }
            }
            // It ended: the next connection starts it again.
            let _gone = this.update(cx, |this, _| this.pump = None);
        }));
    }
}

/// Follows the checks on `client`, handing each report to `sender`. Returns
/// when nobody listens or a failure waiting won't fix ends it, such as a
/// daemon on another version; a first subscription lost to a dropped
/// connection is asked for again.
async fn pump(client: ensemblr_client::Client, sender: UnboundedSender<SetupReport>) {
    let opened = retried(
        || client.subscribe_setup(),
        RETRY_FIRST,
        |error, _| tracing::debug!(%error, "the setup checks are asked for again"),
    )
    .await;
    let Ok(mut subscription) = opened else {
        return;
    };
    if sender.send(subscription.start().clone()).is_err() {
        return;
    }
    loop {
        match subscription.next().await {
            Ok(Followed::Changed(report) | Followed::Resubscribed(report)) => {
                if sender.send(report).is_err() {
                    return;
                }
            }
            Ok(Followed::Disconnected) => {}
            Err(error) => {
                tracing::warn!(%error, "the setup checks' subscription ended");
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
