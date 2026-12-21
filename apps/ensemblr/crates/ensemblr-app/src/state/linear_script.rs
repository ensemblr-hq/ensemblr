//! Linear's custom script file in the app (phase 26): reading what it
//! holds for Settings, and asking the daemon to write Ensemblr's entry.
use std::path::PathBuf;

use ensemblr_client::integrations::{IntegrationsFailure, LinearScriptState};
use ensemblr_client::{ClientError, Failure};
use gpui::{AnyWindowHandle, Context, EventEmitter};

use super::app::AppState;
use crate::strings::failures;

/// The question the state raises when the daemon refuses to replace another
/// program's command: the views subscribe, and the one in `window`
/// asks the user, then calls `set_up_linear_script` with `replace` on yes.
#[derive(Debug, Clone)]
pub(crate) struct ReplaceQuestion {
    /// The other program's command path, which the question names.
    pub(crate) path: PathBuf,
    /// The window whose row asked for the write, where the question opens.
    pub(crate) window: AnyWindowHandle,
}

impl EventEmitter<ReplaceQuestion> for AppState {}

/// What a request for the script's state is: a read, or the write.
#[derive(Debug, Clone, Copy)]
enum Ask {
    /// Reads the file.
    Read,
    /// Writes Ensemblr's entry for the row in `window`; `replace` allows
    /// overwriting another program's command.
    Write {
        window: AnyWindowHandle,
        replace: bool,
    },
}

impl AppState {
    /// Reads Linear's custom script file again, as Settings opens.
    pub(crate) fn refresh_linear_script(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_linear_script(Ask::Read, cx);
    }

    /// Writes Ensemblr's entry in Linear's custom script file.
    ///
    /// `window` is where the row that asks shows. `replace` is whether the user
    /// accepted replacing another program's command: every other caller
    /// passes `false`, and the daemon then refuses with
    /// `LinearScriptOtherCommand`, which re-reads the row and asks the user
    /// in `window` before a second write with `replace`.
    pub(crate) fn set_up_linear_script(
        &mut self,
        window: AnyWindowHandle,
        replace: bool,
        cx: &mut Context<'_, Self>,
    ) {
        self.ask_linear_script(Ask::Write { window, replace }, cx);
    }

    /// Sends `ask` to this computer's daemon and folds the answer into the
    /// row.
    fn ask_linear_script(&mut self, ask: Ask, cx: &mut Context<'_, Self>) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        if self.linear.script.writing {
            return;
        }
        let request = self.linear.script.begin(matches!(ask, Ask::Write { .. }));
        let asked = io.run({
            let client = client.clone();
            async move {
                match ask {
                    Ask::Read => client.linear_script().await,
                    Ask::Write { replace, .. } => client.set_up_linear_script(replace).await,
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                app.take_linear_script_answer(ask, request, answer, cx);
            });
        })
        .detach();
        cx.notify();
    }

    /// Folds `answer` to request number `request`, asked as `ask`, into the
    /// row, which says how it went.
    ///
    /// Another program's command refusing a write that didn't allow it is no
    /// failure: the row is read again and the user is asked.
    fn take_linear_script_answer(
        &mut self,
        ask: Ask,
        request: u64,
        answer: Result<LinearScriptState, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if let (
            Ask::Write {
                window,
                replace: false,
            },
            Some(path),
        ) = (ask, other_command(&answer))
        {
            self.linear.script.cancel(request);
            self.ask_linear_script(Ask::Read, cx);
            cx.emit(ReplaceQuestion { path, window });
            return;
        }
        let folded = answer.map_err(|error| failures::of(&error));
        self.linear.script.finish(request, folded);
        cx.notify();
    }
}

/// The other program's command path when `answer` is the daemon refusing to
/// replace it.
fn other_command(answer: &Result<LinearScriptState, ClientError>) -> Option<PathBuf> {
    match answer {
        Err(ClientError::Daemon(Failure::Integrations(
            IntegrationsFailure::LinearScriptOtherCommand { path },
        ))) => Some(path.clone()),
        _ => None,
    }
}
