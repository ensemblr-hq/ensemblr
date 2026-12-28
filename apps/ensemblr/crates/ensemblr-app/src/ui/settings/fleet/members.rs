//! The Fleet section's members: one row each, with its addresses behind a
//! disclosure and Remove from Fleet… in its ⋯ menu.

use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::{Dense as _, heading};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{disclosure, group, note};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, v_flex};

use super::FleetSection;
use crate::model::fleet::{MemberReach, MemberRow, Pick};
use crate::strings::environments::addresses as address_count;
use crate::strings::fleet as words;
use crate::ui::fleet::parts::{self, MemberParts};
use crate::ui::fleet::remove;

impl FleetSection {
    /// A member's ⋯ menu, with Remove from Fleet…, for every member but
    /// this Machine. The dialog opens once the menu's click is over.
    fn member_action(&self, row: &MemberRow, busy: bool) -> Option<AnyElement> {
        (row.reach != MemberReach::ThisMachine).then(|| {
            let (key, name, added) = (row.key, row.name.clone(), row.added.clone());
            let app = self.app.clone();
            Button::new(SharedString::from(format!(
                "fleet-more-{}",
                row.fingerprint
            )))
            .dense()
            .ghost()
            .icon(IconName::Ellipsis)
            .tip(words::MORE)
            .disabled(busy)
            .probe("fleet-member-more")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let (app, name, added) = (app.clone(), name.clone(), added.clone());
                let remove =
                    MenuRow::new(words::MENU_REMOVE)
                        .danger()
                        .on_click(move |_, window, cx| {
                            let (app, name, added) = (app.clone(), name.clone(), added.clone());
                            window.defer(cx, move |window, cx| {
                                remove::confirm(&app, key, &name, &added, window, cx);
                            });
                        });
                Menu::new().row(remove).build(menu, window, cx)
            })
            .into_any_element()
        })
    }

    /// The disclosure of a member's addresses, while it has some.
    fn addresses_toggle(&self, row: &MemberRow, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        if row.addresses.is_empty() {
            return None;
        }
        let key = row.key;
        let open = self.addresses_open.contains(&key);
        let id = SharedString::from(format!("fleet-addresses-{}", row.fingerprint));
        Some(
            disclosure(id, open, address_count(row.addresses.len()), cx)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.addresses_open.remove(&key) {
                        this.addresses_open.insert(key);
                    }
                    cx.notify();
                }))
                .into_any_element(),
        )
    }

    /// The members under their heading, `picked` tinted, a click on one
    /// picking it.
    pub(super) fn members(
        &self,
        rows: &[MemberRow],
        picked: Option<Pick>,
        busy: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let accent = cx.theme().accent;
        let lines: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .map(|(at, row)| {
                let key = row.key;
                let on = picked == Some(Pick::Member(key));
                let parts = MemberParts {
                    action: self.member_action(row, busy),
                    addresses: self.addresses_toggle(row, cx),
                    open: self.addresses_open.contains(&key),
                };
                div()
                    .id(("fleet-member", at))
                    .debug_selector({
                        let fingerprint = row.fingerprint.clone();
                        move || format!("fleet-member-{fingerprint}")
                    })
                    .cursor_pointer()
                    .when(on, |line| line.bg(accent.opacity(0.1)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.app
                            .update(cx, |app, cx| app.pick_in_fleet(Pick::Member(key), cx));
                    }))
                    .child(parts::member_row(row, parts, cx))
                    .into_any_element()
            })
            .collect();
        v_flex()
            .gap_2()
            .child(div().px_4().child(heading(words::MEMBERS_TITLE, cx)))
            .child(group(lines, cx))
            .when(rows.len() < 2, |column| {
                column.child(div().px_4().child(note(words::MEMBERS_NONE, cx)))
            })
            .into_any_element()
    }
}
