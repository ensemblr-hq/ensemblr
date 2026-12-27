//! What the next message takes from another Account's things (ADR 0097):
//! the composer asks the daemon about its Attachments and the files picked
//! for its Mentions whenever they, or the Task's Account, change, and keeps
//! the line the warning strip shows. The warning never stops the message.

use std::path::PathBuf;

use concierge_core::AccountChoice;
use gpui::Context;

use super::ComposerState;
use crate::model::placement::reach_line;

/// What the daemon was last asked about: the Task's Account then, and the
/// files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Asked {
    account: Option<AccountChoice>,
    paths: Vec<PathBuf>,
}

impl ComposerState {
    /// Remembers which file a Mention picked from the "@" popup names, so the
    /// warning can follow it while the Mention stays in the text.
    pub(super) fn picked_file(&mut self, mention: String, path: PathBuf) {
        if !self.picked.iter().any(|(known, _)| *known == mention) {
            self.picked.push((mention, path));
        }
    }

    /// The files the next message takes: its Attachments, then the files of
    /// the Mentions picked from the popup that are still in the text.
    ///
    /// shortcut: a Mention typed out by hand isn't warned about, since only
    /// the daemon resolves it; resolve Mentions in the daemon's reach
    /// request if users type them.
    fn reached_paths(&self) -> Vec<PathBuf> {
        let mentioned = self
            .picked
            .iter()
            .filter(|(mention, _)| self.text.contains(&format!("@{mention}")))
            .map(|(_, path)| path.clone());
        self.attachments
            .files()
            .iter()
            .cloned()
            .chain(mentioned)
            .collect()
    }

    /// Asks the daemon again when the files or the Task's Account changed
    /// since it was last asked. With no Account on the Machine, or no file,
    /// there is nothing to warn about. A question that fails takes the old
    /// warning away, which may be about other files, and the next change to
    /// the Task asks again. `cx` asks and redraws.
    pub(super) fn check_reach(&mut self, cx: &mut Context<'_, Self>) {
        let task = self.task.read(cx);
        let app = task.app().read(cx);
        let paths = if app.accounts().offers_choice() {
            self.reached_paths()
        } else {
            Vec::new()
        };
        let asked = Asked {
            account: task.info().map(|info| info.account),
            paths,
        };
        if asked == self.reach_asked {
            return;
        }
        self.reach_asked = asked.clone();
        if asked.paths.is_empty() {
            self.reach_check = None;
            if self.reach.take().is_some() {
                cx.notify();
            }
            return;
        }
        let Some(client) = app.client().cloned() else {
            return;
        };
        let id = task.id();
        let answer = app
            .io()
            .run(async move { client.account_reach(id, asked.paths).await });
        self.reach_check = Some(cx.spawn(async move |this, cx| {
            let Some(answer) = answer.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.reach_check = None;
                match answer {
                    Ok(warnings) => {
                        let accounts = this.task.read(cx).app().read(cx).accounts().clone();
                        this.reach = reach_line(&warnings, &accounts);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "couldn't ask what a message reaches");
                        this.reach = None;
                        this.reach_asked = Asked::default();
                    }
                }
                cx.notify();
            });
        }));
    }

    /// What the warning strip says, or `None` when the message takes
    /// nothing from another Account.
    pub(crate) fn reach(&self) -> Option<&str> {
        self.reach.as_deref()
    }

    /// Shows `line` as the daemon's answer about what the composer holds
    /// now, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_reach(&mut self, line: &str, cx: &mut Context<'_, Self>) {
        self.reach_asked = Asked {
            account: self.task.read(cx).info().map(|info| info.account),
            paths: self.reached_paths(),
        };
        self.reach = Some(line.to_owned());
        cx.notify();
    }
}
