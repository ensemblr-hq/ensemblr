//! Where each Run happens: a switch for every Machine at once, and one for
//! each Machine of the Account (ADR 0092). Shown while this Machine is
//! signed in to an Account, as there is nothing to pick from otherwise.

use std::iter;

use gpui::{AnyElement, Context, IntoElement as _, ParentElement as _, Styled as _};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, v_flex};

use super::{AutomationView, field_error};
use crate::model::automations::AutomationDraft;
use crate::model::automations::form::Field;
use crate::model::automations::machines::machine_rows;
use crate::ui::settings::parts::{dimmable_row, group, row, section};

/// What the switch for every Machine says under it.
const EVERY_NOTE: &str = "Each Machine signed in to the Account runs it, those that sign in \
                          later too. Each one fires the Trigger on its own.";

impl AutomationView {
    /// The Machines its Runs happen on, or `None` while there is no
    /// Account to pick them from.
    pub(super) fn machines_section(
        &self,
        draft: &AutomationDraft,
        editable: bool,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let account = model.account_machines();
        if account.is_empty() {
            return None;
        }
        let every = draft.on_every_machine();
        let error = model
            .field_error(Field::Machines)
            .map(|error| field_error(error.to_string(), cx.theme().danger));
        let every_switch = {
            let model = self.model.clone();
            Switch::new("automation-every-machine")
                .checked(every)
                .disabled(!editable)
                .on_click(move |on, _, cx| {
                    let on = *on;
                    model.update(cx, |model, cx| model.switch_every_machine(on, cx));
                })
        };
        let every_row = row(
            "Every Machine",
            Some(EVERY_NOTE.into()),
            every_switch.into_any_element(),
            None,
            cx,
        );
        let switches =
            machine_rows(draft, account)
                .into_iter()
                .enumerate()
                .map(|(index, machine)| {
                    let model = self.model.clone();
                    let id = machine.id;
                    let switch = Switch::new(("automation-machine", index))
                        .checked(machine.on)
                        .disabled(!editable || every)
                        .on_click(move |on, _, cx| {
                            let on = *on;
                            model.update(cx, |model, cx| model.switch_machine(id, on, cx));
                        });
                    dimmable_row(
                        machine.name,
                        machine.note.map(Into::into),
                        switch.into_any_element(),
                        None,
                        !every,
                        cx,
                    )
                });
        let rows = iter::once(every_row).chain(switches).collect();
        let body = v_flex().gap_1p5().child(group(rows, cx)).children(error);
        Some(
            section(
                "Machines",
                Some("Where the Trigger fires and each Run happens."),
                body,
                cx,
            )
            .into_any_element(),
        )
    }
}
