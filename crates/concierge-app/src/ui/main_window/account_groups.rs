//! The sidebar's groups once the Machine has two Accounts (ADR 0097): a
//! heading per Account, and under it that Account's Projects, Tasks and
//! Automations.

use concierge_core::{AccountChoice, TaskId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use super::task_rows::MenuProjects;
use super::{MainWindow, placeholder};
use crate::model::placement::THIS_MACHINE_DETAIL;
use crate::model::placement::groups::AccountGroup;
use crate::model::selection::Selection;
use crate::ui::composer::account_menu::account_icon;

impl MainWindow {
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
        v_flex()
            .gap_1()
            .pt_1()
            .child(account_heading(
                account,
                accounts.name(account),
                accounts.host(account).map(str::to_owned),
                cx,
            ))
            .when(empty, |column| {
                column.child(placeholder(IconName::Inbox, "Nothing here yet", cx))
            })
            .when(!group.projects.is_empty() || naming_here, |column| {
                column.child(self.projects_section(
                    &group.projects,
                    selected,
                    projects,
                    Some(account),
                    cx,
                ))
            })
            .when(!group.standalone.is_empty(), |column| {
                column.child(self.tasks_section(
                    &group.standalone,
                    selected,
                    projects,
                    Some(account),
                    cx,
                ))
            })
            .when(!group.automations.is_empty() || new_automation, |column| {
                column.child(self.automations_section(
                    Some((&group.automations, is_default)),
                    projects,
                    cx,
                ))
            })
            .into_any_element()
    }
}

/// The heading of an Account's group: its mark and its name, in the
/// sidebar's ink, a step above the sections under it. The tooltip names the
/// server it syncs through.
fn account_heading(
    account: AccountChoice,
    name: String,
    host: Option<String>,
    cx: &App,
) -> impl IntoElement {
    let tooltip: SharedString = host.map_or_else(
        || THIS_MACHINE_DETAIL.into(),
        |host| format!("Syncs through {host}").into(),
    );
    h_flex()
        .id(SharedString::from(format!("account-group-{account}")))
        .h(px(28.))
        .gap_2()
        .px_2()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(cx.theme().sidebar_foreground)
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            account_icon(account)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().min_w_0().truncate().child(name))
}
