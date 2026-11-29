//! An Account card's Machines, each other one with "Sign out", and the
//! Default Account row under the cards (ADR 0065, 0097).

use concierge_core::AccountId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::probe::Probe as _;
use gpui::{
    AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::super::choices::{Pick, picker};
use super::super::parts::{group, note, row};
use super::{AccountPane, ROW_HEIGHT, confirm};
use crate::model::account::{Action, DEFAULT_ACCOUNT_LINE, MachineRow, NO_MACHINES, machine_rows};
use crate::ui::parts::now_ms;
use crate::words::tr;

impl AccountPane {
    /// The rows of `account`'s Machines, or a line saying there are none
    /// listed.
    pub(super) fn machines(
        &self,
        account: AccountId,
        machines: &[concierge_client::AccountMachine],
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let machines = machine_rows(machines, now_ms(cx));
        if machines.is_empty() {
            return vec![
                div()
                    .px_4()
                    .py_3()
                    .child(note(NO_MACHINES, cx))
                    .into_any_element(),
            ];
        }
        machines
            .iter()
            .map(|machine| self.machine_row(account, machine, busy, cx))
            .collect()
    }

    /// The Default Account: where new Chats and Tasks outside a Project
    /// start. It shows once there is an Account to choose.
    pub(super) fn default_account(&self, cx: &Context<'_, Self>) -> AnyElement {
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
            tr("account-saving").to_owned()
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
                tr("account-default-account"),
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
                .px_2()
                .py_1()
                .rounded(theme.radius * 0.5)
                .border_1()
                .border_color(theme.border)
                .bg(theme.secondary)
                .text_small()
                .text_color(theme.secondary_foreground)
                .flex_none()
                .child(tr("account-this-machine"))
        });
        let signing_out = self.model.read(cx).busy() == Some(Action::SignOutMachine(machine.id));
        let sign_out = (!machine.this).then(|| {
            let (model, id, name) = (self.model.clone(), machine.id, machine.name.clone());
            Button::new(SharedString::from(format!("sign-out-machine-{id}")))
                .probe(format!("sign-out-machine-{id}"))
                .dense()
                .outline()
                .label(if signing_out {
                    tr("account-signing-out")
                } else {
                    tr("account-sign-out-machine")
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
                    .px_4()
                    .py_2()
                    .min_h(px(ROW_HEIGHT))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .gap_2()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_body()
                                            .font_weight(gpui::FontWeight::MEDIUM)
                                            .child(machine.name.clone()),
                                    )
                                    .children(tag),
                            )
                            .children(machine.seen.clone().map(|seen| note(seen, cx))),
                    )
                    .children(sign_out),
            )
            .children(failure.map(|failure| div().px_4().pb_2().child(failure)))
            .into_any_element()
    }
}
