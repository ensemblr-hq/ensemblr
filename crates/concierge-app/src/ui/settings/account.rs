//! The Account pane of Settings: this Machine's Account on a Sync server
//! (ADR 0065, ADR 0070). Signed out it asks for the server and an email
//! address, then for the code the server mailed; signed in it lists the
//! Account's Machines, each with a way to sign it out. Every request's
//! error shows next to the button that made it.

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

use super::parts::{Waiting, alert, group, note, note_with_code, row, section, waiting};
use crate::model::account::{
    Action, CODE_PLACEHOLDER, CODE_ROW_LINE, EMAIL_PLACEHOLDER, EMAIL_ROW_LINE, Failed,
    MACHINES_LINE, MachineRow, NO_MACHINES, SERVER_PLACEHOLDER, SERVER_ROW_LINE, SIGN_IN_LINE,
    SIGN_OUT_LINE, SIGNED_OUT_LINE, code_sent_line, machine_rows, new_account_line, signed_in_line,
    sync_lines,
};
use crate::state::account::AccountModel;
use crate::ui::parts::now_ms;

/// How syncing goes: when it last worked and how much waits to be sent,
/// quietly, and why it is stuck, as a warning. Nothing for what the daemon
/// hasn't said.
fn sync_status(account: &AccountEntry, cx: &gpui::App) -> AnyElement {
    let lines = sync_lines(account, now_ms());
    v_flex()
        .gap_1()
        .children(lines.synced.map(|line| note(line, cx)))
        .children(lines.unsent.map(|line| note(line, cx)))
        .children(
            lines
                .problem
                .map(|problem| alert(IconName::TriangleAlert, cx.theme().warning, problem, cx)),
        )
        .into_any_element()
}

/// How wide a field is.
const FIELD_WIDTH: f32 = 300.;

/// How tall a Machine's row is at least, so the ones with a "Last seen" line
/// and the one without stand level.
const ROW_HEIGHT: f32 = 56.;

/// What the pane says while it has no status to show yet.
const WAITING: Waiting = Waiting {
    retry: "account-retry",
    failed: "Couldn't read this Machine's Account",
    loading: "Reading this Machine's Account…",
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

    /// The Account's Machines and the way to sign this one out.
    fn signed_in(&self, account: &AccountEntry, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.read(cx);
        let busy = model.busy().is_some();
        let rows = machine_rows(&account.machines, now_ms());
        let rows: Vec<AnyElement> = if rows.is_empty() {
            vec![
                div()
                    .px_3()
                    .py_2p5()
                    .child(note(NO_MACHINES, cx))
                    .into_any_element(),
            ]
        } else {
            rows.iter()
                .map(|machine| self.machine_row(account.account, machine, busy, cx))
                .collect()
        };
        let sign_out = Button::new(SharedString::from(format!(
            "sign-out-this-machine-{}",
            account.account
        )))
        .small()
        .outline()
        .label(
            if matches!(
                model.busy(),
                Some(Action::SignOutThisMachine(id) | Action::ForgetAccount(id))
                    if id == account.account
            ) {
                "Signing out…"
            } else {
                "Sign this Machine out"
            },
        )
        .disabled(busy)
        .on_click({
            let (model, id) = (self.model.clone(), account.account);
            move |_, window, cx| confirm::sign_out_this_machine(id, model.clone(), window, cx)
        });
        // The server couldn't be told: this Machine can still be forgotten
        // here, if the user accepts what that leaves behind.
        let forget = model
            .failure()
            .and_then(Failed::forgettable)
            .filter(|id| *id == account.account)
            .map(|id| {
                let model = self.model.clone();
                h_flex().child(
                    Button::new(SharedString::from(format!("forget-account-{id}")))
                        .small()
                        .outline()
                        .label("Sign out here only")
                        .disabled(busy)
                        .on_click(move |_, window, cx| {
                            confirm::forget_here(id, model.clone(), window, cx);
                        }),
                )
            });
        let failure = self.failure(cx, |action| {
            matches!(
                action,
                Action::SignOutThisMachine(id) | Action::ForgetAccount(id) if id == account.account
            )
        });
        let below = (failure.is_some() || forget.is_some()).then(|| {
            v_flex()
                .gap_2()
                .children(failure)
                .children(forget)
                .into_any_element()
        });
        let this_machine = group(
            vec![row(
                "This Machine",
                Some(SIGN_OUT_LINE.into()),
                sign_out.into_any_element(),
                below,
                cx,
            )],
            cx,
        );
        v_flex()
            .w_full()
            .gap_8()
            .text_color(cx.theme().foreground)
            .child(note_with_code(&signed_in_line(account), cx))
            .child(sync_status(account, cx))
            .children(account.problem.as_ref().map(|problem| {
                alert(
                    IconName::TriangleAlert,
                    cx.theme().warning,
                    problem.clone(),
                    cx,
                )
            }))
            .child(section(
                "Machines",
                Some(MACHINES_LINE),
                group(rows, cx),
                cx,
            ))
            .child(section("Sign out", None, this_machine, cx))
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
                        .primary()
                        .label("Add an Account")
                        .on_click(adding),
                )
                .into_any_element()
        };
        v_flex()
            .w_full()
            .gap_8()
            .children(
                status
                    .notice
                    .map(|notice| alert(IconName::Info, cx.theme().muted_foreground, notice, cx)),
            )
            .children(
                status
                    .accounts
                    .iter()
                    .map(|account| self.signed_in(account, cx)),
            )
            .child(add)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
