//! The Chat the Quick panel asks for: made without opening it in the Main
//! window, and handed to the panel, or asked the question anyway when the
//! panel is gone.

use std::future::Future;
use std::path::PathBuf;

use concierge_client::{ClientError, NewTask, TaskInfo};
use concierge_core::{AccountChoice, Harness, TaskId};
use gpui::{App, Context};

use super::{ALREADY_STARTING, AppState, NOT_CONNECTED, ask_unwatched, failed, setup};
use crate::model::draft::DraftFor;
use crate::model::grants::HELD_BACK;
use crate::words::tr;

impl AppState {
    /// Creates a Chat without opening it, for the Quick panel, and hands what
    /// came of it to `deliver`: the Chat's id, or what to tell the user (the
    /// Main window's error notice stays out of it). `deliver` runs later,
    /// never in this call, and says whether anybody took the answer. When
    /// nobody did, because the panel closed while the Chat was being made,
    /// the Chat gets `question` and its `attachments` anyway, so the sidebar
    /// doesn't list an empty Chat the user asked something of. `harness` is
    /// the one the user picked, else the default for new Tasks; `account`
    /// the Account picked, else the Default Account.
    pub(crate) fn create_chat_detached(
        &mut self,
        harness: Option<Harness>,
        account: Option<AccountChoice>,
        question: String,
        attachments: Vec<PathBuf>,
        deliver: impl FnOnce(Result<TaskId, String>, &mut App) -> bool + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let started = match self.client.clone() {
            _ if self.new_work_held_back() => Err(HELD_BACK.to_string()),
            _ if self.setup().is_some() => Err(setup::SETTING_UP.to_string()),
            None => Err(NOT_CONNECTED.to_string()),
            Some(_) if self.creating_detached => Err(ALREADY_STARTING.to_string()),
            Some(client) => {
                self.creating_detached = true;
                let harness = harness.or_else(|| self.new_task_harness.chosen());
                Ok(self.io.run(async move {
                    client
                        .create_task_from(NewTask {
                            harness,
                            account,
                            ..NewTask::default()
                        })
                        .await
                }))
            }
        };
        Self::finish_detached_chat(started, question, attachments, deliver, cx);
    }

    /// Waits for the Chat `started` makes, here, so it finishes whatever
    /// becomes of the panel that asked: the flag that holds up the next Chat
    /// is cleared when the Chat is made, not when somebody is there to hear
    /// of it. `started` is an error when no request went out.
    pub(super) fn finish_detached_chat(
        started: Result<
            impl Future<Output = Option<Result<TaskInfo, ClientError>>> + 'static,
            String,
        >,
        question: String,
        attachments: Vec<PathBuf>,
        deliver: impl FnOnce(Result<TaskId, String>, &mut App) -> bool + 'static,
        cx: &mut Context<'_, Self>,
    ) {
        let requested = started.is_ok();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let created = match started {
                Ok(created) => match created.await {
                    Some(Ok(task)) => Ok(task),
                    Some(Err(error)) => Err(failed(tr("app-couldnt-start-a-chat"), &error)),
                    None => Err(NOT_CONNECTED.to_string()),
                },
                Err(message) => Err(message),
            };
            let settled = this.update(cx, |this, cx| {
                if requested {
                    this.creating_detached = false;
                }
                cx.notify();
                created.map(|task| {
                    let id = task.id;
                    this.tasks.changed(task);
                    id
                })
            });
            // The app is quitting.
            let Ok(settled) = settled else {
                return;
            };
            let id = settled.as_ref().ok().copied();
            if cx.update(|cx| deliver(settled, cx)) {
                return;
            }
            match (id, this.upgrade()) {
                (Some(id), Some(app)) => ask_unwatched(&app, id, &question, attachments, cx),
                // No Chat and no panel: the question goes back to the new
                // Chat's draft, which the next panel opens with (ADR 0043).
                (None, Some(app)) => app.update(cx, |app, _| {
                    app.composer_drafts
                        .add_back(DraftFor::NewChat, &question, attachments);
                }),
                (_, None) => {}
            }
        })
        .detach();
    }
}
