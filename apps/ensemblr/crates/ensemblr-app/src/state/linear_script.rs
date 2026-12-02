//! Linear's custom script file in the app (phase 26): reading what it
//! holds for Settings, and asking the daemon to write Ensemblr's entry.
use ensemblr_client::ClientError;
use ensemblr_client::integrations::LinearScriptState;
use gpui::{AnyWindowHandle, Context};

use super::app::AppState;
use crate::strings::failures;
use crate::strings::integrations::linear_script as words;

/// What a request for the script's state is: a read, or the write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// Reads the file.
    Read,
    /// Writes Ensemblr's entry.
    Write,
}

impl AppState {
    /// Reads Linear's custom script file again, as Settings opens.
    pub(crate) fn refresh_linear_script(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_linear_script(Ask::Read, None, cx);
    }

    /// Writes Ensemblr's entry in Linear's custom script file, and says in
    /// `window`'s toast how it went when a window is given: the command
    /// runs from anywhere, so it may have no row to show it.
    pub(crate) fn set_up_linear_script(
        &mut self,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        self.ask_linear_script(Ask::Write, window, cx);
    }

    /// Sends `ask` to this computer's daemon and folds the answer into the
    /// row.
    fn ask_linear_script(
        &mut self,
        ask: Ask,
        window: Option<AnyWindowHandle>,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(client), Some(io)) = (&self.environments.own.client, &self.io) else {
            return;
        };
        if self.linear.script.writing {
            return;
        }
        let request = self.linear.script.begin(ask == Ask::Write);
        let asked = io.run({
            let client = client.clone();
            async move {
                match ask {
                    Ask::Read => client.linear_script().await,
                    Ask::Write => client.set_up_linear_script(false).await,
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |app, cx| {
                let toast = answer_toast(ask, &answer);
                let folded = answer.map_err(|error| failures::of(&error));
                app.linear.script.finish(request, folded);
                if let (Some(window), Some(toast)) = (window, toast) {
                    toast.say(window, &mut *cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

/// What a toast says about an answer.
enum Told {
    /// The entry was written.
    Done,
    /// The write failed, for this reason.
    Failed(String),
}

impl Told {
    /// Pushes the toast into `window`.
    fn say(self, window: AnyWindowHandle, cx: &mut gpui::App) {
        match self {
            Self::Done => crate::state::toast::info(window, words::DONE.get(), cx),
            Self::Failed(text) => crate::state::toast::error(window, text, cx),
        }
    }
}

/// The toast a write's answer earns; a read earns none.
fn answer_toast(ask: Ask, answer: &Result<LinearScriptState, ClientError>) -> Option<Told> {
    match (ask, answer) {
        (Ask::Read, _) => None,
        (Ask::Write, Ok(_)) => Some(Told::Done),
        (Ask::Write, Err(error)) => Some(Told::Failed(failures::of(error))),
    }
}
