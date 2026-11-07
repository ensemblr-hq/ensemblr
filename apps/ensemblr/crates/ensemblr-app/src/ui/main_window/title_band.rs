//! What the title band holds (the design language, §3.2): the sidebar's
//! toggle, on Linux the menu that stands in for the menu bar, the mark,
//! where the user is, and the right panel's toggle. The band's geometry,
//! moves and window controls are `ensemblr_ui::title_bar`'s.

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::title_bar::{Chrome, TitleBar};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex};

use super::MainWindow;
use crate::command::{self, Availability, CommandId, Ctx};
use crate::model::{Connection, View};
use crate::strings::{commands, shell};

/// Below this window width the branch leaves the breadcrumb.
const BRANCH_FROM: f32 = 1280.;

/// The most of a branch the breadcrumb shows; a longer one loses its
/// middle.
const BRANCH_CHARS: usize = 32;

/// Below this window width the Project leaves the breadcrumb.
const PROJECT_FROM: f32 = 1100.;

/// The Project, the place and the branch the band names.
type Crumbs = (Option<SharedString>, SharedString, Option<SharedString>);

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
        // The coloured e, the kit's dark or light drawing. The brand never
        // sets it beside the name (ADR 0137): where the band reads
        // "Ensemblr", the name stands alone.
        // Nor over the wizard, whose page shows the wordmark (the welcome
        // screen's band already reads "Ensemblr").
        let crumbs = self.crumbs(cx);
        let wordmark = self.app.read(cx).view() == View::Onboarding;
        let band = band
            .when(!wordmark && !names_the_product(&crumbs, width), |band| {
                band.leading(div().px_1().child(crate::ui::lockup::mark(window, cx)))
            })
            .center(Self::breadcrumb(crumbs, width, cx));
        let band = crate::ui::sync::title_band(band, &self.app, cx);
        let linked = (self.app.read(cx).view() == View::Workspace)
            .then(|| crate::ui::integrations::linear::linked_issue(&self.app, cx))
            .flatten();
        let band = match linked {
            Some(issue) => band.trailing(issue),
            None => band,
        };
        // Open in, while a Workspace shows (phase 15, Builder B).
        let shown = self.app.read(cx);
        let open_in = (shown.connection() == Connection::Ready && shown.view() == View::Workspace)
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
                    Some(workspace) => (
                        store
                            .project(workspace.project)
                            .map(|project| project.name.to_string().into()),
                        workspace.name.to_string().into(),
                        branch_crumb(workspace.name.as_str(), workspace.branch.as_str())
                            .map(SharedString::from),
                    ),
                    None => (None, shell::PRODUCT.into(), None),
                }
            }
            (Connection::Ready, view) => (None, shell::view(view).into(), None),
            (_, _) => (None, shell::PRODUCT.into(), None),
        }
    }

    /// The crumbs, as room allows.
    fn breadcrumb(crumbs: Crumbs, width: f32, cx: &App) -> impl IntoElement {
        let (project, name, branch) = crumbs;
        let muted = cx.theme().muted_foreground;
        h_flex()
            .min_w_0()
            .gap_2()
            .text_body()
            .when_some(project.filter(|_| width >= PROJECT_FROM), |row, project| {
                row.child(div().flex_none().text_color(muted).child(project))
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
                        .min_w_0()
                        .truncate()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_small()
                        .text_color(ensemblr_ui::ink::meta(cx))
                        .child(branch),
                )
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

/// Whether a crumb the band shows at `width` says "Ensemblr", where the e
/// may not stand beside it.
fn names_the_product(crumbs: &Crumbs, width: f32) -> bool {
    let (project, name, branch) = crumbs;
    let said = |crumb: &str| crumb.eq_ignore_ascii_case(shell::PRODUCT);
    said(name)
        || (width >= PROJECT_FROM && project.as_deref().is_some_and(said))
        || (width >= BRANCH_FROM && branch.as_deref().is_some_and(said))
}

/// A ghost button in the band for `command`: it dispatches the command's
/// action, and is disabled, saying why, where the table says so.
fn command_button(
    id: &'static str,
    icon: IconName,
    command: CommandId,
    ctx: &Ctx,
) -> impl IntoElement {
    let label = commands::label(command);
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
    let chars: Vec<char> = branch.chars().collect();
    if chars.len() <= BRANCH_CHARS {
        return Some(branch.to_owned());
    }
    let head = (BRANCH_CHARS - 1) / 2;
    let tail = BRANCH_CHARS - 1 - head;
    let start: String = chars.iter().take(head).collect();
    let end: String = chars
        .iter()
        .skip(chars.len().saturating_sub(tail))
        .collect();
    Some(format!("{start}\u{2026}{end}"))
}

#[cfg(test)]
mod tests {
    use super::{BRANCH_CHARS, branch_crumb, names_the_product};
    use crate::strings::shell;

    #[test]
    fn the_mark_leaves_the_band_wherever_it_names_the_product() {
        assert!(names_the_product(
            &(None, shell::PRODUCT.into(), None),
            960.
        ));
        // A Project called "ensemblr" is the name too, while it shows.
        let crumbs = (Some("ensemblr".into()), "Status marks".into(), None);
        assert!(names_the_product(&crumbs, 1440.));
        assert!(!names_the_product(&crumbs, 960.));
        assert!(!names_the_product(&(None, "Board".into(), None), 1440.));
    }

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
