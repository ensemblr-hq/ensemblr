//! [`SettingsView`]: Settings over the Main window, as Linear's
//! preferences are: the nav in the sidebar's place, Back and the sections
//! in their groups, and on the content panel the chosen section's page, a
//! centred column with its title. In a window too narrow for both, a header
//! with the way back and a menu of the sections takes the nav's place. Each
//! pane is built the first time its section is shown and lives as long as
//! this visit to Settings.

use concierge_client::{ConnectorScope, Support};
use ensemblr_ui::chrome::panel;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{self, nav, with_code};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use super::about::AboutPane;
use super::account::AccountPane;
use super::connectors::ConnectorsPane;
use super::defaults::DefaultsPane;
use super::diagnostics::DiagnosticsPane;
use super::ensemblr::EnsemblrPane;
use super::general::GeneralPane;
use super::hotkeys::HotkeysPane;
use super::network::NetworkPane;
use super::skills::SkillsPane;
use super::storage::StoragePane;
use crate::model::selection::SettingsSection;
use crate::model::{connectors, defaults, network, skills};
use crate::state::account::AccountModel;
use crate::state::app::AppState;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::defaults::DefaultsModel;
use crate::state::diagnostics::DiagnosticsModel;
use crate::state::loading::Loading as _;
use crate::state::media::MediaSettingsModel;
use crate::state::network::NetworkModel;
use crate::state::open_at_login::OpenAtLoginModel;
use crate::state::skills::SkillsModel;
use crate::state::storage::StorageModel;
use crate::ui::connectors::ENSEMBLR_MARK;
use crate::ui::main_window::SIDEBAR_WIDTH;
use crate::ui::parts::no_text_selection;
use crate::ui::task_view::HEADER_HEIGHT;
use crate::words::msg;
use ensemblr_lang::Msg;

/// The line under the Ensemblr Bridge's title.
const INTRO: Msg = msg("settings-view-ensemblr-intro");

/// The least room a page keeps beside the nav. With less, the nav folds
/// into the header's section name, a menu of the sections.
const PANE_ROOM: f32 = 520.;

/// Settings, while it is open.
pub(crate) struct SettingsView {
    app: Entity<AppState>,
    focus: FocusHandle,
    general: Option<(Entity<OpenAtLoginModel>, Entity<GeneralPane>)>,
    hotkeys: Option<Entity<HotkeysPane>>,
    defaults: Option<(Entity<DefaultsModel>, Entity<DefaultsPane>)>,
    account: Option<(Entity<AccountModel>, Entity<AccountPane>)>,
    /// The Defaults scope's Connectors, read from the start: Settings' list
    /// needs them to know whether Ensemblr is installed, and the Connectors
    /// and Ensemblr Bridge panes show them.
    connectors: Entity<ConnectorsModel>,
    connectors_pane: Option<Entity<ConnectorsPane>>,
    ensemblr_pane: Option<Entity<EnsemblrPane>>,
    skills: Option<(Entity<SkillsModel>, Entity<SkillsPane>)>,
    network: Option<(Entity<NetworkModel>, Entity<NetworkPane>)>,
    storage: Option<(Entity<StorageModel>, Entity<StoragePane>)>,
    diagnostics: Option<(Entity<DiagnosticsModel>, Entity<DiagnosticsPane>)>,
    about: Option<Entity<AboutPane>>,
    /// The section the last frame showed.
    shown: Option<SettingsSection>,
    subscriptions: Vec<Subscription>,
}

impl SettingsView {
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let target = Target::Scope(ConnectorScope::Defaults);
        let connectors = cx.new(|cx| ConnectorsModel::new(app.clone(), target, cx));
        let subscriptions = vec![
            cx.observe(&app, |this, app, cx| {
                // The recorder is for the Hotkeys pane on screen only.
                if app.read(cx).settings_section() != SettingsSection::Hotkeys {
                    this.stop_recording(cx);
                }
                cx.notify();
            }),
            // The list shows the Ensemblr Bridge once the Connectors say
            // Ensemblr was run here.
            cx.observe(&connectors, |_, _, cx| cx.notify()),
        ];
        Self {
            app,
            focus: cx.focus_handle(),
            general: None,
            hotkeys: None,
            defaults: None,
            account: None,
            connectors,
            connectors_pane: None,
            ensemblr_pane: None,
            skills: None,
            network: None,
            storage: None,
            diagnostics: None,
            about: None,
            shown: None,
            subscriptions,
        }
    }

    /// Gives Settings the keyboard, so Esc goes back.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        window.focus(&self.focus, cx);
    }

    /// The Diagnostics model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn diagnostics_model(&self) -> Option<&Entity<DiagnosticsModel>> {
        self.diagnostics.as_ref().map(|(model, _)| model)
    }

    /// The Defaults model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn defaults_model(&self) -> Option<&Entity<DefaultsModel>> {
        self.defaults.as_ref().map(|(model, _)| model)
    }

    /// The Account model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn account_model(&self) -> Option<&Entity<AccountModel>> {
        self.account.as_ref().map(|(model, _)| model)
    }

    /// The Connectors model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn connectors_model(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    /// Whether the Ensemblr Bridge shows in the list: the Defaults'
    /// Connectors arrived and say Ensemblr was run on this computer.
    pub(crate) fn shows_ensemblr(&self, cx: &App) -> bool {
        self.connectors
            .read(cx)
            .shown()
            .is_some_and(|report| report.ensemblr.is_some())
    }

    /// The Skills model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn skills_model(&self) -> Option<&Entity<SkillsModel>> {
        self.skills.as_ref().map(|(model, _)| model)
    }

    /// Which of the Connectors and Ensemblr Bridge panes were built.
    #[cfg(test)]
    pub(crate) const fn built_panes(&self) -> (bool, bool) {
        (self.connectors_pane.is_some(), self.ensemblr_pane.is_some())
    }

    /// The Skills pane, once its section was shown.
    #[cfg(test)]
    pub(crate) fn skills_pane(&self) -> Option<&Entity<SkillsPane>> {
        self.skills.as_ref().map(|(_, pane)| pane)
    }

    /// The Network model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn network_model(&self) -> Option<&Entity<NetworkModel>> {
        self.network.as_ref().map(|(model, _)| model)
    }

    /// The Storage model, once its pane was shown.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn storage_model(&self) -> Option<&Entity<StorageModel>> {
        self.storage.as_ref().map(|(model, _)| model)
    }

    /// The Hotkeys pane, once its section was shown.
    #[cfg(test)]
    pub(crate) fn hotkeys_pane(&self) -> Option<&Entity<HotkeysPane>> {
        self.hotkeys.as_ref()
    }

    fn close(&mut self, cx: &mut Context<'_, Self>) {
        self.stop_recording(cx);
        self.app.update(cx, AppState::close_settings);
    }

    /// Stops the shortcut recorder, if it waits for a key.
    fn stop_recording(&self, cx: &mut Context<'_, Self>) {
        if let Some(hotkeys) = &self.hotkeys {
            hotkeys.update(cx, HotkeysPane::stop_recording);
        }
    }

    /// Esc goes back, unless something inside took it first: the shortcut
    /// recorder takes its keys before they get here.
    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<'_, Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" && keystroke.modifiers.number_of_modifiers() == 0 {
            cx.stop_propagation();
            self.close(cx);
        }
    }

    /// The pane for `section`, built the first time it is shown.
    fn pane(
        &mut self,
        section: SettingsSection,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let app = self.app.clone();
        match section {
            SettingsSection::General => self.general(cx),
            SettingsSection::Hotkeys => self
                .hotkeys
                .get_or_insert_with(|| cx.new(|cx| HotkeysPane::new(app, window, cx)))
                .clone()
                .into_any_element(),
            SettingsSection::Defaults => {
                if self.defaults.is_none() {
                    // The levels grey out from the sandbox's status, which
                    // Diagnostics reads: read it now, whichever section came first.
                    self.build_diagnostics(cx);
                    let model = cx.new(|cx| DefaultsModel::new(app, cx));
                    self.share_sandbox(Some(&model), cx);
                    let pane = cx.new(|cx| DefaultsPane::new(model.clone(), cx));
                    self.defaults = Some((model, pane));
                }
                self.defaults.as_ref().map_or_else(
                    || div().into_any_element(),
                    |(_, pane)| pane.clone().into_any_element(),
                )
            }
            SettingsSection::Account => {
                match &self.account {
                    // Coming back to the section reads the status again.
                    Some((model, _)) if self.shown != Some(section) => {
                        model.update(cx, AccountModel::load);
                    }
                    Some(_) => {}
                    None => {
                        let model = cx.new(|cx| AccountModel::new(app, cx));
                        let pane = cx.new(|cx| AccountPane::new(model.clone(), window, cx));
                        self.account = Some((model, pane));
                    }
                }
                self.account.as_ref().map_or_else(
                    || div().into_any_element(),
                    |(_, pane)| pane.clone().into_any_element(),
                )
            }
            SettingsSection::Connectors => {
                self.reload_connectors(section, cx);
                let model = self.connectors.clone();
                self.connectors_pane
                    .get_or_insert_with(|| cx.new(|cx| ConnectorsPane::new(model, cx)))
                    .clone()
                    .into_any_element()
            }
            SettingsSection::Ensemblr => {
                self.reload_connectors(section, cx);
                let model = self.connectors.clone();
                self.ensemblr_pane
                    .get_or_insert_with(|| cx.new(|cx| EnsemblrPane::new(model, cx)))
                    .clone()
                    .into_any_element()
            }
            SettingsSection::Skills => self.skills(window, cx),
            SettingsSection::Network => self
                .network
                .get_or_insert_with(|| {
                    let media = cx.new(|cx| MediaSettingsModel::new(app.clone(), cx));
                    let model = cx.new(|cx| NetworkModel::new(app, cx));
                    let pane = cx.new(|cx| NetworkPane::new(model.clone(), media, window, cx));
                    (model, pane)
                })
                .1
                .clone()
                .into_any_element(),
            SettingsSection::Storage => self
                .storage
                .get_or_insert_with(|| {
                    let model = cx.new(|cx| StorageModel::new(app, cx));
                    let pane = cx.new(|cx| StoragePane::new(model.clone(), cx));
                    (model, pane)
                })
                .1
                .clone()
                .into_any_element(),
            SettingsSection::Diagnostics => {
                self.build_diagnostics(cx);
                self.diagnostics.as_ref().map_or_else(
                    || div().into_any_element(),
                    |(_, pane)| pane.clone().into_any_element(),
                )
            }
            SettingsSection::About => self
                .about
                .get_or_insert_with(|| cx.new(|cx| AboutPane::new(app, cx)))
                .clone()
                .into_any_element(),
        }
    }

    /// Coming back to a section that shows the Defaults' Connectors reads
    /// them again.
    fn reload_connectors(&self, section: SettingsSection, cx: &mut Context<'_, Self>) {
        if self.shown != Some(section) {
            self.connectors.update(cx, ConnectorsModel::load);
        }
    }

    /// The Skills pane. Coming back to it reads the list again, and a
    /// `SKILL.md` the user chose to add from an Output opens in the editor
    /// as a new Skill, once no other draft is in it.
    fn skills(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> AnyElement {
        match &self.skills {
            Some((model, _)) if self.shown != Some(SettingsSection::Skills) => {
                model.update(cx, SkillsModel::load);
            }
            Some(_) => {}
            None => {
                let app = self.app.clone();
                let model = cx.new(|cx| SkillsModel::new(app, cx));
                let pane = cx.new(|cx| SkillsPane::new(model.clone(), window, cx));
                self.skills = Some((model, pane));
            }
        }
        if let Some((model, pane)) = &self.skills {
            model.update(cx, SkillsModel::open_waiting_draft);
            return pane.clone().into_any_element();
        }
        div().into_any_element()
    }

    /// The General pane. Coming back to it reads the system's list of what
    /// starts at login again: the user may have changed it there.
    fn general(&mut self, cx: &mut Context<'_, Self>) -> AnyElement {
        match &self.general {
            Some((model, _)) if self.shown != Some(SettingsSection::General) => {
                model.update(cx, OpenAtLoginModel::load);
            }
            Some(_) => {}
            None => {
                let model = cx.new(|cx| OpenAtLoginModel::new(crate::open_at_login::system(), cx));
                let pane = cx.new(|cx| GeneralPane::new(model.clone(), self.app.clone(), cx));
                self.general = Some((model, pane));
            }
        }
        self.general.as_ref().map_or_else(
            || div().into_any_element(),
            |(_, pane)| pane.clone().into_any_element(),
        )
    }

    /// Builds the Diagnostics model and pane once, which reads the status
    /// and shares the sandbox's with Defaults whenever it changes.
    fn build_diagnostics(&mut self, cx: &mut Context<'_, Self>) {
        if self.diagnostics.is_some() {
            return;
        }
        let app = self.app.clone();
        let model = cx.new(|cx| DiagnosticsModel::new(app, cx));
        self.subscriptions
            .push(cx.observe(&model, |this, _, cx| this.share_sandbox(None, cx)));
        let pane = cx.new(|cx| DiagnosticsPane::new(model.clone(), cx));
        self.diagnostics = Some((model, pane));
    }

    /// Tells the Defaults pane what Diagnostics found about the sandbox, so
    /// it greys out the levels this machine can't run. `defaults` is the
    /// model being built, before it is stored.
    fn share_sandbox(&self, defaults: Option<&Entity<DefaultsModel>>, cx: &mut Context<'_, Self>) {
        let Some(defaults) = defaults.or(self.defaults.as_ref().map(|(model, _)| model)) else {
            return;
        };
        let Some((diagnostics, _)) = &self.diagnostics else {
            return;
        };
        let Some(sandbox) = diagnostics
            .read(cx)
            .diagnostics()
            .map(|diagnostics| diagnostics.sandbox.clone())
        else {
            return;
        };
        let reason = match sandbox {
            Support::Available { .. } => None,
            Support::Unavailable { reason } => Some(reason),
        };
        defaults.update(cx, |model, cx| model.set_no_sandbox(reason, cx));
    }

    /// The bar over Settings in a window too narrow for its nav: the way
    /// back, and the section shown after "Settings", muted, as a menu of
    /// every section.
    fn header(
        current: SettingsSection,
        ensemblr: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        no_text_selection(h_flex().id("settings-header"))
            .h(px(HEADER_HEIGHT))
            .flex_none()
            .gap_2()
            .pl_2()
            .pr_2()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("settings-back")
                    .dense()
                    .ghost()
                    .icon(IconName::ArrowLeft)
                    .tip(msg("settings-view-back-tip"))
                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
            )
            .child(
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(msg("settings-view-title")),
            )
            .child(
                Icon::new(IconName::ChevronRight)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(Self::section_menu(current, ensemblr, cx))
    }

    /// The section's name as a menu of every section, for a window too
    /// narrow for the nav.
    fn section_menu(
        current: SettingsSection,
        ensemblr: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let app = cx.entity().downgrade();
        Button::new("settings-section-menu")
            .probe("settings-section-menu")
            .dense()
            .ghost()
            .label(current.label())
            .dropdown_caret(true)
            .dropdown_menu(move |menu, window, cx| {
                Menu::new()
                    .rows(
                        SettingsSection::ALL
                            .iter()
                            .filter(|&&section| ensemblr || section != SettingsSection::Ensemblr)
                            .map(|&section| {
                                let app = app.clone();
                                Row::new(section.label())
                                    .checked(section == current)
                                    .on_click(move |_, _, cx| {
                                        let _gone = app.update(cx, |this, cx| {
                                            this.app.update(cx, |app, cx| {
                                                app.show_settings_section(section, cx);
                                            });
                                        });
                                    })
                            }),
                    )
                    .build(menu, window, cx)
            })
    }

    /// The nav in the sidebar's place: Back, then each group of sections
    /// under its heading, the current one highlighted.
    fn nav(current: SettingsSection, ensemblr: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let back = nav::back("settings-back", msg("settings-view-back").get(), cx)
            .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
            .into_any_element();
        let mut items = Vec::new();
        for (index, (heading, sections)) in SettingsSection::GROUPS.iter().enumerate() {
            if index > 0 {
                items.push(nav::gap());
            }
            items.push(nav::heading(heading.get(), cx));
            items.extend(
                sections
                    .iter()
                    .filter(|&&section| ensemblr || section != SettingsSection::Ensemblr)
                    .map(|&section| {
                        nav::item(
                            section.id(),
                            icon(section),
                            section.label(),
                            section == current,
                            true,
                            cx,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.app
                                .update(cx, |app, cx| app.show_settings_section(section, cx));
                        }))
                        .into_any_element()
                    }),
            );
        }
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .child(nav::column(back, items))
    }

    /// The section's page: its title, the line under it, and its pane, in
    /// the column every page shares.
    fn page(
        current: SettingsSection,
        pane: AnyElement,
        short: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let line = page_line(current)
            .map(|line| with_code(&line, cx.theme().muted_foreground, cx).into_any_element());
        div()
            .id("settings-pane")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .child(settings_parts::page_sized(
                current.label(),
                line,
                pane,
                short,
                cx,
            ))
            .into_any_element()
    }
}

/// A section's icon in the nav.
fn icon(section: SettingsSection) -> Icon {
    match section {
        SettingsSection::General => Icon::new(IconName::Settings),
        SettingsSection::Hotkeys => nav::svg_icon(nav::icons::KEYBOARD),
        SettingsSection::Storage => Icon::new(IconName::HardDrive),
        SettingsSection::Defaults => Icon::new(IconName::Settings2),
        SettingsSection::Connectors => nav::svg_icon(nav::icons::PLUG),
        // Ensemblr's own e, as everywhere the Bridge shows (ADR 0186).
        SettingsSection::Ensemblr => Icon::empty().path(ENSEMBLR_MARK),
        SettingsSection::Skills => Icon::new(IconName::BookOpen),
        SettingsSection::Network => Icon::new(IconName::Globe),
        SettingsSection::Account => Icon::new(IconName::CircleUser),
        SettingsSection::Diagnostics => nav::svg_icon(nav::icons::STETHOSCOPE),
        SettingsSection::About => Icon::new(IconName::Info),
    }
}

/// The line under a section's title, `backticked` parts in the code font.
const fn page_line(section: SettingsSection) -> Option<Msg> {
    match section {
        SettingsSection::Defaults => Some(defaults::APPLIES_TO),
        SettingsSection::Connectors => Some(connectors::INTRO),
        SettingsSection::Ensemblr => Some(INTRO),
        SettingsSection::Skills => Some(skills::INTRO),
        SettingsSection::Network => Some(network::APPLIES_TO),
        SettingsSection::General
        | SettingsSection::Hotkeys
        | SettingsSection::Storage
        | SettingsSection::Account
        | SettingsSection::Diagnostics
        | SettingsSection::About => None,
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let ensemblr = self.shows_ensemblr(cx);
        let current = match self.app.read(cx).settings_section() {
            // Without Ensemblr on this computer the page isn't there.
            SettingsSection::Ensemblr if !ensemblr => SettingsSection::Connectors,
            section => section,
        };
        let pane = self.pane(current, window, cx);
        // In a window too narrow for the nav beside a page, the nav folds
        // into the header's section name.
        let narrow = f32::from(window.viewport_size().width) - SIDEBAR_WIDTH < PANE_ROOM;
        let short = f32::from(window.viewport_size().height) < settings_parts::SHORT_WINDOW;
        self.shown = Some(current);
        h_flex()
            .id("settings")
            .key_context("Settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .size_full()
            .when(!narrow, |row| row.child(Self::nav(current, ensemblr, cx)))
            .child(panel(
                narrow,
                v_flex()
                    .size_full()
                    .when(narrow, |column| {
                        column.child(Self::header(current, ensemblr, cx))
                    })
                    .child(Self::page(current, pane, short, cx))
                    .into_any_element(),
                cx,
            ))
    }
}

#[cfg(test)]
mod tests;
