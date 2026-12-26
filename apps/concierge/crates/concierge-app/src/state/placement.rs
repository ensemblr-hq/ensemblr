//! The two dialogs that move things between Accounts (ADR 0097):
//! [`SignOutModel`], which counts what leaves the Machine with an Account and
//! can move it elsewhere before signing out, and [`MoveModel`], which moves
//! one thing. Each move goes to the daemon on its own; the first refusal
//! stops the rest and shows in the daemon's words.

use concierge_client::{AccountEntry, AccountThing};
use concierge_core::{AccountChoice, AccountId};
use ensemblr_lang::Msg;
use gpui::{Context, Entity, SharedString, Subscription, Task};
use tokio::sync::oneshot;

use crate::model::account::Action;
use crate::model::account::{is_last_machine, machines_known};
use crate::model::placement::MovedKind;
use crate::model::placement::groups::{TopLevel, count, top_level};
use crate::model::placement::{LAST_MACHINE, LAST_MACHINE_MAYBE, Leaving, leaving_line};
use crate::state::account::AccountModel;
use crate::state::app::AppState;
use crate::words::msg;

/// `thing` as the daemon names it.
fn thing_of(thing: &TopLevel) -> AccountThing {
    match thing.clone() {
        TopLevel::Project(id) => AccountThing::Project { id },
        TopLevel::Task(id) => AccountThing::Task { id },
        TopLevel::Automation(id) => AccountThing::Automation { id },
        TopLevel::Skill(id, from) => AccountThing::Skill { id, from },
    }
}

/// What the dialog says when it can't count the Skills: it signs nothing out
/// then, since the Skills would go unmentioned.
const UNREADABLE: Msg = msg("account-placement-unreadable");

/// What the dialog says when the Accounts pane was busy at the last step.
const BUSY: Msg = msg("app-another-request-about-the-accounts-is-running");

/// Whether this Machine is the Account's last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    No,
    Yes,
    /// The server's list of Machines wasn't read: nobody knows.
    Maybe,
}

/// The confirmed sign-out's progress and retry state.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SignOutPhase {
    Ready,
    Running,
    Refused,
}

/// Signing this Machine out of one Account, as the dialog asks it.
pub(crate) struct SignOutModel {
    app: Entity<AppState>,
    accounts: Entity<AccountModel>,
    account: AccountId,
    /// Whether this is the Account's only Machine, as the server lists them.
    last: Last,
    /// The Account's top-level things here, once its Skills are read.
    things: Option<Vec<TopLevel>>,
    /// Whether to move them before signing out.
    move_first: bool,
    /// Where they go.
    target: AccountChoice,
    /// How many have moved, while the moves run.
    moved: Option<usize>,
    /// What this dialog already moved, so a retry passes over it.
    gone: Vec<AccountThing>,

    /// Whether the Skills couldn't be read, so what leaves can't be counted:
    /// signing out then could delete Skills nobody was offered to move.
    unreadable: bool,
    /// Reads the Skills, until they are in.
    reading: Option<Task<()>>,
    /// Progress of the confirmed moves and sign-out.
    phase: SignOutPhase,
    /// Waits for the daemon's answer to the sign-out.
    answer: Option<Subscription>,
}

impl SignOutModel {
    /// The dialog for signing out of `entry`. It reads the Skills, the one
    /// list the app doesn't keep, to count everything that leaves.
    pub(crate) fn new(
        app: Entity<AppState>,
        accounts: Entity<AccountModel>,
        entry: &AccountEntry,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let account = entry.account;
        let target = app
            .read(cx)
            .accounts()
            .others(AccountChoice::Account(account))
            .first()
            .copied()
            .unwrap_or(AccountChoice::ThisMachineOnly);
        let last = match (is_last_machine(entry), machines_known(entry)) {
            (false, _) => Last::No,
            (true, true) => Last::Yes,
            (true, false) => Last::Maybe,
        };
        let reading = {
            let state = app.read(cx);
            state.client().cloned().map(|client| {
                let asked = state.io().run(async move { client.skills().await });
                cx.spawn(async move |model, cx| {
                    let answer = asked.await;
                    let _gone = model.update(cx, |model, cx| {
                        let concierge = match answer {
                            Some(Ok(skills)) => skills.concierge,
                            Some(Err(error)) => {
                                tracing::warn!(%error, "couldn't read the Skills");
                                model.unreadable = true;
                                cx.notify();
                                return;
                            }
                            None => return,
                        };
                        model.counted(&concierge, cx);
                    });
                })
            })
        };
        let mut this = Self {
            app,
            accounts,
            account,
            last,
            things: None,
            move_first: false,
            target,
            moved: None,
            gone: Vec::new(),
            unreadable: false,
            reading: None,
            phase: SignOutPhase::Ready,
            answer: None,
        };
        match reading {
            Some(reading) => this.reading = Some(reading),
            None => this.counted(&[], cx),
        }
        this
    }

    /// Takes in the Account's things, with `skills` among them. On its
    /// last Machine, moving them is offered checked: nothing would keep
    /// them otherwise.
    fn counted(&mut self, skills: &[concierge_client::ConciergeSkill], cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let things = top_level(
            AccountChoice::Account(self.account),
            app.tasks(),
            app.projects().iter(),
            app.automations().iter(),
            skills,
        );
        self.move_first = self.last != Last::No && !things.is_empty();
        self.things = Some(things);
        cx.notify();
    }

    /// The Account the dialog signs out of.
    #[cfg(test)]
    pub(crate) const fn account(&self) -> AccountId {
        self.account
    }

    /// Whether the server listed this as the Account's only Machine.
    pub(crate) const fn is_known_last(&self) -> bool {
        matches!(self.last, Last::Yes)
    }

    /// The warning that signing out may delete the Account, when it may.
    pub(crate) fn last_line(&self) -> Option<&'static str> {
        match self.last {
            Last::No => None,
            Last::Yes => Some(LAST_MACHINE.get()),
            Last::Maybe => Some(LAST_MACHINE_MAYBE.get()),
        }
    }

    /// The counted things this dialog hasn't moved yet, or `None` until
    /// they are counted.
    fn remaining(&self) -> Option<Vec<TopLevel>> {
        let things = self.things.as_ref()?;
        Some(
            things
                .iter()
                .filter(|thing| !self.gone.contains(&thing_of(thing)))
                .cloned()
                .collect(),
        )
    }

    /// What is still to leave, once counted: a retry leaves out what moved.
    pub(crate) fn leaving(&self) -> Option<Leaving> {
        self.remaining().map(|things| count(&things))
    }

    /// What the dialog says leaves, once counted.
    pub(crate) fn leaving_line(&self) -> Option<String> {
        if self.unreadable {
            return Some(UNREADABLE.get().to_owned());
        }
        self.leaving()
            .map(|leaving| leaving_line(&leaving, self.last != Last::No))
    }

    pub(crate) const fn move_first(&self) -> bool {
        self.move_first
    }

    pub(crate) const fn target(&self) -> AccountChoice {
        self.target
    }

    /// The Machine's Accounts, as the app last heard.
    pub(crate) fn app_accounts(&self, cx: &gpui::App) -> crate::model::placement::Accounts {
        self.app.read(cx).accounts().clone()
    }

    /// Where the things can go: every other place.
    pub(crate) fn targets(&self, cx: &gpui::App) -> Vec<AccountChoice> {
        self.app
            .read(cx)
            .accounts()
            .others(AccountChoice::Account(self.account))
    }

    /// How many have moved and of how many, while the moves run.
    pub(crate) fn progress(&self) -> Option<(usize, usize)> {
        Some((self.moved?, self.things.as_ref()?.len()))
    }

    /// Whether the last submission was refused, for the retry title.
    pub(crate) const fn was_refused(&self) -> bool {
        matches!(self.phase, SignOutPhase::Refused)
    }

    /// Whether the moves or the sign-out are on their way.
    pub(crate) const fn is_running(&self) -> bool {
        matches!(self.phase, SignOutPhase::Running)
    }

    /// Sets whether confirmed work moves first, using `cx`, while idle.
    pub(crate) fn set_move_first(&mut self, move_first: bool, cx: &mut Context<'_, Self>) {
        if self.phase != SignOutPhase::Running {
            self.move_first = move_first;
            cx.notify();
        }
    }

    /// Chooses the destination `target` using `cx` while no work runs.
    pub(crate) fn set_target(&mut self, target: AccountChoice, cx: &mut Context<'_, Self>) {
        if self.phase != SignOutPhase::Running {
            self.target = target;
            cx.notify();
        }
    }

    /// Waits for the Accounts pane to answer the sign-out, and says on the
    /// returned channel whether it went.
    fn await_sign_out(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> oneshot::Receiver<Result<bool, SharedString>> {
        let action = Action::SignOutThisMachine(self.account);
        let (done, answered) = oneshot::channel();
        let mut done = Some(done);
        self.answer = Some(cx.observe(&self.accounts, move |this, accounts, cx| {
            let accounts = accounts.read(cx);
            if accounts.busy().is_some() {
                return;
            }
            let refusal = accounts
                .failure()
                .filter(|failed| failed.action == action)
                .map(|failed| failed.message.clone());
            this.answer = None;
            this.phase = if refusal.is_some() {
                SignOutPhase::Refused
            } else {
                SignOutPhase::Ready
            };
            if let Some(done) = done.take() {
                let _gone = done.send(refusal.map_or(Ok(true), |why| Err(why.into())));
            }
            cx.notify();
        }));
        answered
    }

    /// Counts `thing`'s move, or stops the count when the daemon `refused`
    /// it. `cx` redraws the progress.
    fn count_move(&mut self, thing: AccountThing, refused: bool, cx: &mut Context<'_, Self>) {
        if refused {
            self.phase = SignOutPhase::Refused;
            self.moved = None;
        } else {
            self.gone.push(thing);
            self.moved = self.moved.map(|moved| moved + 1);
        }
        cx.notify();
    }

    /// Asks the Accounts pane to sign this Machine out of `account`, and
    /// answers the channel that says whether it went; `None` while the pane
    /// can't take it. `cx` sends it.
    fn send_sign_out(
        &mut self,
        account: AccountId,
        cx: &mut Context<'_, Self>,
    ) -> Option<oneshot::Receiver<Result<bool, SharedString>>> {
        let sent = self
            .accounts
            .update(cx, |model, cx| model.sign_out_this_machine(account, cx));
        self.moved = None;
        if sent {
            Some(self.await_sign_out(cx))
        } else {
            self.phase = SignOutPhase::Refused;
            cx.notify();
            None
        }
    }

    /// Moves what is to be moved, then signs this Machine out. Answers
    /// whether it went through, or the daemon refusal. `cx` updates retry state.
    pub(crate) fn confirm(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        if self.phase == SignOutPhase::Running || self.things.is_none() {
            return Task::ready(Err(BUSY.to_string().into()));
        }
        let moves: Vec<AccountThing> = if self.move_first {
            self.remaining().iter().flatten().map(thing_of).collect()
        } else {
            Vec::new()
        };
        let (target, account) = (self.target, self.account);
        self.moved = (!moves.is_empty()).then_some(self.gone.len());
        self.phase = SignOutPhase::Running;
        cx.notify();
        let retained = cx.entity();
        cx.spawn(async move |_, cx| {
            let this = retained;
            for thing in moves {
                let moving = this.update(cx, |this, cx| {
                    this.app
                        .update(cx, |app, cx| app.move_to_account(thing.clone(), target, cx))
                });
                let refusal = moving.await;
                this.update(cx, |this, cx| this.count_move(thing, refusal.is_some(), cx));
                if let Some(why) = refusal {
                    return Err(why.into());
                }
            }
            let sent = this.update(cx, |this, cx| this.send_sign_out(account, cx));
            match sent {
                Some(answered) => answered
                    .await
                    .unwrap_or_else(|_| Err(crate::state::app::NOT_CONNECTED.to_string().into())),
                None => Err(BUSY.to_string().into()),
            }
        })
    }
}

/// Moving one thing to another Account, as the dialog asks it.
pub(crate) struct MoveModel {
    app: Entity<AppState>,
    thing: AccountThing,
    kind: MovedKind,
    from: AccountChoice,
    target: AccountChoice,
    refused: bool,
    #[cfg(any(test, feature = "ui-snapshots"))]
    fixture_refusal: Option<SharedString>,
}

impl MoveModel {
    /// The dialog for moving `thing`, a `kind` that lives in `from`, to the
    /// first other place.
    pub(crate) fn new(
        app: Entity<AppState>,
        thing: AccountThing,
        kind: MovedKind,
        from: AccountChoice,
        cx: &Context<'_, Self>,
    ) -> Self {
        let target = app
            .read(cx)
            .accounts()
            .others(from)
            .first()
            .copied()
            .unwrap_or(AccountChoice::ThisMachineOnly);
        Self {
            app,
            thing,
            kind,
            from,
            target,
            refused: false,
            #[cfg(any(test, feature = "ui-snapshots"))]
            fixture_refusal: None,
        }
    }

    pub(crate) const fn kind(&self) -> MovedKind {
        self.kind
    }

    pub(crate) const fn from(&self) -> AccountChoice {
        self.from
    }

    pub(crate) const fn target(&self) -> AccountChoice {
        self.target
    }

    /// Every place but where the thing lives.
    pub(crate) fn targets(&self, cx: &gpui::App) -> Vec<AccountChoice> {
        self.app.read(cx).accounts().others(self.from)
    }

    /// Whether the last submission was refused, for the retry title.
    pub(crate) const fn was_refused(&self) -> bool {
        self.refused
    }

    /// Chooses `target` for the next move using `cx`; retry state lasts until submission.
    pub(crate) fn set_target(&mut self, target: AccountChoice, cx: &mut Context<'_, Self>) {
        self.target = target;
        cx.notify();
    }

    /// Moves the thing. Answers whether it moved; a refusal is kept in
    /// the returned task. `cx` updates retry state.
    pub(crate) fn confirm(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        #[cfg(any(test, feature = "ui-snapshots"))]
        if let Some(why) = self.fixture_refusal.take() {
            self.refused = true;
            cx.notify();
            return Task::ready(Err(why));
        }
        let (thing, target) = (self.thing.clone(), self.target);
        let moving = self
            .app
            .update(cx, |app, cx| app.move_to_account(thing, target, cx));
        self.refused = false;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let refusal = moving.await;
            let refused = refusal.is_some();
            let outcome = refusal.map_or(Ok(true), |why| Err(why.into()));
            let _gone = this.update(cx, |this, cx| {
                this.refused = refused;
                cx.notify();
            });
            outcome
        })
    }

    /// Makes the next submission return `refusal`, so snapshots exercise the shell.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn refuse_next(&mut self, refusal: &str, cx: &mut Context<'_, Self>) {
        self.fixture_refusal = Some(refusal.into());
        cx.notify();
    }
}

#[cfg(test)]
pub(crate) mod tests;
