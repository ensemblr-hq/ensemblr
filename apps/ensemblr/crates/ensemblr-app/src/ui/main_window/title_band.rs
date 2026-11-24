//! What the title band holds (the design language, §3.2): the sidebar's
//! toggle, on Linux the menu that stands in for the menu bar, the mark,
//! where the user is with the Base branch it merges into, the linked
//! issue, the pull request's band (ADR 0155), Open in and the right
//! panel's toggle. The band's geometry, moves
//! and window controls are `ensemblr_ui::title_bar`'s.

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::title_bar::{Chrome, TitleBar};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex};

use super::MainWindow;
use crate::command::{self, Availability, CommandId, Ctx};
use crate::model::chat::TabKey;
use crate::model::{Connection, View, worktree_marks};
use crate::strings::worktree_marks as words;
use crate::strings::{base_picker, commands, shell};

/// Below this window width the branch leaves the breadcrumb.
const BRANCH_FROM: f32 = 1280.;

/// The most of a branch the breadcrumb shows; a longer one loses its
/// middle.
const BRANCH_CHARS: usize = 32;

/// The most of the band a Project's name takes; the Workspace's title
/// gives way first.
const PROJECT_WIDEST: f32 = 200.;

/// The Project, the place and the branch the band names, and the tip of a
/// child worktree's branch chip.
type Crumbs = (
    Option<SharedString>,
    SharedString,
    Option<SharedString>,
    Option<String>,
);

/// The side of the band's buttons.
const BUTTON: f32 = 30.;

impl MainWindow {
    /// The band, in this window's chrome.
    pub(super) fn title_band(
        &self,
        ctx: &Ctx,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> TitleBar {
        let width = window.viewport_size().width.as_f32();
        let band = TitleBar::new(self.chrome).leading(command_button(
            "toggle-sidebar",
            IconName::PanelLeft,
            CommandId::ToggleSidebar,
            ctx,
        ));
        let band = if matches!(self.chrome, Chrome::Linux { .. }) {
            band.leading(self.main_menu_button(cx))
        } else {
            band
        };
        let band = band
            .leading(
                div()
                    .px_1()
                    .debug_selector(|| "title-app-mark".to_owned())
                    .child(crate::ui::lockup::mark(window, cx)),
            )
            .center(Self::breadcrumb(
                self.crumbs(cx),
                self.base_chip(cx),
                width,
                cx,
            ));
        let linked = (self.app.read(cx).view() == View::Workspace)
            .then(|| crate::ui::integrations::linear::linked_issue(&self.app, cx))
            .flatten();
        let band = match linked {
            Some(issue) => band.trailing(issue),
            None => band,
        };
        let shown = self.app.read(cx);
        let workspace_shows =
            shown.connection() == Connection::Ready && shown.view() == View::Workspace;
        // The Workspace's next action: its pull request's band, on GitHub
        // (the design language §3.2; ADR 0155).
        let band = match workspace_shows
            .then(|| crate::ui::review::pr_band::band(&self.review, width, cx))
            .flatten()
        {
            Some(pr) => band.trailing(pr),
            None => band,
        };
        // Open in, while a Workspace shows (phase 15, Builder B).
        let open_in = workspace_shows
            .then(|| shown.target())
            .flatten()
            .and_then(|workspace| crate::ui::open_in::button(&self.app, workspace, cx));
        let band = match open_in {
            Some(button) => band.trailing(button),
            None => band,
        };
        // Outside a Workspace there is no right panel, so no toggle either.
        if !command::availability(CommandId::ToggleRightPanel, ctx).is_live() {
            return band;
        }
        band.trailing(command_button(
            "toggle-right-panel",
            IconName::PanelRight,
            CommandId::ToggleRightPanel,
            ctx,
        ))
    }

    /// Where the user is: the Project and the Workspace, then its branch;
    /// the view's name on the Board and in History; the product's name
    /// otherwise.
    fn crumbs(&self, cx: &App) -> Crumbs {
        let app = self.app.read(cx);
        let store = app.store();
        match (app.connection(), app.view()) {
            (Connection::Ready, View::Workspace) => {
                match app.selected().and_then(|id| store.workspace(id)) {
                    Some(workspace) => {
                        // The chip follows the open tab: a child's branch,
                        // then the root's it merges into.
                        let child = app
                            .chat()
                            .workspaces
                            .get(&workspace.id)
                            .and_then(|tabs| tabs.active)
                            .and_then(|tab| match tab {
                                TabKey::Session(session) => store.sessions.get(&session),
                                TabKey::Draft(_) => None,
                            })
                            .and_then(|session| worktree_marks::of_session(workspace, session));
                        let (branch, tip) = match child {
                            Some(child) => (
                                Some(SharedString::from(worktree_marks::chip(child, workspace))),
                                Some(words::chip_tip(
                                    child.name.as_str(),
                                    child.branch.as_str(),
                                    workspace.branch.as_str(),
                                )),
                            ),
                            None => (
                                branch_crumb(workspace.name.as_str(), workspace.branch.as_str())
                                    .map(SharedString::from),
                                None,
                            ),
                        };
                        (
                            store
                                .project(workspace.project)
                                .map(|project| project.name.to_string().into()),
                            workspace.name.to_string().into(),
                            branch,
                            tip,
                        )
                    }
                    None => (None, shell::PRODUCT.into(), None, None),
                }
            }
            (Connection::Ready, view) => (None, shell::view(view).into(), None, None),
            (_, _) => (None, shell::PRODUCT.into(), None, None),
        }
    }

    /// The Base branch the shown live Workspace merges into, quiet beside
    /// its branch: it opens the picker that changes it.
    fn base_chip(&self, cx: &App) -> Option<AnyElement> {
        let app = self.app.read(cx);
        if app.connection() != Connection::Ready || app.view() != View::Workspace {
            return None;
        }
        let workspace = app.selected().and_then(|id| app.store().workspace(id))?;
        if workspace.lifecycle != ensemblr_core::Lifecycle::Live {
            return None;
        }
        let id = workspace.id;
        let label = base_picker::into(
            workspace
                .base
                .as_ref()
                .map(ensemblr_core::BaseBranch::as_str),
        );
        let picker = self.app.clone();
        Some(
            Button::new("title-base-branch")
                .ghost()
                .h(px(BUTTON))
                .child(
                    div()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .text_color(ensemblr_ui::ink::meta(cx))
                        .child(label),
                )
                .tip(base_picker::TIP)
                .probe("title-base-branch")
                .on_click(move |_, window, cx| {
                    crate::ui::base_picker::open(&picker, id, window, cx);
                })
                .into_any_element(),
        )
    }

    /// The crumbs and the Base branch, as room allows.
    fn breadcrumb(
        crumbs: Crumbs,
        base: Option<AnyElement>,
        width: f32,
        cx: &App,
    ) -> impl IntoElement {
        let (project, name, branch, branch_tip) = crumbs;
        let muted = cx.theme().muted_foreground;
        h_flex()
            .min_w_0()
            .gap_2()
            .text_body()
            .when_some(project, |row, project| {
                row.child(
                    div()
                        .flex_none()
                        .max_w(px(PROJECT_WIDEST))
                        .truncate()
                        .text_color(muted)
                        .child(project),
                )
                .child(div().flex_none().text_color(muted.opacity(0.6)).child("/"))
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .when_some(branch.filter(|_| width >= BRANCH_FROM), |row, branch| {
                row.child(
                    div()
                        .id("title-branch")
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .text_color(ensemblr_ui::ink::meta(cx))
                        .when_some(branch_tip, ensemblr_ui::tooltip::Tipped::tip)
                        .child(branch),
                )
            })
            // The base goes with the branch as the band narrows (§3.2).
            .when_some(base.filter(|_| width >= BRANCH_FROM), |row, base| {
                row.child(div().flex_none().child(base))
            })
    }

    /// The Linux menu: the menu bar's five menus, from the command table
    /// (phase 7 Q12).
    fn main_menu_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let open = self.main_menu.clone();
        Popover::new("main-menu")
            .appearance(false)
            .overlay_closable(false)
            .trigger(
                Button::new("main-menu-button")
                    .ghost()
                    .icon(IconName::Menu)
                    .size(px(BUTTON))
                    .tip(shell::MAIN_MENU),
            )
            .open(open.is_some())
            .on_open_change(cx.listener(|this, open: &bool, window, cx| {
                if *open {
                    this.open_main_menu(window, cx);
                } else {
                    this.close_main_menu(cx);
                }
            }))
            .when_some(open, |popover, menu| {
                popover.content(move |_, _, _| div().probe("main-menu").child(menu.clone()))
            })
    }
}

/// A ghost button in the band for `command`: it dispatches the command's
/// action, and is disabled, saying why, where the table says so.
fn command_button(
    id: &'static str,
    icon: IconName,
    command: CommandId,
    ctx: &Ctx,
) -> impl IntoElement {
    let label = commands::button_label(command);
    let (live, tooltip) = match command::availability(command, ctx) {
        Availability::Live => (true, SharedString::from(label)),
        Availability::Disabled(reason) => (false, shell::disabled(label, commands::reason(reason))),
    };
    Button::new(id)
        .ghost()
        .icon(icon)
        .size(px(BUTTON))
        .disabled(!live)
        .tip(tooltip)
        .probe(id)
        .on_click(move |_, window, cx| window.dispatch_action(command::action(command), cx))
}

/// The branch beside the Workspace's name: none when it only repeats the
/// name's slug, else the branch, cut in the middle past [`BRANCH_CHARS`]
/// so its owner and its end both show.
fn branch_crumb(name: &str, branch: &str) -> Option<String> {
    let last = branch.rsplit('/').next().unwrap_or(branch);
    // The name's words, lowercase and hyphened, uncut: a branch made from
    // a long name may hold more than its capped slug.
    let words: Vec<String> = name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let repeats = words.join("-") == last
        || ensemblr_core::naming::slug(name).is_some_and(|slug| slug == last);
    if repeats {
        return None;
    }
    Some(worktree_marks::cut_middle(branch, BRANCH_CHARS))
}

#[cfg(test)]
mod tests {
    use super::{BRANCH_CHARS, branch_crumb};

    #[test]
    fn a_branch_that_only_repeats_the_names_slug_leaves_the_band() {
        assert_eq!(
            branch_crumb(
                "Virtualize the sidebar and splice one row per change",
                "you/virtualize-the-sidebar-and-splice-one-row-per-change",
            ),
            None
        );
    }

    #[test]
    fn a_long_branch_loses_its_middle_and_keeps_both_ends() {
        let shown = branch_crumb(
            "Status marks",
            "you/fix-the-status-marks-in-the-sidebar-and-the-board",
        )
        .unwrap();
        assert_eq!(shown.chars().count(), BRANCH_CHARS);
        assert!(
            shown.starts_with("you/fix") && shown.ends_with("the-board"),
            "{shown}"
        );
        assert!(shown.contains('\u{2026}'));
        assert_eq!(
            branch_crumb("Status marks", "you/hotfix").as_deref(),
            Some("you/hotfix")
        );
    }
}
