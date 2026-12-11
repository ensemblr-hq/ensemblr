//! Open repository (phase 28): one dialog for every forge. A filter over the
//! repositories of each forge the user is signed in to, in one list grouped by
//! host (GitHub first, then each GitLab host), each row with its forge's mark
//! or owner avatar, its path, a Private or Internal pill, its host and its
//! description. Typing or pasting an address (`owner/repo`, a group path, a
//! host path, an https or ssh URL) offers to clone that, the forge detected
//! from the host. A Location overrides the root's `repos/`. The clone, its
//! log, its offline state and its failures are `forge_dialog`'s.

use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::ClientError;
use ensemblr_client::settings::{ForgeRepoInfo, ForgeVisibility};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::SetupReport;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, UniformListScrollHandle, Window,
    div, px, uniform_list,
};
use gpui_component::input::{Enter, Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, IconName, WindowExt as _, h_flex, v_flex};

use super::forge_dialog::{
    self, AVATAR, CloneDialog, CloneRun, Cloned, LOG_HEIGHT, ROW, VISIBLE, empty_state, log_box,
    opened, status, step_row,
};
use super::open_input::{Operand, Source, Typed, parse, sources};
use super::signed_in::{follow_setup, settled};
use super::{CONTROL, Loaded, field, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, settings as open_words, setup as words};
use crate::ui::avatar::owner_avatar;
use crate::ui::forge_mark::forge_icon;
use crate::ui::setup::{PillTone, pill};

/// One signed-in forge host and what it listed.
struct Listing {
    source: Source,
    repositories: Loaded<Vec<ForgeRepoInfo>>,
}

/// A row of the list.
#[derive(Clone)]
enum Entry {
    /// The row that clones the address typed.
    Address,
    /// A repository a forge listed.
    Listed {
        source: Source,
        repository: ForgeRepoInfo,
    },
}

/// What the dialog keeps.
pub(crate) struct OpenProjectDialog {
    app: Entity<AppState>,
    /// The Environment the repository is cloned on.
    env: EnvironmentId,
    filter: Entity<InputState>,
    text: String,
    /// Every signed-in forge host, GitHub first, with what it listed.
    listings: Vec<Listing>,
    /// The rows shown: the typed address first, then the listings in order.
    shown: Rc<[Entry]>,
    selected: usize,
    location: Option<PathBuf>,
    scroll: UniformListScrollHandle,
    /// The clone's running state and log.
    run: CloneRun,
    /// A scene's daemon, which answers though no client runs.
    scene_online: bool,
    /// Follows the Environment's Setup while the dialog is open; dropped with it.
    follow: Option<gpui::Task<()>>,
    /// The sign-in checks of the Environment haven't settled: no host is
    /// known to be signed out yet.
    discovering: bool,
    _changed: Subscription,
}

impl OpenProjectDialog {
    /// The field that takes the keyboard once the dialog opens.
    pub(super) fn field(view: &Entity<Self>, cx: &App) -> Entity<InputState> {
        view.read(cx).filter.clone()
    }

    /// Builds the dialog for `app`: its address field, and a request to every
    /// forge the Setup report says is signed in.
    pub(super) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || open_words::OPEN_FILTER)
        });
        let changed = cx.subscribe(&filter, |this, filter, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                filter.read(cx).value().trim().clone_into(&mut this.text);
                this.refilter(cx);
            }
        });
        let env = crate::state::folders::own(&app, cx);
        let report = crate::state::prefs::Prefs::get(cx)
            .and_then(|prefs| prefs.setup.read(cx).report().cloned());
        let cold = report.as_ref().is_some_and(|report| !settled(report));
        let found = sources(report.as_ref());
        let mut dialog = Self {
            app,
            env,
            filter,
            text: String::new(),
            listings: loading(found),
            shown: Rc::from(Vec::new()),
            selected: 0,
            location: None,
            scroll: UniformListScrollHandle::new(),
            run: CloneRun::new(),
            scene_online: false,
            follow: None,
            discovering: false,
            _changed: changed,
        };
        dialog.load(cx);
        if cold {
            dialog.discover(cx);
        }
        dialog
    }

    /// Whether the daemon answers: nothing clones without it.
    fn online(&self, cx: &App) -> bool {
        self.scene_online || crate::state::folders::link(&self.app, self.env, cx).is_some()
    }

    /// For a scene: draws the dialog as a connected daemon would, signed in
    /// to `found`.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_online(&mut self, found: Vec<Source>, cx: &mut Context<'_, Self>) {
        self.scene_online = true;
        self.listings = loading(found);
        self.refilter(cx);
    }

    /// Asks each signed-in forge host for its repositories, through the
    /// daemon, each answer landing on its own.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            for listing in &mut self.listings {
                listing.repositories = Loaded::Failed(failures::of(&ClientError::Disconnected));
            }
            return;
        };
        let env = self.env;
        for listing in &self.listings {
            let source = listing.source.clone();
            let asked = {
                let (client, source) = (client.clone(), source.clone());
                io.run(async move {
                    client
                        .list_forge_repositories(source.forge, source.host, None)
                        .await
                })
            };
            cx.spawn(async move |this, cx| {
                let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
                let _gone = this.update(cx, |this, cx| match answer {
                    _ if this.env != env => {}
                    Ok(repositories) => this.receive(&source, repositories, cx),
                    Err(error) => this.fail(&source, failures::of(&error), cx),
                });
            })
            .detach();
        }
    }

    /// Takes `source`'s repositories, as the daemon or a scene gives them.
    pub(crate) fn receive(
        &mut self,
        source: &Source,
        repositories: Vec<ForgeRepoInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        self.set(source, Loaded::Ready(repositories), cx);
    }

    /// Records why `source` listed nothing.
    pub(crate) fn fail(&mut self, source: &Source, why: String, cx: &mut Context<'_, Self>) {
        self.set(source, Loaded::Failed(why), cx);
    }

    /// Sets what `source` listed and works the rows out again.
    fn set(
        &mut self,
        source: &Source,
        repositories: Loaded<Vec<ForgeRepoInfo>>,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(listing) = self
            .listings
            .iter_mut()
            .find(|listing| listing.source == *source)
        {
            listing.repositories = repositories;
        }
        self.refilter(cx);
    }

    /// Sets the Location, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn set_location(&mut self, location: PathBuf, cx: &mut Context<'_, Self>) {
        self.location = Some(location);
        cx.notify();
    }

    /// Shows a clone of row `selected` running with `log` so far, as the
    /// scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_cloning(
        &mut self,
        selected: usize,
        log: Vec<ensemblr_client::settings::CloneLine>,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = selected;
        self.run.show(log, cx);
    }

    /// Types `text` into the field, as the scenes and tests do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.filter
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        text.trim().clone_into(&mut self.text);
        self.refilter(cx);
    }

    /// The repository the typed text names.
    fn typed(&self) -> Option<Typed> {
        let gitlab_hosts: Vec<String> = self
            .listings
            .iter()
            .filter(|listing| listing.source.forge == Forge::Gitlab)
            .map(|listing| listing.source.host.clone())
            .collect();
        let github = self
            .listings
            .iter()
            .any(|listing| listing.source.forge == Forge::Github);
        parse(&self.text, &gitlab_hosts, github)
    }

    /// Works the shown rows out again.
    fn refilter(&mut self, cx: &mut Context<'_, Self>) {
        let needle = self.text.to_lowercase();
        let typed = self.typed();
        let listed: Vec<Entry> = self
            .listings
            .iter()
            .flat_map(|listing| {
                ready(listing)
                    .iter()
                    .filter(|repository| matches_filter(repository, &needle))
                    .map(|repository| Entry::Listed {
                        source: listing.source.clone(),
                        repository: repository.clone(),
                    })
            })
            .collect();
        let covered = typed.as_ref().is_some_and(|typed| {
            !typed.explicit
                && listed.iter().any(|entry| match entry {
                    Entry::Listed { source, repository } => typed.is(source, &repository.path),
                    Entry::Address => false,
                })
        });
        let mut shown: Vec<Entry> = Vec::new();
        if typed.is_some() && !covered {
            shown.push(Entry::Address);
        }
        shown.extend(listed);
        self.shown = Rc::from(shown);
        self.selected = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// What row `at` clones.
    fn target(&self, at: usize) -> Option<Operand> {
        match self.shown.get(at)? {
            Entry::Address => self.typed().map(|typed| typed.operand()),
            Entry::Listed { source, repository } => Some(source.clone_operand(&repository.path)),
        }
    }

    /// Up moves the selection.
    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(-1, cx);
    }

    /// Down moves the selection.
    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.step(1, cx);
    }

    /// Enter and Ctrl+Enter (⌘↩) both clone.
    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.clone_selected(window, cx);
    }

    /// Moves the selection by `by` rows, wrapping, unless a clone runs.
    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.shown.len();
        if step_row(
            &mut self.selected,
            count,
            self.run.cloning,
            by,
            &self.scroll,
        ) {
            cx.notify();
        }
    }

    /// Asks for another Location.
    fn choose_location(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let picked = crate::state::folders::pick(
            &self.app,
            self.env,
            crate::state::folders::Pick::folder_on(words::LOCATION.get()),
            window,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Some(path) = picked
                .await
                .and_then(|picked| picked.paths.into_iter().next())
            else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.location = Some(path);
                cx.notify();
            });
        })
        .detach();
    }

    /// A click on row `at`: one selects it, a double click clones it, as
    /// Enter and the Clone button do.
    pub(super) fn pick(
        &mut self,
        at: usize,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = at;
        if clicks >= 2 {
            self.clone_selected(window, cx);
        } else {
            cx.notify();
        }
    }

    /// Clones the selected repository, its log shown as it runs, then opens
    /// the Project's first Workspace and closes.
    pub(super) fn clone_selected(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.run.cloning {
            return;
        }
        let Some(repository) = self.target(self.selected) else {
            return;
        };
        let env = self.env;
        let Some((client, io)) = crate::state::folders::link(&self.app, env, cx) else {
            let why = failures::of(&ClientError::Disconnected);
            crate::state::toast::error(window.window_handle(), why, cx);
            return;
        };
        self.run.cloning = true;
        self.run.log.clear();
        cx.notify();
        let location = self.location.clone();
        let mut feed = io.forward(move |sender| async move {
            let log = |line| {
                let _gone = sender.send(Cloned::Line(line));
            };
            let done = match repository {
                Operand::Typed(text) => client.clone_project_logged(text, location, log).await,
                Operand::Hosted { host, path } => {
                    client
                        .clone_hosted_project_logged(host, path, location, log)
                        .await
                }
            };
            let _gone = sender.send(Cloned::Done(done));
        });
        let (app, handle) = (self.app.clone(), window.window_handle());
        cx.spawn_in(window, async move |this, cx| {
            while let Some(cloned) = feed.recv().await {
                match cloned {
                    Cloned::Line(line) => {
                        let _gone = this.update(cx, |this, cx| this.run.push(line, cx));
                    }
                    Cloned::Done(done) => {
                        let shown = this
                            .update_in(cx, |this, window, cx| this.run.finish(&done, window, cx))
                            .unwrap_or(false);
                        let _closed = handle.update(cx, |_, window, cx| {
                            opened(&app, env, done, shown, window, cx);
                        });
                        return;
                    }
                }
            }
        })
        .detach();
    }

    /// The user closed the dialog: a clone still running says it goes on.
    pub(super) fn closed(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let cloning = view.update(cx, |this, _| {
            this.run.dismissed = true;
            this.run.cloning
        });
        if cloning {
            window.push_notification(Notification::info(words::CLONE_GOES_ON), cx);
        }
    }

    /// The foot: Clone repo, or Cloning… while it runs.
    pub(super) fn foot(view: &Entity<Self>, cx: &App) -> AnyElement {
        forge_dialog::foot(view, cx)
    }

    /// Clones on `env` instead: its `gh` and `glab` list the repositories,
    /// and the Location is a folder there.
    fn switch_env(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if crate::ui::folder_browser::move_to(&mut self.env, env, self.run.cloning) {
            self.location = None;
            for listing in &mut self.listings {
                listing.repositories = Loaded::Loading;
            }
            self.refilter(cx);
            self.discover(cx);
        }
    }

    /// Asks the daemon of the Environment picked which forge hosts it is
    /// signed in to, then lists them: this computer's sign-ins say nothing
    /// about another Environment's.
    fn discover(&mut self, cx: &mut Context<'_, Self>) {
        self.follow = None;
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            self.load(cx);
            return;
        };
        let env = self.env;
        self.discovering = true;
        let mut feed = follow_setup(&io, client);
        self.follow = Some(cx.spawn(async move |this, cx| {
            while let Some(answer) = feed.recv().await {
                if this
                    .update(cx, |this, cx| this.discovered(env, answer, cx))
                    .is_err()
                {
                    return;
                }
            }
        }));
    }

    /// Takes the sign-ins `env` reported and lists their repositories; an
    /// answer for an Environment no longer picked is dropped.
    fn discovered(
        &mut self,
        env: EnvironmentId,
        answer: Result<SetupReport, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if env != self.env {
            return;
        }
        match answer {
            Ok(report) if !settled(&report) => {
                self.discovering = true;
                cx.notify();
            }
            Ok(report) => {
                self.discovering = false;
                self.listings = loading(sources(Some(&report)));
                self.refilter(cx);
                self.load(cx);
            }
            Err(error) => {
                self.discovering = false;
                let why = failures::of(&error);
                for listing in &mut self.listings {
                    listing.repositories = Loaded::Failed(why.clone());
                }
                self.refilter(cx);
            }
        }
    }

    /// The choice of Environment to clone on, when there is one.
    fn environment_field(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let this = cx.entity().downgrade();
        super::environment_field(
            &self.app,
            "open-env",
            self.env,
            move |env, cx| {
                let _gone = this.update(cx, |this, cx| this.switch_env(env, cx));
            },
            cx,
        )
    }

    /// What the list says when it has no row: why, in one calm line.
    fn nothing(&self, cx: &App) -> AnyElement {
        let listings = &self.listings;
        if listings.is_empty() && self.discovering {
            return status(open_words::OPEN_LOADING.get(), cx);
        }
        if listings.is_empty() {
            return empty_state(open_words::OPEN_SIGNED_OUT.get(), cx);
        }
        if listings
            .iter()
            .any(|listing| matches!(listing.repositories, Loaded::Loading))
        {
            return status(open_words::OPEN_LOADING.get(), cx);
        }
        let why = listings
            .iter()
            .map(|listing| match &listing.repositories {
                Loaded::Failed(why) => Some(why.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .and_then(|all| all.first().copied());
        match why {
            Some(why) => empty_state(why, cx),
            None => empty_state(open_words::OPEN_NO_RESULTS.get(), cx),
        }
    }

    /// The list's box: the rows, or one line saying why there are none.
    fn list(&self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let shown = Rc::clone(&self.shown);
        let count = shown.len();
        let log = if self.run.log.is_empty() {
            0.
        } else {
            LOG_HEIGHT
        };
        let fits = ((window.viewport_size().height.as_f32() - 460. - log) / ROW)
            .floor()
            .clamp(2., VISIBLE);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole count between 2 and VISIBLE"
        )]
        let list_height = ensemblr_ui::dialog::list_height(count, ROW, fits as usize);
        let typed = self.typed();
        let (selected, cloning) = (self.selected, self.run.cloning);
        let app = self.app.clone();
        let this = cx.entity().downgrade();
        let body = if !self.online(cx) {
            empty_state(words::RECENT_OFFLINE.get(), cx)
        } else if count == 0 {
            self.nothing(cx)
        } else {
            div()
                .relative()
                .child(
                    uniform_list("open-repositories", count, move |range, _, cx| {
                        range
                            .filter_map(|at| Some((at, shown.get(at)?.clone())))
                            .map(|(at, entry)| {
                                let this = this.clone();
                                let row = match (&entry, &typed) {
                                    (Entry::Listed { source, repository }, _) => {
                                        repository_row(&app, source, repository, cx)
                                    }
                                    (Entry::Address, Some(typed)) => address_row(typed, cx),
                                    (Entry::Address, None) => div().into_any_element(),
                                };
                                div()
                                    .id(SharedString::from(format!("open-repository-{at}")))
                                    .h(px(ROW))
                                    .px_2()
                                    .rounded(cx.theme().radius)
                                    .when(at == selected, |row| row.bg(Fill::Selected.color(cx)))
                                    .when(at != selected && !cloning, |row| {
                                        row.hover(|row| row.bg(Fill::Hover.color(cx)))
                                    })
                                    .when(!cloning, |row| {
                                        row.cursor_pointer().on_click(move |click, window, cx| {
                                            let clicks = click.click_count();
                                            let _gone = this.update(cx, |this, cx| {
                                                this.pick(at, clicks, window, cx);
                                            });
                                        })
                                    })
                                    .child(row)
                                    .into_any_element()
                            })
                            .collect()
                    })
                    .h(list_height)
                    .track_scroll(&self.scroll),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll))
                .into_any_element()
        };
        div()
            .w_full()
            .p_1()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(cx.theme().radius_lg)
            .when(self.run.cloning, |list| list.opacity(0.5))
            .child(body)
            .into_any_element()
    }
}

/// What `listing` has listed so far: nothing while it loads or after it failed.
fn ready(listing: &Listing) -> &[ForgeRepoInfo] {
    match &listing.repositories {
        Loaded::Ready(repositories) => repositories,
        _ => &[],
    }
}

/// The listings of `found`, each still loading.
fn loading(found: Vec<Source>) -> Vec<Listing> {
    found
        .into_iter()
        .map(|source| Listing {
            source,
            repositories: Loaded::Loading,
        })
        .collect()
}

/// Whether `repository` answers `needle`, lowercased: in its path or its
/// description; an empty one matches all.
fn matches_filter(repository: &ForgeRepoInfo, needle: &str) -> bool {
    needle.is_empty()
        || repository.path.to_lowercase().contains(needle)
        || repository
            .description
            .as_ref()
            .is_some_and(|text| text.to_lowercase().contains(needle))
}

impl CloneDialog for OpenProjectDialog {
    fn run(&self) -> &CloneRun {
        &self.run
    }

    fn selected_target(&self) -> Option<Operand> {
        self.target(self.selected)
    }

    fn start_clone(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.clone_selected(window, cx);
    }
}

impl Render for OpenProjectDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let list = self.list(window, cx);
        let offline = (!self.online(cx)).then(|| {
            ensemblr_ui::settings_parts::alert(
                IconName::CircleAlert,
                ensemblr_ui::theme::hues(cx).attention,
                failures::of(&ClientError::Disconnected),
                cx,
            )
        });
        v_flex()
            .w_full()
            .gap_4()
            .children(offline)
            .children(self.environment_field(cx))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .child(field(
                open_words::OPEN_ADDRESS.get(),
                Input::new(&self.filter)
                    .h(px(CONTROL))
                    .disabled(self.run.cloning),
            ))
            .child(field(open_words::OPEN_RECENT.get(), list))
            .child(field(
                words::LOCATION.get(),
                location_row(
                    self.location.as_deref(),
                    self.run.cloning,
                    cx.listener(|this, _, window, cx| this.choose_location(window, cx)),
                    cx,
                ),
            ))
            .when(!self.run.log.is_empty(), |form| {
                form.child(log_box(&self.run.log, &self.run.log_scroll, cx))
            })
    }
}

/// The forge's mark in the avatar's place, muted.
fn mark(forge: Option<Forge>, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .size(px(AVATAR))
        .justify_center()
        .child(
            forge_icon(forge)
                .size(px(16.))
                .text_color(cx.theme().muted_foreground),
        )
        .into_any_element()
}

/// The row that clones what was typed: the detected forge's mark, what
/// will be cloned, and the host under it.
fn address_row(typed: &Typed, cx: &App) -> AnyElement {
    h_flex()
        .size_full()
        .gap_3()
        .child(mark(typed.forge, cx))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .justify_center()
                .gap_1()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .child(words::clone_typed(&typed.path)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(typed.host.clone()),
                ),
        )
        .into_any_element()
}

/// A repository: its owner's avatar on GitHub or GitLab's mark, then its
/// path, its pill and its host over its description.
fn repository_row(
    app: &Entity<AppState>,
    source: &Source,
    repository: &ForgeRepoInfo,
    cx: &mut App,
) -> AnyElement {
    let leading = match source.forge {
        Forge::Github => {
            let owner = repository.path.split('/').next().unwrap_or_default();
            owner_avatar(app, owner, px(AVATAR), cx)
        }
        Forge::Gitlab => mark(Some(Forge::Gitlab), cx),
    };
    let muted = cx.theme().muted_foreground;
    let pill_for = |visibility: ForgeVisibility, cx: &App| match visibility {
        ForgeVisibility::Private => Some(pill(PillTone::Neutral, words::PRIVATE, cx)),
        ForgeVisibility::Internal => Some(pill(PillTone::Neutral, open_words::GITLAB_INTERNAL, cx)),
        ForgeVisibility::Public => None,
    };
    h_flex()
        .size_full()
        .gap_3()
        .child(leading)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .justify_center()
                .gap_1()
                .child(
                    h_flex()
                        .min_w_0()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(repository.path.clone()),
                        )
                        .children(pill_for(repository.visibility, cx))
                        .child(
                            div()
                                .flex_none()
                                .ml_auto()
                                .text_small()
                                .text_color(muted)
                                .child(source.host.clone()),
                        ),
                )
                .when_some(repository.description.clone(), |row, description| {
                    row.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .text_color(muted)
                            .child(description),
                    )
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests;
