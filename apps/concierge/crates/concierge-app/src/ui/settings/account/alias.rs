//! The Alias row of an Account's card (ADR 0100): a field, with the email
//! address as its placeholder, that saves when the user presses Enter or
//! leaves it.

use concierge_core::AccountId;
use gpui::{AnyElement, AppContext as _, Context, Window};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{ActiveTheme as _, IconName};

use super::super::parts::{alert, row};
use super::AccountPane;
use crate::model::account::ALIAS_ROW_LINE;
use crate::words::tr;

impl AccountPane {
    /// Gives each signed-in Account an Alias field of its own, and drops
    /// the fields of Accounts gone since.
    pub(super) fn follow_aliases(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let accounts: Vec<(AccountId, String)> = self
            .model
            .read(cx)
            .status()
            .map(|status| {
                status
                    .accounts
                    .iter()
                    .filter(|entry| !entry.signed_out_elsewhere)
                    .map(|entry| (entry.account, entry.email.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.aliases
            .retain(|account, _| accounts.iter().any(|(id, _)| id == account));
        for (account, email) in accounts {
            if self.aliases.contains_key(&account) {
                continue;
            }
            let field = cx.new(|cx| InputState::new(window, cx).placeholder(email));
            let subscription = cx.subscribe_in(
                &field,
                window,
                move |this, field, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => {
                        let text = field.read(cx).value().to_string();
                        this.model.update(cx, |model, cx| {
                            model.set_alias_draft(account, text, cx);
                        });
                    }
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.model
                            .update(cx, |model, cx| model.save_alias(account, cx));
                    }
                    InputEvent::Focus => {}
                },
            );
            self.aliases.insert(account, (field, subscription));
        }
    }

    /// The row that names `account` on this Machine, with why the last
    /// change to it failed under it.
    pub(super) fn alias_row(
        &self,
        account: AccountId,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let (field, _) = self.aliases.get(&account)?;
        let model = self.model.read(cx);
        let failure = model.alias_failure(account).map(|failed| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                failed.message.clone(),
                cx,
            )
        });
        Some(row(
            tr("account-alias"),
            Some(ALIAS_ROW_LINE.into()),
            Self::control(field, model.busy().is_some()),
            failure,
            cx,
        ))
    }
}
