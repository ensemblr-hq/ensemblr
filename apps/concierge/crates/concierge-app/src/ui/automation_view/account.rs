//! Which Account a new Automation outside a Project goes in (ADR 0097),
//! with the Default Account picked. Shown only while it is new and the
//! Machine has an Account to choose; a saved one moves from its menu in the
//! sidebar, and one in a Project lives where the Project does.

use gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _, div};

use super::AutomationView;
use crate::ui::settings::choices::{Pick, picker};
use crate::ui::settings::parts::{group, row, section};
use crate::words::{msg, tr};
use ensemblr_lang::Msg;

/// What the Account row says.
const ACCOUNT_LINE: Msg = msg("automations-account-line");

impl AutomationView {
    /// The Account row, or `None` when there is nothing to choose here.
    pub(super) fn account_section(
        &self,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let model = self.model.read(cx);
        if !model.asks_account(cx) {
            return None;
        }
        let accounts = self.app.read(cx).accounts().clone();
        let current = model.account(cx);
        let choices = accounts.choices();
        let picks = choices
            .iter()
            .map(|&choice| Pick {
                label: accounts.name(choice).into(),
                detail: accounts.detail(choice).into(),
                checked: choice == current,
            })
            .collect();
        let chooser = self.model.clone();
        let control = div()
            .max_w_full()
            .child(picker(
                "automation-account",
                accounts.name(current),
                !editable,
                picks,
                move |index, _, cx| {
                    if let Some(&choice) = choices.get(index) {
                        chooser.update(cx, |model, cx| model.set_account(choice, cx));
                    }
                },
            ))
            .into_any_element();
        let rows = vec![row(
            tr("automations-account-title"),
            Some(ACCOUNT_LINE.into()),
            control,
            None,
            cx,
        )];
        Some(section(tr("automations-account-title"), None, group(rows, cx), cx).into_any_element())
    }
}
