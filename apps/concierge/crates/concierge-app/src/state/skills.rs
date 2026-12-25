//! [`SkillsModel`]: the Concierge Skills and each Harness's own, as the
//! daemon lists them (ADR 0090), for Settings' Skills section. It reads the
//! list when the pane opens and when the daemon comes back, and runs the
//! user's changes: turning a Skill on or off, deleting one, and saving the
//! one in the editor. Every answer carries the list as it is now, which
//! takes the old one's place; an older answer never replaces a newer one.

use std::collections::{HashMap, HashSet};
use std::future::Future;

use concierge_client::{Client, ClientError, ConciergeSkill, SkillsList};
use concierge_core::{AccountChoice, Harness};
use gpui::{Context, Entity, Subscription};

use crate::model::placement::Accounts;
use crate::model::skills::TEMPLATE;
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::state::loading::Loading;
use crate::words::tr_with;

/// How far along the editor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// The Skill's text is on its way from the daemon.
    Reading,
    /// The user can type and save.
    Ready,
    /// The daemon is keeping what was typed.
    Saving,
}

/// The Skill in the editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Editing {
    /// The Skill being edited, or `None` for a new one.
    pub(crate) previous: Option<String>,
    /// The text the editor starts from.
    pub(crate) seed: String,
    pub(crate) phase: Phase,
    /// Why the daemon refused the last save, in its words.
    pub(crate) error: Option<String>,
}

/// The Skills and what the user is doing with them.
pub(crate) struct SkillsModel {
    app: Entity<AppState>,
    /// What the pane shows.
    shown: Shown,
    /// The requests on their way to the daemon.
    requests: Requests,
    _subscriptions: Vec<Subscription>,
}

/// What the Skills pane shows: the list as last read, and the editor.
#[derive(Debug, Default)]
struct Shown {
    list: Option<SkillsList>,
    /// Why the list couldn't be read.
    load_failed: Option<String>,
    /// The connection the list was read on.
    generation: u64,
    /// How many moves to another Account the app had made when it was read.
    moves: u64,
    editor: Option<Editing>,
    /// The Account a new Skill goes in, once the user picked one; the
    /// Default Account until then (ADR 0097).
    account: Option<AccountChoice>,
    /// Counts the texts put in the editor, so the pane knows when to put a
    /// new one in the box.
    editor_revision: u64,
    /// Why the last switch or deletion failed.
    refusal: Option<String>,
    /// The Harnesses whose own skills show.
    open: HashSet<Harness>,
}

/// What the Skills pane has asked the daemon and not yet heard back.
#[derive(Debug, Default)]
struct Requests {
    /// The switch positions the user asked for, with the request each rides
    /// on, until the daemon answers.
    asked: HashMap<String, (bool, u64)>,
    /// The Skills whose deletion is on its way.
    deleting: HashSet<String>,
    /// The last request issued, and the newest one whose list was taken in.
    issued: u64,
    landed: u64,
    /// How many requests are on their way.
    outstanding: usize,
    /// Whether an answer's list was dropped as older than one already in,
    /// so the list shown may not be what the daemon holds.
    stale: bool,
}

impl SkillsModel {
    /// Reads the list again once the daemon is back on a new connection.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "`cx.observe` hands the entity over by value"
    )]
    fn app_changed(&mut self, app: Entity<AppState>, cx: &mut Context<'_, Self>) {
        let app = app.read(cx);
        // A Skill that moved to another Account is listed again with it.
        if app.generation() != self.shown.generation || app.moves() != self.shown.moves {
            self.load(cx);
        }
        cx.notify();
    }

    /// Reads the list now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, Self::app_changed)];
        let mut this = Self {
            app,
            shown: Shown::default(),
            requests: Requests::default(),
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this.open_waiting_draft(cx);
        this
    }

    /// Opens the editor on the `SKILL.md` the user chose to add from an
    /// Output, if one waits in the app and no editor is open. While one is,
    /// the text stays waiting, so nothing typed or being saved is replaced;
    /// it opens when the editor closes.
    pub(crate) fn open_waiting_draft(&mut self, cx: &mut Context<'_, Self>) {
        if self.shown.editor.is_some() {
            return;
        }
        if let Some(draft) = self.app.update(cx, |app, _| app.take_skill_draft()) {
            self.begin_new_from(draft, cx);
        }
    }

    pub(crate) const fn list(&self) -> Option<&SkillsList> {
        self.shown.list.as_ref()
    }

    pub(crate) const fn editor(&self) -> Option<&Editing> {
        self.shown.editor.as_ref()
    }

    /// The app, for the dialogs the pane opens.
    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    /// The Machine's Accounts, as the app last heard.
    pub(crate) fn accounts(&self, cx: &gpui::App) -> Accounts {
        self.app.read(cx).accounts().clone()
    }

    /// Where a new Skill goes: the pick, while the Machine still has it,
    /// else the Default Account.
    pub(crate) fn account(&self, cx: &gpui::App) -> AccountChoice {
        let accounts = self.app.read(cx).accounts();
        self.shown
            .account
            .filter(|picked| accounts.choices().contains(picked))
            .unwrap_or_else(|| accounts.default_choice())
    }

    /// Whether the user picked an Account for the new Skill in the editor.
    pub(crate) fn has_picked_account(&self) -> bool {
        self.shown.account.is_some()
            && self
                .shown
                .editor
                .as_ref()
                .is_some_and(|editor| editor.previous.is_none())
    }

    /// Picks the Account a new Skill goes in.
    pub(crate) fn set_account(&mut self, account: AccountChoice, cx: &mut Context<'_, Self>) {
        self.shown.account = Some(account);
        cx.notify();
    }

    /// How many texts the editor was given.
    pub(crate) const fn editor_revision(&self) -> u64 {
        self.shown.editor_revision
    }

    /// Why the last switch or deletion failed.
    pub(crate) fn refusal(&self) -> Option<&str> {
        self.shown.refusal.as_deref()
    }

    /// Stops saying why the last change failed.
    pub(crate) fn dismiss_refusal(&mut self, cx: &mut Context<'_, Self>) {
        self.shown.refusal = None;
        cx.notify();
    }

    /// Whether `skill` shows as on: what the user asked for while the
    /// daemon hasn't answered, else what it said.
    pub(crate) fn is_on(&self, skill: &ConciergeSkill) -> bool {
        self.requests
            .asked
            .get(&skill.name)
            .map_or(skill.enabled, |(enabled, _)| *enabled)
    }

    /// Whether the deletion of the Skill `name` is on its way.
    pub(crate) fn is_deleting(&self, name: &str) -> bool {
        self.requests.deleting.contains(name)
    }

    /// Whether `harness`'s own skills show.
    pub(crate) fn is_open(&self, harness: Harness) -> bool {
        self.shown.open.contains(&harness)
    }

    /// Shows `harness`'s own skills, or hides them.
    pub(crate) fn toggle(&mut self, harness: Harness, cx: &mut Context<'_, Self>) {
        if !self.shown.open.remove(&harness) {
            self.shown.open.insert(harness);
        }
        cx.notify();
    }

    /// Turns the Skill `name` on or off for new Tasks. The switch moves at
    /// once and goes back if the daemon refuses.
    pub(crate) fn set_enabled(&mut self, name: &str, enabled: bool, cx: &mut Context<'_, Self>) {
        self.shown.refusal = None;
        let ticket = self.next_ticket();
        self.requests
            .asked
            .insert(name.to_owned(), (enabled, ticket));
        let (asked, failed) = (name.to_owned(), name.to_owned());
        self.run(
            move |client| async move { client.set_skill_enabled(asked, enabled).await },
            move |this, answer, _| {
                if this
                    .requests
                    .asked
                    .get(&failed)
                    .is_some_and(|(_, held)| *held == ticket)
                {
                    this.requests.asked.remove(&failed);
                }
                this.take(ticket, answer, |error| {
                    tr_with(
                        "settings-m-skills-toggle-failed",
                        &[("error", error.into())],
                    )
                });
            },
            cx,
        );
        cx.notify();
    }

    /// Deletes the Skill `name`, unless that is on its way already.
    pub(crate) fn delete(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        if !self.requests.deleting.insert(name.to_owned()) {
            return;
        }
        self.shown.refusal = None;
        let ticket = self.next_ticket();
        let (asked, done) = (name.to_owned(), name.to_owned());
        self.run(
            move |client| async move { client.delete_skill(asked).await },
            move |this, answer, _| {
                this.requests.deleting.remove(&done);
                this.take(ticket, answer, |error| {
                    tr_with(
                        "settings-m-skills-delete-failed",
                        &[("error", error.into())],
                    )
                });
            },
            cx,
        );
        cx.notify();
    }

    /// Opens the editor on a new Skill, from the template.
    pub(crate) fn begin_new(&mut self, cx: &mut Context<'_, Self>) {
        self.begin_new_from(TEMPLATE.to_owned(), cx);
    }

    /// Opens the editor on a new Skill that starts as `text`, such as a
    /// `SKILL.md` an agent drafted.
    pub(crate) fn begin_new_from(&mut self, text: String, cx: &mut Context<'_, Self>) {
        self.shown.account = None;
        self.shown.editor = Some(Editing {
            previous: None,
            seed: text,
            phase: Phase::Ready,
            error: None,
        });
        self.shown.editor_revision += 1;
        cx.notify();
    }

    /// Opens the editor on the Skill `name`, once the daemon has given its
    /// text.
    pub(crate) fn begin_edit(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        self.shown.refusal = None;
        self.shown.editor = Some(Editing {
            previous: Some(name.to_owned()),
            seed: String::new(),
            phase: Phase::Reading,
            error: None,
        });
        let (asked, wanted) = (name.to_owned(), name.to_owned());
        self.run(
            move |client| async move { client.read_skill(asked).await },
            move |this, answer, _| {
                let waiting = this.shown.editor.as_ref().is_some_and(|editor| {
                    editor.phase == Phase::Reading && editor.previous.as_deref() == Some(&wanted)
                });
                if !waiting {
                    return;
                }
                match answer {
                    Ok(text) => {
                        this.shown.editor = this.shown.editor.take().map(|editor| Editing {
                            seed: text,
                            phase: Phase::Ready,
                            ..editor
                        });
                        this.shown.editor_revision += 1;
                    }
                    Err(error) => {
                        this.shown.editor = None;
                        this.shown.refusal = Some(tr_with(
                            "settings-m-skills-read-failed",
                            &[("error", error.as_str().into())],
                        ));
                    }
                }
            },
            cx,
        );
        cx.notify();
    }

    /// Closes the editor, keeping nothing, unless a save is on its way.
    pub(crate) fn cancel_edit(&mut self, cx: &mut Context<'_, Self>) {
        if self
            .shown
            .editor
            .as_ref()
            .is_some_and(|editor| editor.phase != Phase::Saving)
        {
            self.shown.editor = None;
            self.open_waiting_draft(cx);
            cx.notify();
        }
    }

    /// Keeps `text` as the Skill in the editor. The editor closes when the
    /// daemon accepts it, and shows the daemon's words when it doesn't; the
    /// app hears which with [`AppState::save_finished`]. A draft waiting from
    /// an Output opens next, unless the user is leaving. Returns whether the
    /// save went out.
    pub(crate) fn save(&mut self, text: String, cx: &mut Context<'_, Self>) -> bool {
        let Some(editor) = self
            .shown
            .editor
            .as_mut()
            .filter(|editor| editor.phase == Phase::Ready)
        else {
            return false;
        };
        editor.phase = Phase::Saving;
        editor.error = None;
        let previous = editor.previous.clone();
        // A new Skill goes where the user picked; a Skill that exists stays
        // where it lives.
        let account =
            (previous.is_none() && self.shown.account.is_some()).then(|| self.account(cx));
        let ticket = self.next_ticket();
        self.run(
            move |client| async move { client.save_skill_in(previous, text, account).await },
            move |this, answer, cx| {
                let saved = answer.is_ok();
                match answer {
                    Ok(list) => {
                        this.take_list(ticket, list);
                        this.shown.editor = None;
                        if !this.app.read(cx).is_saving_to_switch() {
                            this.open_waiting_draft(cx);
                        }
                    }
                    Err(error) => {
                        if let Some(editor) = this.shown.editor.as_mut() {
                            editor.phase = Phase::Ready;
                            editor.error = Some(error);
                        }
                    }
                }
                let editor = cx.entity_id();
                this.app
                    .update(cx, |app, cx| app.save_finished(editor, saved, cx));
            },
            cx,
        );
        cx.notify();
        true
    }

    /// The number of the next request.
    fn next_ticket(&mut self) -> u64 {
        self.requests.issued += 1;
        self.requests.issued
    }

    /// Takes in a list the daemon answered a request numbered `ticket`
    /// with, unless a newer one's is already in. A refusal is put as
    /// `failure`, then the daemon's words.
    fn take(
        &mut self,
        ticket: u64,
        answer: Result<SkillsList, String>,
        failure: impl FnOnce(&str) -> String,
    ) {
        match answer {
            Ok(list) => self.take_list(ticket, list),
            Err(error) => self.shown.refusal = Some(failure(&error)),
        }
    }

    /// Shows `list` as the daemon's answer, for the snapshot scenes, which
    /// run without one.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_list(&mut self, list: SkillsList, cx: &mut Context<'_, Self>) {
        self.shown.list = Some(list);
        cx.notify();
    }

    /// Answers come back in any order, so a list from an older request
    /// than one already in is dropped, and the list is read again once the
    /// last request lands: the dropped one may have been the daemon's
    /// latest word.
    fn take_list(&mut self, ticket: u64, list: SkillsList) {
        if ticket > self.requests.landed {
            self.requests.landed = ticket;
            self.shown.list = Some(list);
        } else {
            self.requests.stale = true;
        }
    }

    /// Reads the list again if an answer was dropped as stale and no
    /// request is left on its way.
    fn reload_if_stale(&mut self, cx: &mut Context<'_, Self>) {
        if self.requests.stale && self.requests.outstanding == 0 {
            self.requests.stale = false;
            self.load(cx);
        }
    }

    /// Asks the daemon with `call` and hands `done` the answer, the
    /// daemon's words when it refuses. Without a daemon it gets
    /// [`NOT_CONNECTED`] at once.
    fn run<T, F>(
        &mut self,
        call: impl FnOnce(Client) -> F,
        done: impl FnOnce(&mut Self, Result<T, String>, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        T: Send + 'static,
        F: Future<Output = Result<T, ClientError>> + Send + 'static,
    {
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            done(self, Err(NOT_CONNECTED.to_string()), cx);
            return;
        };
        let answer = app.io().run(call(client));
        self.requests.outstanding += 1;
        cx.spawn(async move |this, cx| {
            let Some(answer) = answer.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.requests.outstanding -= 1;
                done(this, answer.map_err(|error| error.to_string()), cx);
                this.reload_if_stale(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Loading for SkillsModel {
    fn app(&self) -> &Entity<AppState> {
        &self.app
    }

    fn load_failed(&self) -> Option<&str> {
        self.shown.load_failed.as_deref()
    }

    /// Reads the list again. The one shown stays until the new one comes.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        self.shown.generation = self.app.read(cx).generation();
        self.shown.moves = self.app.read(cx).moves();
        if self.app.read(cx).client().is_none() {
            return;
        }
        let ticket = self.next_ticket();
        self.run(
            |client| async move { client.skills().await },
            move |this, answer, _| match answer {
                Ok(list) => {
                    this.take_list(ticket, list);
                    this.shown.load_failed = None;
                }
                Err(error) => {
                    tracing::warn!(%error, "couldn't list the Skills");
                    this.shown.load_failed = Some(error);
                }
            },
            cx,
        );
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
