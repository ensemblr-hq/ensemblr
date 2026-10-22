//! The Accounts pane of Settings: this Machine's Accounts on Sync servers
//! (ADR 0065, 0070, 0097). With none it says what an Account is for and asks
//! for a server and an email address, then for the code the server mailed.
//! Signed in, each Account is a card with its Machines, each with a way to
//! sign it out; "Add an Account" opens the same steps below them, and the
//! Default Account says where new Chats start. Every request's error shows
//! next to the button that made it.

mod confirm;

use std::time::Duration;

use concierge_client::{AccountEntry, PendingSignIn};
use concierge_core::AccountId;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Task, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};

use super::choices::{Pick, picker};
use super::parts::{Waiting, alert, group, note, note_with_code, row, section, waiting};
use crate::model::account::{
    ACCOUNTS_LINE, Action, CODE_PLACEHOLDER, CODE_ROW_LINE, DEFAULT_ACCOUNT_LINE,
    EMAIL_PLACEHOLDER, EMAIL_ROW_LINE, Failed, MachineRow, NO_MACHINES, SERVER_PLACEHOLDER,
    SERVER_ROW_LINE, SIGN_IN_LINE, SIGNED_OUT_LINE, card_line, code_sent_line, machine_rows,
    new_account_line, sync_lines,
};
use crate::state::account::AccountModel;
use crate::ui::parts::now_ms;
use crate::ui::placement::open_sign_out;

/// How wide a field is.
const FIELD_WIDTH: f32 = 300.;

/// How tall a Machine's row is at least, so the ones with a "Last seen" line
/// and the one without stand level.
const ROW_HEIGHT: f32 = 56.;

/// What the pane says while it has no status to show yet.
const WAITING: Waiting = Waiting {
    retry: "account-retry",
    failed: "Couldn't read this Machine's Accounts",
    loading: "Reading this Machine's Accounts…",
};

/// The pane.
pub(crate) struct AccountPane {
    model: Entity<AccountModel>,
    server: Entity<InputState>,
    email: Entity<InputState>,
    code: Entity<InputState>,
    /// Whether the sign-in form shows below the Accounts there are.
    adding: bool,
    _subscriptions: Vec<Subscription>,
    /// Draws the pane again every minute, so "Last synced 5 min ago" moves
    /// on while the pane stays open.
    _clock: Task<()>,
}

/// How often "Last synced" is worded again.
const CLOCK: Duration = Duration::from_secs(60);

impl AccountPane {
    pub(crate) fn new(
        model: Entity<AccountModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let field = |placeholder: &'static str, window: &mut Window, cx: &mut Context<'_, Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let server = field(SERVER_PLACEHOLDER, window, cx);
        let email = field(EMAIL_PLACEHOLDER, window, cx);
        let code = field(CODE_PLACEHOLDER, window, cx);
        // The fields follow the model, so a code that was spent leaves its
        // field empty.
        let mut subscriptions = vec![cx.observe_in(&model, window, |this, _, window, cx| {
            this.show_drafts(window, cx);
            cx.notify();
        })];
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
        Self {
            model,
            server,
            email,
            code,
            adding: false,
            _subscriptions: subscriptions,
            _clock: cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(CLOCK).await;
                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        break;
                    }
                }
            }),
        }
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
        let drafts = [
            (&self.server, model.server().to_owned()),
            (&self.email, model.email().to_owned()),
            (&self.code, model.code().to_owned()),
        ];
        for (field, draft) in drafts {
            if field.read(cx).value() != draft.as_str() {
                field.update(cx, |field, cx| field.set_value(draft, window, cx));
            }
        }
    }

    /// `field` as the control of a row, no wider than the row when it goes
    /// under the label.
    fn control(field: &Entity<InputState>, busy: bool) -> AnyElement {
        div()
            .w(px(FIELD_WIDTH))
            .max_w_full()
            .child(Input::new(field).small().disabled(busy))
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
                    "Sync server",
                    Some(SERVER_ROW_LINE.into()),
                    Self::control(&self.server, busy),
                    None,
                    cx,
                ),
                row(
                    "Email",
                    Some(EMAIL_ROW_LINE.into()),
                    Self::control(&self.email, busy),
                    None,
                    cx,
                ),
            ],
            cx,
        );
        let send = Button::new("send-account-code")
            .small()
            .primary()
            .label(if model.busy() == Some(Action::SendCode) {
                "Sending…"
            } else {
                "Send code"
            })
            .disabled(!model.can_send_code())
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
                    .small()
                    .outline()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.adding = false;
                        cx.notify();
                    }))
            })));
        v_flex()
            .w_full()
            .gap_8()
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
            .child(section("Sign in", Some(SIGN_IN_LINE), body, cx))
            .into_any_element()
    }

    /// The step where the code is typed.
    fn code_sent(&self, pending: &PendingSignIn, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let fields = group(
            vec![row(
                "Code",
                Some(CODE_ROW_LINE.into()),
                Self::control(&self.code, busy),
                None,
                cx,
            )],
            cx,
        );
        let sign_in = Button::new("sign-in-account")
            .small()
            .primary()
            .label(if model.busy() == Some(Action::SignIn) {
                "Signing in…"
            } else {
                "Sign in"
            })
            .disabled(!model.can_sign_in())
            .on_click(cx.listener(|this, _, _, cx| this.model.update(cx, AccountModel::sign_in)));
        let another = Button::new("use-another-address")
            .small()
            .outline()
            .label("Use another address")
            .disabled(busy)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, AccountModel::use_another_address);
            }));
        let cancel = Button::new("cancel-account-sign-in")
            .small()
            .outline()
            .label("Cancel")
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
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .gap_1()
                    .child(note_with_code(&code_sent_line(pending), cx))
                    .children(new_account_line(pending).map(|line| note_with_code(&line, cx))),
            )
            .child(section("Enter the code", None, body, cx))
            .into_any_element()
    }

    /// One Account as a card: its address, its server and how syncing
    /// goes, "Sign out…", and its Machines under it, each other one with its
    /// own "Sign out".
    fn account_card(&self, account: &AccountEntry, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let id = account.account;
        let signing_out = matches!(
            model.busy(),
            Some(Action::SignOutThisMachine(busy_id) | Action::ForgetAccount(busy_id))
                if busy_id == id
        );
        let sign_out = Button::new(SharedString::from(format!("sign-out-this-machine-{id}")))
            .small()
            .outline()
            .label(if signing_out {
                "Signing out…"
            } else {
                "Sign out…"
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
        // The server couldn't be told: this Machine can still be forgotten
        // here, if the user accepts what that leaves behind.
        let forget = model
            .failure()
            .and_then(Failed::forgettable)
            .filter(|forgettable| *forgettable == id)
            .map(|id| {
                let model = self.model.clone();
                h_flex().child(
                    Button::new(SharedString::from(format!("forget-account-{id}")))
                        .small()
                        .outline()
                        .label("Sign out on this Machine only")
                        .disabled(busy)
                        .on_click(move |_, window, cx| {
                            confirm::forget_here(id, model.clone(), window, cx);
                        }),
                )
            });
        let failure = self.failure(cx, |action| {
            matches!(
                action,
                Action::SignOutThisMachine(failed) | Action::ForgetAccount(failed) if failed == id
            )
        });
        let lines = sync_lines(account, now_ms());
        let problems: Vec<AnyElement> = account
            .problem
            .iter()
            .chain(lines.problem.iter())
            .map(|problem| {
                alert(
                    IconName::TriangleAlert,
                    cx.theme().warning,
                    problem.clone(),
                    cx,
                )
            })
            .collect();
        let below = (!problems.is_empty() || failure.is_some() || forget.is_some()).then(|| {
            v_flex()
                .gap_2()
                .children(problems)
                .children(failure)
                .children(forget)
                .into_any_element()
        });
        let header = row(
            account.email.clone(),
            Some(card_line(account, now_ms()).into()),
            sign_out.into_any_element(),
            below,
            cx,
        );
        let machines = machine_rows(&account.machines, now_ms());
        let mut rows = vec![header];
        if machines.is_empty() {
            rows.push(
                div()
                    .px_3()
                    .py_2p5()
                    .child(note(NO_MACHINES, cx))
                    .into_any_element(),
            );
        } else {
            rows.extend(
                machines
                    .iter()
                    .map(|machine| self.machine_row(id, machine, busy, cx)),
            );
        }
        group(rows, cx)
            .text_color(cx.theme().foreground)
            .into_any_element()
    }

    /// The Default Account: where new Chats and Tasks outside a Project
    /// start. It shows once there is an Account to choose.
    fn default_account(&self, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let accounts = model.app().read(cx).accounts().clone();
        let current = accounts.default_choice();
        let choices = accounts.choices();
        let picks = choices
            .iter()
            .map(|&choice| Pick {
                label: accounts.name(choice).into(),
                detail: accounts.detail(choice).into(),
                checked: choice == current,
            })
            .collect();
        let shown = if model.busy() == Some(Action::SetDefaultAccount) {
            "Saving…".to_owned()
        } else {
            accounts.name(current)
        };
        let chooser = self.model.clone();
        let control = div()
            .max_w_full()
            .child(picker(
                "default-account",
                shown,
                model.busy().is_some(),
                picks,
                move |index, _, cx| {
                    if let Some(&choice) = choices.get(index) {
                        chooser.update(cx, |model, cx| model.set_default_account(choice, cx));
                    }
                },
            ))
            .into_any_element();
        let failure = self.failure(cx, |action| action == Action::SetDefaultAccount);
        group(
            vec![row(
                "Default Account",
                Some(DEFAULT_ACCOUNT_LINE.into()),
                control,
                failure,
                cx,
            )],
            cx,
        )
        .text_color(cx.theme().foreground)
        .into_any_element()
    }

    /// One Machine: its name, whether it is this one or when it was last
    /// seen, and a way to sign it out unless it is this one.
    fn machine_row(
        &self,
        account: AccountId,
        machine: &MachineRow,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let tag = machine.this.then(|| {
            div()
                .px_1p5()
                .py_0p5()
                .rounded(theme.radius * 0.5)
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .text_xs()
                .text_color(theme.secondary_foreground)
                .flex_none()
                .child("This Machine")
        });
        let signing_out = self.model.read(cx).busy() == Some(Action::SignOutMachine(machine.id));
        let sign_out = (!machine.this).then(|| {
            let (model, id, name) = (self.model.clone(), machine.id, machine.name.clone());
            Button::new(SharedString::from(format!("sign-out-machine-{id}")))
                .xsmall()
                .outline()
                .label(if signing_out {
                    "Signing out…"
                } else {
                    "Sign out"
                })
                .disabled(busy)
                .on_click(move |_, window, cx| {
                    confirm::sign_out_machine(name.clone(), account, id, model.clone(), window, cx);
                })
        });
        let failure = self.failure(cx, |action| action == Action::SignOutMachine(machine.id));
        v_flex()
            .child(
                h_flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .min_h(px(ROW_HEIGHT))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(machine.name.clone()),
                                    )
                                    .children(tag),
                            )
                            .children(machine.seen.clone().map(|seen| note(seen, cx))),
                    )
                    .children(sign_out),
            )
            .children(failure.map(|failure| div().px_3().pb_2().child(failure)))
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
                        .small()
                        .outline()
                        .icon(IconName::Plus)
                        .label("Add an Account")
                        .on_click(adding),
                )
                .into_any_element()
        };
        let cards: Vec<AnyElement> = status
            .accounts
            .iter()
            .map(|account| self.account_card(account, cx))
            .collect();
        v_flex()
            .w_full()
            .gap_8()
            .children(
                status
                    .notice
                    .map(|notice| alert(IconName::Info, cx.theme().muted_foreground, notice, cx)),
            )
            .child(section(
                "Accounts",
                Some(ACCOUNTS_LINE),
                v_flex().gap_3().children(cards),
                cx,
            ))
            .child(add)
            .child(self.default_account(cx))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
