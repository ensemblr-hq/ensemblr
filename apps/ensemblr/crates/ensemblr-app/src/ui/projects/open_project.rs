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
use ensemblr_ui::dialog::{self, Dialog};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, UniformListScrollHandle,
    Window, div, px, uniform_list,
};
use gpui_component::input::{Input, InputEvent, InputState, MoveDown, MoveUp};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, IconName, WindowExt as _, h_flex, v_flex};

use super::forge_dialog::{
    AVATAR, CloneLog, Cloned, LOG_HEIGHT, ROW, VISIBLE, empty_state, log_box, status, step_row,
};
use super::open_input::{Operand, Source, Typed, parse, sources};
use super::signed_in::{follow_into, settled};
use super::{CONTROL, Loaded, field, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, settings as open_words, setup as words};
use crate::ui::avatar::repository_avatar;
use crate::ui::forge_mark::{forge_icon, forge_tag, self_managed_host};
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

impl Entry {
    /// Returns whether `other` is the same row: the typed address, or the
    /// same repository of the same host.
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Address, Self::Address) => true,
            (
                Self::Listed { source, repository },
                Self::Listed {
                    source: there,
                    repository: listed,
                },
            ) => source == there && repository.path == listed.path,
            _ => false,
        }
    }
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
    /// The clone's log.
    log: CloneLog,
    /// A scene's clone, which never ends.
    #[cfg(any(test, feature = "ui-snapshots"))]
    scene_cloning: bool,
    /// A scene's daemon, which answers though no client runs.
    scene_online: bool,
    /// Follows the Environment's Setup while the dialog is open; dropped with it.
    follow: Option<Task<()>>,
    /// The sign-in checks of the Environment haven't settled: no host is
    /// known to be signed out yet.
    discovering: bool,
    /// Why the Environment's sign-ins couldn't be followed.
    failed: Option<String>,
    /// The row the user moved the selection to since typing last: an answer
    /// keeps the selection on it.
    picked: Option<Entry>,
    _changed: Subscription,
}

mod view;

impl OpenProjectDialog {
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
                this.picked = None;
                this.refilter(cx);
            }
        });
        let env = crate::state::folders::own(&app, cx);
        let report = crate::state::prefs::Prefs::get(cx)
            .and_then(|prefs| prefs.setup.read(cx).report().cloned());
        let cold = report.as_ref().is_none_or(|report| !settled(report));
        let found = sources(report.as_ref(), false);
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
            log: CloneLog::new(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            scene_cloning: false,
            scene_online: false,
            follow: None,
            discovering: false,
            failed: None,
            picked: None,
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
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.selected = selected;
        for line in log {
            self.log.push(line, cx);
        }
        self.scene_cloning = true;
        dialog::submit(window, cx);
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
        self.picked = None;
        self.refilter(cx);
    }

    /// The repository the typed text names. A path without a host names
    /// none while the sign-ins that decide its host are still being checked.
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
        parse(&self.text, &gitlab_hosts, github).filter(|typed| typed.explicit || !self.discovering)
    }

    /// Works the shown rows out again, the selection staying on the
    /// repository the user moved it to, else on the first. A picked address
    /// a listing now covers stays on that listed repository.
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
        self.selected = self
            .picked
            .as_ref()
            .and_then(|picked| {
                shown
                    .iter()
                    .position(|entry| entry.same(picked))
                    .or_else(|| {
                        let typed = typed
                            .as_ref()
                            .filter(|_| covered && matches!(picked, Entry::Address))?;
                        shown.iter().position(|entry| match entry {
                            Entry::Listed { source, repository } => {
                                typed.is(source, &repository.path)
                            }
                            Entry::Address => false,
                        })
                    })
            })
            .unwrap_or(0);
        self.shown = Rc::from(shown);
        self.scroll
            .scroll_to_item(self.selected, ScrollStrategy::Top);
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

    /// Moves the selection by `by` rows, wrapping, unless a clone runs.
    fn step(&mut self, by: isize, cx: &mut Context<'_, Self>) {
        let count = self.shown.len();
        if step_row(
            &mut self.selected,
            count,
            dialog::working(cx.entity_id()),
            by,
            &self.scroll,
        ) {
            self.picked = self.shown.get(self.selected).cloned();
            cx.notify();
        }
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

impl Dialog for OpenProjectDialog {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(open_words::OPEN_TITLE.into())
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::CLONING
        } else {
            words::CLONE
        };
        Some(label.into())
    }

    fn ready(&self, _cx: &Context<'_, Self>) -> bool {
        self.target(self.selected).is_some()
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.clone_selected(window, cx)
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.filter.focus_handle(cx))
    }

    /// A clone still running says it goes on.
    fn dismissed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if dialog::working(cx.entity_id()) {
            window.push_notification(Notification::info(words::CLONE_GOES_ON), cx);
        }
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
        let working = dialog::working(cx.entity_id());
        v_flex()
            .w_full()
            .gap_4()
            .children(offline)
            .children(self.environment_field(cx))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .child(field(
                open_words::OPEN_ADDRESS.get(),
                Input::new(&self.filter).h(px(CONTROL)).disabled(working),
            ))
            .child(field(open_words::OPEN_RECENT.get(), list))
            .child(field(
                words::LOCATION.get(),
                location_row(
                    self.location.as_deref(),
                    working,
                    cx.listener(|this, _, window, cx| this.choose_location(window, cx)),
                    cx,
                ),
            ))
            .when(!self.log.lines.is_empty(), |form| {
                form.child(log_box(&self.log.lines, &self.log.scroll, cx))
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
/// will be cloned, and a self-managed host under it.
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
                .when_some(
                    self_managed_host(typed.forge, &typed.host),
                    |lines, host| {
                        lines.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(host.to_owned()),
                        )
                    },
                ),
        )
        .into_any_element()
}

/// A repository: its owner's avatar on GitHub or its own on GitLab, then its
/// path, its pill and its host over its description.
fn repository_row(
    app: &Entity<AppState>,
    source: &Source,
    repository: &ForgeRepoInfo,
    cx: &mut App,
) -> AnyElement {
    let leading = repository_avatar(
        app,
        source.forge,
        &source.host,
        &repository.path,
        px(AVATAR),
        cx,
    );
    let muted = cx.theme().muted_foreground;
    let mark = forge_tag(
        SharedString::from(format!(
            "repository-forge-{}-{}",
            source.host, repository.path
        )),
        Some(source.forge),
        &source.host,
        cx,
    );
    let host = self_managed_host(Some(source.forge), &source.host).map(str::to_owned);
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
                        .child(mark)
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(repository.path.clone()),
                        )
                        .children(pill_for(repository.visibility, cx))
                        .when_some(host, |line, host| {
                            line.child(
                                div()
                                    .flex_none()
                                    .ml_auto()
                                    .text_small()
                                    .text_color(muted)
                                    .child(host),
                            )
                        }),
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
