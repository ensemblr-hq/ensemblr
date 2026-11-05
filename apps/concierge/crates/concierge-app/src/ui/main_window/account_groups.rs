//! The sidebar's groups once the Machine has two Accounts (ADR 0097): a
//! heading per Account, and under it that Account's Projects, Tasks and
//! Automations.

use concierge_core::{AccountChoice, TaskId};
use ensemblr_ui::icon_size::Row as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::task_rows::MenuProjects;
use super::{MainWindow, placeholder};
use crate::model::placement::THIS_MACHINE_DETAIL;
use crate::model::placement::groups::AccountGroup;
use crate::model::selection::Selection;
use crate::ui::composer::account_menu::account_icon;

impl MainWindow {
    /// Folds `account`'s group to its heading, as a click on it does, for
    /// the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fold_account(&mut self, account: AccountChoice) {
        self.folded_accounts.insert(account);
    }

    /// Whether `account`'s group starts folded, and whether it is folded
    /// now. An empty group, and one the user isn't working in (`in_use`:
    /// the Default Account's, or holding the open Task), starts folded to
    /// its heading and count until the user opens it; naming a Project in
    /// a folded group opens it again.
    fn fold_of(
        &self,
        account: AccountChoice,
        empty: bool,
        in_use: bool,
        naming_here: bool,
    ) -> (bool, bool) {
        let starts_folded = empty || !in_use;
        let folded = !naming_here
            && if starts_folded {
                !self.opened_empty.contains(&account)
            } else {
                self.folded_accounts.contains(&account)
            };
        (starts_folded, folded)
    }

    /// One Account's part of the sidebar: its heading, then its Projects,
    /// its Tasks and its Automations, each only when it has some. The
    /// unsaved new Automation shows in the Default Account's group.
    pub(super) fn account_group(
        &self,
        group: &AccountGroup<'_>,
        is_default: bool,
        selected: Option<TaskId>,
        projects: &MenuProjects,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let accounts = self.app.read(cx).accounts();
        let account = group.account;
        let naming_here = self.naming_in(account);
        let new_automation = is_default
            && matches!(
                self.app.read(cx).selection(),
                Some(Selection::NewAutomation(_))
            );
        let empty = group.is_empty() && !naming_here && !new_automation;
        let in_use = is_default || group.holds(selected) || new_automation;
        let (starts_folded, folded) = self.fold_of(account, empty, in_use, naming_here);
        // A rule above each group keeps the Accounts apart, so the heading
        // itself can stay quiet.
        // What a folded group holds, so folding keeps the overview.
        let held = group.projects.len() + group.standalone.len() + group.automations.len();
        // A group of Tasks alone needs no "Tasks" heading under its own:
        // the Account's heading says whose they are.
        let only_tasks = group.projects.is_empty()
            && group.automations.is_empty()
            && !naming_here
            && !new_automation;
        // Tight inside an Account; the list's own gap and the rule are the
        // break between Accounts, so a short window reaches the next one.
        v_flex()
            .gap_1()
            .pt_1()
            .border_t_1()
            .border_color(cx.theme().sidebar_border)
            .child(
                account_heading(
                    account,
                    accounts.name(account),
                    accounts.host(account).map(str::to_owned),
                    folded.then_some(held),
                    cx,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let set = if starts_folded {
                        &mut this.opened_empty
                    } else {
                        &mut this.folded_accounts
                    };
                    if !set.remove(&account) {
                        set.insert(account);
                    }
                    cx.notify();
                })),
            )
            .when(!folded && empty, |column| {
                column.child(placeholder(IconName::Inbox, "Nothing here yet", cx))
            })
            .when(
                !folded && (!group.projects.is_empty() || naming_here),
                |column| {
                    column.child(self.projects_section(
                        &group.projects,
                        selected,
                        projects,
                        Some(account),
                        cx,
                    ))
                },
            )
            .when(!folded && !group.standalone.is_empty(), |column| {
                column.child(self.tasks_section(
                    &group.standalone,
                    selected,
                    projects,
                    Some(account),
                    !only_tasks,
                    cx,
                ))
            })
            .when(
                !folded && (!group.automations.is_empty() || new_automation),
                |column| {
                    column.child(self.automations_section(
                        Some((&group.automations, is_default)),
                        projects,
                        cx,
                    ))
                },
            )
            .into_any_element()
    }
}

/// The heading of an Account's group: its mark and its name, an address's
/// own part in the sidebar's ink and its domain's first label muted, so the
/// part that tells two Accounts apart stays when it is cut short. The
/// tooltip names the whole address and the server it syncs through.
fn account_heading(
    account: AccountChoice,
    name: String,
    host: Option<String>,
    // What it holds, while it is folded.
    folded: Option<usize>,
    cx: &App,
) -> Stateful<gpui::Div> {
    let tooltip: SharedString = host.map_or_else(
        || THIS_MACHINE_DETAIL.into(),
        |host| format!("{name}\nSyncs through {host}").into(),
    );
    h_flex()
        .id(SharedString::from(format!("account-group-{account}")))
        .h(px(28.))
        .gap_2()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|row| row.bg(cx.theme().sidebar_accent.opacity(0.6)))
        .text_body()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().sidebar_foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            account_icon(account)
                .medium()
                .text_color(cx.theme().muted_foreground),
        )
        .child(match name.split_once('@') {
            Some((own, domain)) => h_flex()
                .min_w_0()
                .child(div().flex_none().child(own.to_owned()))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(cx.theme().muted_foreground)
                        // The domain's first label tells two addresses
                        // apart in the room a sidebar has; the tooltip has
                        // the whole address.
                        .child(format!("@{}", domain.split('.').next().unwrap_or(domain))),
                )
                .into_any_element(),
            None => div().min_w_0().truncate().child(name).into_any_element(),
        })
        // A click folds the group to this heading, or opens it again.
        .child(div().flex_1())
        .children(folded.filter(|held| *held > 0).map(|held| {
            div()
                .flex_none()
                .text_small()
                .font_weight(FontWeight::NORMAL)
                .text_color(cx.theme().muted_foreground)
                .child(held.to_string())
        }))
        .child(
            Icon::new(if folded.is_some() {
                IconName::ChevronRight
            } else {
                IconName::ChevronDown
            })
            .xsmall()
            .text_color(cx.theme().muted_foreground),
        )
}
