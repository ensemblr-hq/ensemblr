//! The rows an Account's card has for its keys (ADR 0098): the field that
//! unlocks an Account this Machine has no key for, right under its address,
//! and at the foot of the card the key's fingerprint and "Make a new
//! Recovery key…".

use concierge_client::AccountEntry;
use concierge_core::AccountId;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::InteractiveElement as _;
use gpui::{
    AnyElement, AppContext as _, Context, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::clipboard::Clipboard;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex};

use super::super::parts::{alert, row};
use super::{AccountPane, KEY_FIELD_WIDTH, confirm};
use crate::model::account::Action;
use crate::model::keys::{
    FINGERPRINT_LINE, KEY_PLACEHOLDER, RECOVERY_ROW_LINE, UNLOCK_LINE, fingerprint_groups,
};
use crate::words::tr;

/// How much wider than a Recovery key field the unlock field and its
/// button are.
const UNLOCK_BUTTON_ROOM: f32 = 84.;

impl AccountPane {
    /// Gives each Account this Machine has no key for a field of its own,
    /// and drops the fields of Accounts unlocked since.
    pub(super) fn follow_locked(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let locked: Vec<AccountId> = {
            let model = self.model.read(cx);
            model
                .status()
                .map(|status| {
                    status
                        .accounts
                        .iter()
                        .map(|account| account.account)
                        .filter(|account| model.is_locked(*account))
                        .collect()
                })
                .unwrap_or_default()
        };
        self.unlock.retain(|account, _| locked.contains(account));
        for account in locked {
            if self.unlock.contains_key(&account) {
                continue;
            }
            let field = cx.new(|cx| {
                InputState::new(window, cx).placeholder_following(window, cx, || KEY_PLACEHOLDER)
            });
            let subscription = cx.subscribe_in(
                &field,
                window,
                move |this, field, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => {
                        let text = field.read(cx).value().to_string();
                        this.model.update(cx, |model, cx| {
                            model.set_unlock_draft(account, text, cx);
                        });
                    }
                    InputEvent::PressEnter { .. } => {
                        this.model.update(cx, |model, cx| model.unlock(account, cx));
                    }
                    InputEvent::Focus | InputEvent::Blur => {}
                },
            );
            self.unlock.insert(account, (field, subscription));
        }
    }

    /// The row that unlocks `account` with its Recovery key, while this
    /// Machine has none. Why it is needed shows above it, in the daemon's
    /// words, with the Account's problems; a refusal shows under it.
    pub(super) fn unlock_row(
        &self,
        account: AccountId,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let (field, _) = self.unlock.get(&account)?;
        let busy = model.busy().is_some();
        let unlocking = model.busy() == Some(Action::Unlock(account));
        let unlock = Button::new(SharedString::from(format!("unlock-account-{account}")))
            .dense()
            .primary_action(model.can_unlock(account), cx)
            .label(if unlocking {
                tr("account-unlocking")
            } else {
                tr("account-unlock")
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.update(cx, |model, cx| model.unlock(account, cx));
            }));
        let control = h_flex()
            .gap_2()
            .w(px(KEY_FIELD_WIDTH + UNLOCK_BUTTON_ROOM))
            .max_w_full()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(field).dense().disabled(busy)),
            )
            .child(div().flex_none().child(unlock))
            .into_any_element();
        Some(row(
            tr("account-recovery-key"),
            Some(UNLOCK_LINE.into()),
            control,
            self.key_failure(account, cx),
            cx,
        ))
    }

    /// The rows at the foot of `account`'s card: the fingerprint, once
    /// there is one, and "Make a new Recovery key…" while this Machine has
    /// the key.
    pub(super) fn key_rows(
        &self,
        account: &AccountEntry,
        cx: &Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let model = self.model.read(cx);
        let Some(key) = model.key_of(account.account) else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        if !key.fingerprint.is_empty() {
            rows.push(row(
                tr("account-key-fingerprint"),
                Some(FINGERPRINT_LINE.into()),
                fingerprint(&key.fingerprint, account.account, cx),
                None,
                cx,
            ));
        }
        if !key.locked {
            let id = account.account;
            let making = model.busy() == Some(Action::NewRecoveryKey(id));
            let (asking, email) = (self.model.clone(), account.email.clone());
            let button = Button::new(SharedString::from(format!("new-recovery-key-{id}")))
                .probe(format!("new-recovery-key-{id}"))
                .dense()
                .outline()
                .label(if making {
                    tr("account-making-new-key")
                } else {
                    tr("account-make-new-key")
                })
                .disabled(model.busy().is_some())
                .on_click(move |_, window, cx| {
                    confirm::new_recovery_key(id, &email, asking.clone(), window, cx);
                });
            rows.push(row(
                tr("account-recovery-key"),
                Some(RECOVERY_ROW_LINE.into()),
                h_flex().max_w_full().child(button).into_any_element(),
                self.key_failure(id, cx),
                cx,
            ));
        }
        rows
    }

    /// Why the last request about `account`'s keys failed, inline.
    fn key_failure(&self, account: AccountId, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let failed = self.model.read(cx).key_failure(account)?;
        Some(alert(
            IconName::CircleAlert,
            cx.theme().danger,
            failed.message.clone(),
            cx,
        ))
    }
}

/// A fingerprint in the code font, wrapping between its groups in a narrow
/// pane, and a button that copies it whole.
pub(super) fn fingerprint(fingerprint: &str, account: AccountId, cx: &gpui::App) -> AnyElement {
    let groups = fingerprint_groups(fingerprint)
        .into_iter()
        .map(|group| div().flex_none().child(group));
    h_flex()
        .max_w_full()
        .gap_1()
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .gap_x_2()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .children(groups),
        )
        .child(
            div()
                .id("copy-fingerprint-tip")
                .flex_none()
                .child(
                    Clipboard::new(SharedString::from(format!("copy-fingerprint-{account}")))
                        .value(SharedString::from(fingerprint.to_owned())),
                )
                .tip(tr("account-copy-fingerprint")),
        )
        .into_any_element()
}
