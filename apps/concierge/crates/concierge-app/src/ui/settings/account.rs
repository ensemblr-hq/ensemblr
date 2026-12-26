//! The Accounts pane of Settings: this Machine's Accounts on Sync servers
//! (ADR 0065, 0070, 0097). With none it says what an Account is for and asks
//! for a server and an email address, then for the code the server mailed.
//! Signed in, each Account is a card with its Machines, each with a way to
//! sign it out; "Add an Account" opens the same steps below them, and the
//! Default Account says where new Chats start. Each card has a field for
//! the Account's Alias (ADR 0100). Every request's error shows
//! next to the button that made it. Signing in to an Account that exists
//! asks for its Recovery key too; an Account without its key asks for it on
//! its card, and a Recovery key waiting to be shown once takes the whole
//! pane until the user says they kept it (ADR 0098).

mod alias;
mod confirm;
mod keys;
mod machines;
mod recovery;

use ensemblr_lang::Msg;
use ensemblr_ui::parts::PrimaryAction as _;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use concierge_client::{AccountEntry, PendingSignIn};
use concierge_core::AccountId;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::parts::sections;
use super::parts::{
    Waiting, alert, alert_of, group, note, note_with_code, one_line_row, row, section, waiting,
};
use crate::model::account::{
    ACCOUNTS_LINE, Action, CODE_PLACEHOLDER, CODE_ROW_LINE, EMAIL_PLACEHOLDER, EMAIL_ROW_LINE,
    Failed, SERVER_PLACEHOLDER, SERVER_ROW_LINE, SIGN_IN_LINE, SIGNED_OUT_ELSEWHERE_LINE,
    SIGNED_OUT_LINE, asks_for_key, card_line, code_sent_line, new_account_line, sync_lines,
};
use crate::model::keys::{KEY_PLACEHOLDER, SIGN_IN_KEY_LINE};
use crate::state::account::{AccountModel, SignedIn};
use crate::ui::parts::now_ms;
use crate::ui::placement::open_sign_out;
use crate::words::{msg, tr, tr_with};

/// How wide a field is.
const FIELD_WIDTH: f32 = 300.;

/// What a failed sign-out says of the Machines under it while the Sync
/// server is silent: the failure already says it didn't answer.
const STALE_MACHINES: Msg = msg("account-stale-machines");

/// How wide a Recovery key field is: the whole key, 39 characters with its
/// dashes, shows without scrolling.
const KEY_FIELD_WIDTH: f32 = 380.;

/// How tall a Machine's row is at least, so the ones with a "Last seen" line
/// and the one without stand level.
const ROW_HEIGHT: f32 = 56.;

/// What the pane says while it has no status to show yet.
const WAITING: Waiting = Waiting {
    retry: "account-retry",
    failed: msg("account-waiting-failed"),
    loading: msg("account-waiting-loading"),
};

/// The pane.
pub(crate) struct AccountPane {
    model: Entity<AccountModel>,
    server: Entity<InputState>,
    email: Entity<InputState>,
    code: Entity<InputState>,
    /// The code step's Recovery key, for an Account that exists already.
    recovery_key: Entity<InputState>,
    /// The field on each card of an Account this Machine has no key for.
    unlock: BTreeMap<AccountId, (Entity<InputState>, Subscription)>,
    /// The Alias field on each signed-in Account's card.
    aliases: BTreeMap<AccountId, (Entity<InputState>, Subscription)>,
    /// Whether the sign-in form shows below the Accounts there are.
    adding: bool,
    /// The Accounts whose details show, when there are several: one card
    /// at a time says everything.
    open: BTreeSet<AccountId>,
    /// The Recovery key shown was copied a moment ago.
    copied: bool,
    clearing: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    /// Draws the pane again every minute, so "Last synced 5 min ago" moves
    /// on while the pane stays open.
    _clock: Task<()>,
}

/// How often "Last synced" is worded again.
const CLOCK: Duration = Duration::from_secs(60);

impl AccountPane {
    /// The pane over `model`, in `window`, built through `cx`.
    ///
    /// Its fields follow the model, so a code that was spent leaves its field
    /// empty, and the form that adds an Account closes once it is signed in.
    pub(crate) fn new(
        model: Entity<AccountModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let field = |placeholder: Msg, window: &mut Window, cx: &mut Context<'_, Self>| {
            cx.new(|cx| {
                InputState::new(window, cx).placeholder_following(window, cx, move || placeholder)
            })
        };
        let server = field(SERVER_PLACEHOLDER, window, cx);
        let email = field(EMAIL_PLACEHOLDER, window, cx);
        let code = field(CODE_PLACEHOLDER, window, cx);
        let recovery_key = field(KEY_PLACEHOLDER, window, cx);
        let mut subscriptions = vec![cx.observe_in(&model, window, |this, _, window, cx| {
            this.follow_locked(window, cx);
            this.follow_aliases(window, cx);
            this.show_drafts(window, cx);
            cx.notify();
        })];
        subscriptions.push(cx.subscribe(&model, |this, _, _: &SignedIn, cx| {
            this.adding = false;
            cx.notify();
        }));
        subscriptions.push(Self::follow(
            &server,
            AccountModel::set_server,
            AccountModel::send_code,
            window,
            cx,
        ));
        subscriptions.push(Self::follow(
            &email,
            AccountModel::set_email,
            AccountModel::send_code,
            window,
            cx,
        ));
        subscriptions.push(Self::follow(
            &code,
            AccountModel::set_code,
            AccountModel::sign_in,
            window,
            cx,
        ));
        subscriptions.push(Self::follow(
            &recovery_key,
            AccountModel::set_recovery_key,
            AccountModel::sign_in,
            window,
            cx,
        ));
        let mut this = Self {
            model,
            server,
            email,
            code,
            recovery_key,
            unlock: BTreeMap::new(),
            aliases: BTreeMap::new(),
            adding: false,
            open: BTreeSet::new(),
            copied: false,
            clearing: None,
            _subscriptions: subscriptions,
            _clock: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(CLOCK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        };
        this.follow_locked(window, cx);
        this.follow_aliases(window, cx);
        this.show_drafts(window, cx);
        this
    }

    /// Has the model take in what is typed in `field`, and act on Enter.
    fn follow(
        field: &Entity<InputState>,
        set: fn(&mut AccountModel, String, &mut Context<'_, AccountModel>),
        enter: fn(&mut AccountModel, &mut Context<'_, AccountModel>),
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        cx.subscribe_in(
            field,
            window,
            move |this, field, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    let text = field.read(cx).value().to_string();
                    this.model.update(cx, |model, cx| set(model, text, cx));
                }
                InputEvent::PressEnter { .. } => this.model.update(cx, enter),
                InputEvent::Focus | InputEvent::Blur => {}
            },
        )
    }

    /// Puts each draft into its field where the two differ.
    fn show_drafts(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let model = self.model.read(cx);
        let mut drafts = vec![
            (&self.server, model.server().to_owned()),
            (&self.email, model.email().to_owned()),
            (&self.code, model.code().to_owned()),
            (&self.recovery_key, model.recovery_key().to_owned()),
        ];
        drafts.extend(
            self.unlock
                .iter()
                .map(|(account, (field, _))| (field, model.unlock_draft(*account).to_owned())),
        );
        drafts.extend(
            self.aliases
                .iter()
                .map(|(account, (field, _))| (field, model.alias_draft(*account).to_owned())),
        );
        for (field, draft) in drafts {
            if field.read(cx).value() != draft.as_str() {
                field.update(cx, |field, cx| field.set_value(draft, window, cx));
            }
        }
    }

    /// `field` as the control of a row, no wider than the row when it goes
    /// under the label.
    fn control(field: &Entity<InputState>, busy: bool) -> AnyElement {
        Self::control_of(field, FIELD_WIDTH, busy)
    }

    /// `field` as a row's control `width` wide, no wider than the row.
    fn control_of(field: &Entity<InputState>, width: f32, busy: bool) -> AnyElement {
        div()
            .w(px(width))
            .max_w_full()
            .child(Input::new(field).dense().disabled(busy))
            .into_any_element()
    }

    /// Why the last request failed, when it was one of `actions`.
    fn failure(
        &self,
        cx: &Context<'_, Self>,
        shown: impl Fn(Action) -> bool,
    ) -> Option<AnyElement> {
        let failed = self.model.read(cx).failure()?;
        shown(failed.action).then(|| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                failed.message.clone(),
                cx,
            )
        })
    }

    /// The step before there is a code: the server and the address.
    fn signed_out(
        &self,
        notice: Option<&str>,
        has_accounts: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let fields = group(
            vec![
                row(
                    tr("account-sync-server"),
                    Some(SERVER_ROW_LINE.into()),
                    Self::control(&self.server, busy),
                    None,
                    cx,
                ),
                row(
                    tr("account-email"),
                    Some(EMAIL_ROW_LINE.into()),
                    Self::control(&self.email, busy),
                    None,
                    cx,
                ),
            ],
            cx,
        );
        let send = Button::new("send-account-code")
            .dense()
            .primary_action(model.can_send_code(), cx)
            .label(if model.busy() == Some(Action::SendCode) {
                tr("account-sending")
            } else {
                tr("account-send-code")
            })
            .on_click(cx.listener(|this, _, _, cx| this.model.update(cx, AccountModel::send_code)));
        let body = v_flex()
            .gap_3()
            .child(fields)
            .children(self.failure(cx, |action| {
                matches!(
                    action,
                    Action::SendCode | Action::SignIn | Action::UseAnotherAddress | Action::CancelSignIn
                )
            }))
            // A button in a stretched box centres itself, so it sits in a row.
            .child(h_flex().gap_2().child(send).children(has_accounts.then(|| {
                Button::new("cancel-add-account")
                    .dense()
                    .outline()
                    .label(tr("account-cancel"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.adding = false;
                        cx.notify();
                    }))
            })));
        sections()
            .text_color(cx.theme().foreground)
            .children((!has_accounts).then(|| note(SIGNED_OUT_LINE, cx)))
            .children(notice.filter(|_| !has_accounts).map(|notice| {
                alert(
                    IconName::Info,
                    cx.theme().muted_foreground,
                    notice.to_owned(),
                    cx,
                )
            }))
            .child(section(
                tr("account-sign-in"),
                Some(SIGN_IN_LINE.get()),
                body,
                cx,
            ))
            .into_any_element()
    }

    /// The step where the code is typed.
    fn code_sent(&self, pending: &PendingSignIn, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        // With a Recovery key to type too, the code's field takes the key
        // field's width, so the two start on one edge.
        let width = if asks_for_key(pending) {
            KEY_FIELD_WIDTH
        } else {
            FIELD_WIDTH
        };
        let mut rows = vec![row(
            tr("account-code"),
            Some(CODE_ROW_LINE.into()),
            Self::control_of(&self.code, width, busy),
            None,
            cx,
        )];
        if asks_for_key(pending) {
            rows.push(row(
                tr("account-recovery-key"),
                Some(SIGN_IN_KEY_LINE.into()),
                Self::control_of(&self.recovery_key, KEY_FIELD_WIDTH, busy),
                None,
                cx,
            ));
        }
        let fields = group(rows, cx);
        let sign_in = Button::new("sign-in-account")
            .dense()
            .primary_action(model.can_sign_in(), cx)
            .label(if model.busy() == Some(Action::SignIn) {
                tr("account-signing-in")
            } else {
                tr("account-sign-in-button")
            })
            .on_click(cx.listener(|this, _, _, cx| this.model.update(cx, AccountModel::sign_in)));
        let another = Button::new("use-another-address")
            .dense()
            .outline()
            .label(tr("account-use-another-address"))
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, AccountModel::use_another_address);
            }));
        let cancel = Button::new("cancel-account-sign-in")
            .dense()
            .outline()
            .label(tr("account-cancel"))
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.adding = false;
                this.model.update(cx, AccountModel::cancel_sign_in);
            }));
        let body = v_flex()
            .gap_3()
            .child(fields)
            .children(self.failure(cx, |action| {
                matches!(
                    action,
                    Action::SendCode
                        | Action::SignIn
                        | Action::UseAnotherAddress
                        | Action::CancelSignIn
                )
            }))
            .child(h_flex().gap_2().child(sign_in).child(another).child(cancel));
        sections()
            .text_color(cx.theme().foreground)
            .child(
                // On the headings' edge, inside the groups' padding.
                v_flex()
                    .gap_1()
                    .px(px(ensemblr_ui::space::CARD))
                    .child(note_with_code(&code_sent_line(pending), cx))
                    .children(new_account_line(pending).map(|line| note_with_code(&line, cx))),
            )
            .child(section(tr("account-enter-code"), None, body, cx))
            .into_any_element()
    }

    /// A sign-out the Sync server didn't hear, as one block: what failed,
    /// why, what else the server left unsaid, then Try again and Sign out
    /// on this Machine only.
    fn sign_out_failed(
        &self,
        account: &AccountEntry,
        id: AccountId,
        problems: &[String],
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let model = self.model.read(cx);
        let why = model.failure().map(|failed| failed.message.clone());
        let (app, retry, entry) = (model.app().clone(), self.model.clone(), account.clone());
        let forget = self.model.clone();
        let buttons = h_flex()
            .gap_2()
            .pt_1()
            .child(
                Button::new(SharedString::from(format!("retry-sign-out-{id}")))
                    .dense()
                    .outline()
                    .label(tr("account-try-again"))
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        open_sign_out(app.clone(), retry.clone(), &entry, window, cx);
                    }),
            )
            .child(
                Button::new(SharedString::from(format!("forget-account-{id}")))
                    .probe(format!("forget-account-{id}"))
                    .dense()
                    .outline()
                    .label(tr("account-sign-out-here-only"))
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        confirm::forget_here(id, forget.clone(), window, cx);
                    }),
            );
        let body = v_flex()
            .gap_1()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    // Where the user stands first, then why.
                    .child(tr("account-still-signed-in")),
            )
            .children(why.map(|why| note(why, cx)))
            // The server's silence is said once, in the failure; the list
            // below only needs dating.
            .children((!problems.is_empty()).then(|| note(STALE_MACHINES, cx)))
            .child(buttons);
        alert_of(IconName::CircleAlert, cx.theme().danger, body, cx)
    }

    /// One Account as a card: its address, its server and how syncing
    /// goes, "Sign out…", and its Machines under it, each other one with its
    /// own "Sign out".
    fn account_card(
        &self,
        account: &AccountEntry,
        several: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if account.signed_out_elsewhere {
            return self.signed_out_card(account, cx);
        }
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let id = account.account;
        let signing_out = matches!(
            model.busy(),
            Some(Action::SignOutThisMachine(busy_id) | Action::ForgetAccount(busy_id))
                if busy_id == id
        );
        let sign_out = Button::new(SharedString::from(format!("sign-out-this-machine-{id}")))
            .dense()
            .outline()
            .label(if signing_out {
                tr("account-signing-out")
            } else {
                tr("account-sign-out-ellipsis")
            })
            .disabled(busy)
            .on_click({
                let (app, model, entry) = (
                    self.model.read(cx).app().clone(),
                    self.model.clone(),
                    account.clone(),
                );
                move |_, window, cx| {
                    open_sign_out(app.clone(), model.clone(), &entry, window, cx);
                }
            });
        let failure = self.failure(cx, |action| {
            matches!(
                action,
                Action::SignOutThisMachine(failed) | Action::ForgetAccount(failed) if failed == id
            )
        });
        let lines = sync_lines(account, now_ms(cx));
        // A wrong Recovery key says why under its field, which tells the rest.
        let key_refused = self.model.read(cx).key_failure(id).is_some();
        let problems: Vec<String> = account
            .problem
            .iter()
            .filter(|_| !key_refused)
            .chain(lines.problem.iter())
            .cloned()
            .collect();
        // The server couldn't be told: one block says so, with why, and
        // offers to try again or to sign out here alone.
        let forgettable = model
            .failure()
            .and_then(Failed::forgettable)
            .filter(|forgettable| *forgettable == id);
        let below = if let Some(id) = forgettable {
            Some(self.sign_out_failed(account, id, &problems, busy, cx))
        } else {
            let problems = problems
                .into_iter()
                .map(|problem| alert(IconName::TriangleAlert, cx.theme().warning, problem, cx));
            let shown: Vec<AnyElement> = problems.chain(failure).collect();
            (!shown.is_empty()).then(|| v_flex().gap_2().children(shown).into_any_element())
        };
        let open = !several || self.open.contains(&id);
        let controls = h_flex()
            .gap_2()
            .children(several.then(|| Self::details_toggle(id, open, cx)))
            .child(sign_out);
        let header = one_line_row(
            account.email.clone(),
            Some(card_line(account, now_ms(cx)).into()),
            controls.into_any_element(),
            below,
            cx,
        );
        let mut rows = vec![header];
        // A locked Account's Recovery key field stays in view: it is what
        // the Account needs.
        rows.extend(self.unlock_row(id, cx));
        if open {
            rows.extend(self.alias_row(id, cx));
            rows.extend(self.machines(id, &account.machines, busy, cx));
            rows.extend(self.key_rows(account, cx));
        }
        group(rows, cx)
            .text_color(cx.theme().foreground)
            .into_any_element()
    }
}

impl AccountPane {
    /// "Details", which shows or hides `id`'s Alias, Machines and key.
    fn details_toggle(id: AccountId, open: bool, cx: &Context<'_, Self>) -> Button {
        Button::new(SharedString::from(format!("account-details-{id}")))
            .probe(format!("account-details-{id}"))
            .dense()
            .ghost()
            .icon(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .label(tr("account-details"))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&id) {
                    this.open.insert(id);
                }
                cx.notify();
            }))
    }
}

impl AccountPane {
    /// The card of an Account another Machine or the server's operator
    /// signed this Machine out of (ADR 0097): "Sign in again", which takes
    /// its things up where they stopped, and "Remove from this Machine",
    /// which the daemon refuses, saying what would be lost, while changes
    /// never reached the server; "Remove anyway" then asks first.
    #[expect(
        clippy::too_many_lines,
        reason = "one card: its buttons and their wording belong together"
    )]
    fn signed_out_card(&self, account: &AccountEntry, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let id = account.account;
        let again = Button::new(SharedString::from(format!("sign-in-again-{id}")))
            .dense()
            .primary_action(!busy, cx)
            .label(tr("account-sign-in-again"))
            .on_click({
                let (server, email) = (account.server.clone(), account.email.clone());
                // The fields follow the model, so a refusal shows beside them.
                cx.listener(move |this, _, _, cx| {
                    this.adding = true;
                    let (server, email) = (server.clone(), email.clone());
                    this.model
                        .update(cx, |model, cx| model.sign_in_again(server, email, cx));
                })
            });
        let removing = matches!(
            model.busy(),
            Some(Action::SignOutThisMachine(busy_id) | Action::ForgetAccount(busy_id))
                if busy_id == id
        );
        let remove = Button::new(SharedString::from(format!("remove-account-{id}")))
            .dense()
            .outline()
            .label(if removing {
                tr("account-removing")
            } else {
                tr("account-remove-from-machine")
            })
            .disabled(busy)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model
                    .update(cx, |model, cx| model.sign_out_this_machine(id, cx));
            }));
        // Refused for changes the server never got: one removal still, the
        // one that confirms what it loses.
        let anyway = model
            .failure()
            .and_then(Failed::forgettable)
            .filter(|forgettable| *forgettable == id)
            .map(|id| {
                let (model, email) = (self.model.clone(), account.email.clone());
                Button::new(SharedString::from(format!("remove-anyway-{id}")))
                    .probe(format!("remove-anyway-{id}"))
                    .dense()
                    .outline()
                    .label(tr("account-remove-anyway"))
                    .disabled(busy)
                    .on_click(move |_, window, cx| {
                        confirm::remove_here(id, &email, model.clone(), window, cx);
                    })
            });
        // Why the last removal was refused, if it was: it says what removing
        // now would lose.
        let refused = model
            .failure()
            .filter(|failed| {
                matches!(
                    failed.action,
                    Action::SignOutThisMachine(failed) | Action::ForgetAccount(failed) if failed == id
                )
            })
            .map(|failed| failed.message.clone());
        let unsent = sync_lines(account, now_ms(cx)).unsent;
        let actions = h_flex()
            .flex_wrap()
            .gap_2()
            .child(again)
            .map(|row| match anyway {
                Some(anyway) => row.child(anyway),
                None => row.child(remove),
            });
        // One notice: what happened and what is at stake in its title, then
        // the one explanation that matters, then the two ways out.
        let at_stake = unsent.is_some() || refused.is_some();
        let title = match &unsent {
            Some(unsent) => tr_with(
                "account-signed-out-elsewhere-unsent",
                &[("unsent", unsent.as_str().into())],
            ),
            None => tr("account-signed-out-elsewhere").to_owned(),
        };
        let body = v_flex()
            .gap_1()
            .child(div().font_weight(FontWeight::MEDIUM).child(title))
            .child(note(
                refused.unwrap_or_else(|| SIGNED_OUT_ELSEWHERE_LINE.to_string()),
                cx,
            ));
        let notice = if at_stake {
            alert_of(IconName::TriangleAlert, cx.theme().warning, body, cx)
        } else {
            alert_of(IconName::Info, cx.theme().muted_foreground, body, cx)
        };
        let below = v_flex()
            .gap_2()
            .child(notice)
            .child(actions)
            .into_any_element();
        let header = one_line_row(
            account.email.clone(),
            Some(card_line(account, now_ms(cx)).into()),
            div().into_any_element(),
            Some(below),
            cx,
        );
        group(vec![header], cx)
            .text_color(cx.theme().foreground)
            .into_any_element()
    }
}

impl Render for AccountPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(status) = self.model.read(cx).status().cloned() else {
            return v_flex()
                .w_full()
                .child(waiting(&self.model, &WAITING, cx))
                .into_any_element();
        };
        if let Some(screen) = self.recovery_screen(&status, cx) {
            return screen;
        }
        let has_accounts = !status.accounts.is_empty();
        match (&status.signing_in, has_accounts) {
            (None, false) => return self.signed_out(status.notice.as_deref(), false, cx),
            (Some(pending), false) => return self.code_sent(pending, cx),
            _ => {}
        }
        let add = if let Some(pending) = &status.signing_in {
            self.code_sent(pending, cx)
        } else if self.adding {
            self.signed_out(None, true, cx)
        } else {
            let adding = cx.listener(|this, _, _, cx| {
                this.adding = true;
                cx.notify();
            });
            h_flex()
                .child(
                    Button::new("add-account")
                        .dense()
                        .outline()
                        .icon(IconName::Plus)
                        .label(tr("account-add-account"))
                        .on_click(adding),
                )
                .into_any_element()
        };
        let several = status.accounts.len() > 1;
        let cards: Vec<AnyElement> = status
            .accounts
            .iter()
            .map(|account| self.account_card(account, several, cx))
            .collect();
        // A card signed out elsewhere says so where its buttons are, so the
        // notice that announced it would say it twice.
        // So does a locked one, beside its Recovery key field.
        let model = self.model.read(cx);
        let notice = status.notice.filter(|_| {
            !status.accounts.iter().any(|account| {
                account.signed_out_elsewhere
                    || model.key_of(account.account).is_some_and(|key| key.locked)
            })
        });
        sections()
            .children(
                notice.map(|notice| alert(IconName::Info, cx.theme().muted_foreground, notice, cx)),
            )
            .child(self.default_account(cx))
            .child(section(
                tr("account-accounts"),
                Some(ACCOUNTS_LINE.get()),
                v_flex().gap_3().children(cards),
                cx,
            ))
            .child(add)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
