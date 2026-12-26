//! The requests the page makes of the daemon that runs the automations, and
//! what each answer does to what is shown.

use std::future::Future;

use ensemblr_client::{
    AutomationFailure, AutomationList, AutomationView, Client, ClientError, Failure,
};
use ensemblr_core::AutomationName;
use ensemblr_core::automation::declaration::Shown;
use gpui::Context;

use super::Automations;
use crate::model::automations::with_view;
use crate::strings::failures;

impl Automations {
    /// Brings the Project's automation checkout up to date and reads the
    /// list. Another Machine that can't be asked is left alone: its last list
    /// is shown, and the page says where it stands. A run holding the Project makes the daemon refuse the fetch:
    /// the list is then read as it stands.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    pub(super) fn open(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        if self.project != self.pane && self.client(cx).is_none() {
            return;
        }
        self.run(
            move |client| async move {
                match client.refresh_automations(project).await {
                    Err(ClientError::Daemon(Failure::Automation(AutomationFailure::Busy {
                        ..
                    }))) => client.list_automations(project).await,
                    answer => answer,
                }
            },
            Self::answered,
            cx,
        );
    }

    /// Shows `list`, a request's own answer, unless a push adopted since the
    /// request was sent is newer.
    ///
    /// # Arguments
    ///
    /// * `list` - The list the daemon answered with.
    /// * `superseded` - Whether a push was adopted while it was on its way.
    fn answered(&mut self, list: AutomationList, superseded: bool) {
        if !superseded {
            self.adopt(list);
        }
    }

    /// Turns `automation` on with `shown`, what the row shows of it. When the
    /// declaration has changed since, the daemon refuses and the list is read
    /// again: the row then shows the new one with a notice, and the user
    /// decides again.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to turn on.
    /// * `shown` - Its command, or marker and prompt, as the row shows it.
    /// * `cx` - The entity's context.
    pub(crate) fn enable(
        &mut self,
        automation: AutomationName,
        shown: Shown,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project else {
            return;
        };
        self.changed.remove(&automation);
        self.run(
            move |client| async move {
                match client.enable_automation(project, automation, shown).await {
                    Err(ClientError::Daemon(Failure::Automation(
                        AutomationFailure::CommandChanged { .. },
                    ))) => Ok(match client.list_automations(project).await {
                        Ok(list) => Enabled::Changed(list),
                        Err(error) => Enabled::Unread(error),
                    }),
                    answer => answer.map(|view| Enabled::On(Box::new(view))),
                }
            },
            move |this, answer, superseded| match answer {
                Enabled::Unread(error) => {
                    tracing::warn!(%error, "the automation list couldn't be read after a changed command");
                    this.failure = Some(failures::of(&error));
                }
                _ if superseded => {}
                Enabled::On(view) => this.put(&view),
                Enabled::Changed(list) => {
                    this.adopt(list);
                    this.changed.insert(automation);
                }
            },
            cx,
        );
    }

    /// Turns `automation` off.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to turn off.
    /// * `cx` - The entity's context.
    pub(crate) fn disable(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        if let Some(project) = self.project {
            self.changed.remove(&automation);
            self.run(
                move |client| async move { client.disable_automation(project, automation).await },
                |this, view, superseded| {
                    if !superseded {
                        this.put(&view);
                    }
                },
                cx,
            );
        }
    }

    /// Runs `automation` now, then reads the list, which then shows the
    /// run. The daemon refuses an automation that is off or changed, or
    /// whose Project has a run going, and the section says why; the list
    /// is read again after a refusal too, so it shows what is true now.
    ///
    /// # Arguments
    ///
    /// * `automation` - The automation to run.
    /// * `cx` - The entity's context.
    pub(crate) fn run_now(&mut self, automation: AutomationName, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        self.run(
            move |client| async move {
                client.run_automation_now(project, automation).await?;
                client.list_automations(project).await
            },
            Self::answered,
            cx,
        );
    }

    /// Reads the list again.
    ///
    /// A failed read is shown and not retried: only requests the user made
    /// are followed by a read.
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    pub(super) fn reread(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project else {
            return;
        };
        let failure = self.failure.take();
        self.send(
            move |client| async move { client.list_automations(project).await },
            Self::answered,
            false,
            cx,
        );
        if self.failure.is_none() {
            self.failure = failure;
        }
    }

    /// Puts `view`, an automation as the daemon says it is now, in the list.
    ///
    /// # Arguments
    ///
    /// * `view` - The automation as the daemon says it is.
    fn put(&mut self, view: &AutomationView) {
        if let Some(list) = &self.list {
            self.adopt(with_view(list, view));
        }
    }

    /// The client of the Environment that holds the Project, the one
    /// Settings edits (ADR 0189).
    ///
    /// # Arguments
    ///
    /// * `cx` - The entity's context.
    ///
    /// # Returns
    ///
    /// The client, or `None` when there is none to ask.
    pub(super) fn client(&self, cx: &Context<'_, Self>) -> Option<Client> {
        let app = self.app.read(cx);
        match self.project {
            Some(project) => app.client_of_project(project),
            None => app.client(),
        }
        .cloned()
    }

    /// Runs `work` on the client on the I/O runtime; on its answer, `done`.
    /// A refusal is kept, in words, for the section to say. Nothing runs
    /// while disconnected, and the section says so. An answer that arrives
    /// after the runner or the Project changed is dropped; one overtaken by
    /// a push is marked superseded.
    ///
    /// # Arguments
    ///
    /// * `work` - Builds the request from the client.
    /// * `done` - Folds the answer into the entity, told whether a push was
    ///   adopted since the request was sent.
    /// * `cx` - The entity's context.
    fn run<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T, bool) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        self.send(work, done, true, cx);
    }

    /// [`Self::run`], with `recover` saying whether a refusal is followed by
    /// one read of the list.
    ///
    /// # Arguments
    ///
    /// * `work` - Builds the request from the client.
    /// * `done` - Folds the answer into the entity.
    /// * `recover` - Whether a refusal is followed by a read of the list.
    /// * `cx` - The entity's context.
    fn send<T, F>(
        &mut self,
        work: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, T, bool) + 'static,
        recover: bool,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.client(cx), self.app.read(cx).io().cloned()) else {
            self.failure = Some(failures::of(&ClientError::Disconnected));
            cx.notify();
            return;
        };
        let running = io.run(work(client));
        let (generation, pushes) = (self.generation, self.pushes);
        self.in_flight.push(generation);
        self.failure = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = running.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if let Some(at) = this.in_flight.iter().position(|sent| *sent == generation) {
                    this.in_flight.swap_remove(at);
                }
                if this.generation != generation {
                    return;
                }
                match outcome {
                    Ok(answer) => done(this, answer, this.pushes != pushes),
                    Err(error) => {
                        tracing::warn!(%error, "the daemon refused an automation request");
                        this.failure = Some(failures::of(&error));
                        if recover {
                            this.reread_after_refusal(&error, cx);
                        }
                    }
                }
                cx.notify();
                this.follow_latest_run(cx);
            });
        })
        .detach();
    }

    /// Reads the list again after the daemon refused something about one
    /// of its automations, so the row shows the state the refusal was
    /// about, not the one it was pressed in.
    ///
    /// # Arguments
    ///
    /// * `error` - What the request failed with.
    /// * `cx` - The entity's context.
    fn reread_after_refusal(&mut self, error: &ClientError, cx: &mut Context<'_, Self>) {
        if matches!(error, ClientError::Daemon(Failure::Automation(_))) {
            self.reread(cx);
        }
    }
}

/// What turning an automation on came to.
enum Enabled {
    /// It is on: the automation as the daemon has it.
    On(Box<AutomationView>),
    /// The declared command changed first: the list as it stands.
    Changed(AutomationList),
    /// The declared command changed first, and reading the list failed: the
    /// failure, shown and not retried.
    Unread(ClientError),
}
