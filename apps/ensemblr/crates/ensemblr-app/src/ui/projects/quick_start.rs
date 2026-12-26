//! Quick start (phase 15 §1.6): a name, one Owner select and a Parent
//! folder (the root's `repos/` unless changed). The select lists the owners
//! of every forge the user is signed in to, grouped by host: the user, then
//! the organizations or groups, one that can't take a repository disabled and
//! saying why; the row picked says which forge and host the Project goes to.
//! With no forge signed in the Project stays on this computer, and the dialog
//! says so. Publishing is best effort: the daemon keeps the local Project
//! with a notice when it fails. It ends with the Project's first Workspace
//! open.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;

use ensemblr_client::ClientError;
use ensemblr_client::settings::{ForgeOwner, ForgeOwnerKind, ForgeOwners, ForgeTarget};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::Forge;
use ensemblr_core::setup::SetupReport;
use ensemblr_ui::dialog::{self, Dialog, Size};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::space;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, AppContext as _, Context, DismissEvent, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    anchored, deferred, div, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex, v_flex};

mod parts;

use self::parts::{owner_mark, owners_loading, select_frame, this_computer_only};
use super::open_input::{Source, sources};
use super::owners::{Entry, OwnerChoice, default_pick, entries, takes};
use super::signed_in::{follow_into, settled};
use super::{CONTROL, Loaded, field, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, notices, settings as forge_words, setup as words};
use crate::ui::forge_mark::{forge_tag, self_managed_host};

/// The owner menu's width: the select's.
const MENU_WIDTH: f32 = Size::Medium.pixels() - 2. * space::DIALOG;

/// One forge host the user is signed in to, and what it said about owners.
struct Group {
    target: Source,
    owners: Loaded<ForgeOwners>,
}

/// What one owner's row in the owner menu draws.
struct OwnerLine {
    app: Entity<AppState>,
    forge: Forge,
    host: String,
    /// The owner's path, which its avatar is read by.
    login: String,
    label: String,
    /// Why the owner can't take a repository.
    reason: Option<&'static str>,
}

/// One row of the owner menu.
struct OwnerRow {
    line: OwnerLine,
    /// It is the owner chosen.
    checked: bool,
    /// The owner can't take a repository.
    blocked: bool,
}

/// The name `owner`'s row reads on `forge`: the user's own account says so.
fn owner_label(owner: &ForgeOwner, forge: Forge) -> String {
    match (owner.kind, forge) {
        (ForgeOwnerKind::User, Forge::Github) => words::owner_you(&owner.path),
        (ForgeOwnerKind::User, Forge::Gitlab) => forge_words::gitlab_you(&owner.path),
        (ForgeOwnerKind::Group, _) => owner.path.clone(),
    }
}

/// The menu row for `line`: the owner's avatar, its forge's mark, its name, a
/// self-managed host and why it is blocked.
fn owner_item(line: OwnerLine) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        let OwnerLine {
            app,
            forge,
            host,
            login,
            label,
            reason,
        } = &line;
        let muted = cx.theme().muted_foreground;
        let quiet = move |text: String| div().text_small().text_color(muted).child(text);
        h_flex()
            .gap_2()
            .child(owner_mark(app, *forge, host, login, cx))
            .child(forge_tag(
                SharedString::from(format!("owner-forge-{host}-{login}")),
                Some(*forge),
                host,
                cx,
            ))
            .child(label.clone())
            .when_some(self_managed_host(Some(*forge), host), |row, host| {
                row.child(quiet(host.to_owned()))
            })
            .when_some(*reason, |row, reason| row.child(quiet(reason.to_owned())))
    })
}

/// What the dialog keeps.
pub(crate) struct QuickStartDialog {
    app: Entity<AppState>,
    /// The Environment the Project is made on.
    env: EnvironmentId,
    name: Entity<InputState>,
    parent: Option<PathBuf>,
    /// The forge hosts the user is signed in to, GitHub first, each with
    /// its owners.
    groups: Vec<Group>,
    /// The owner chosen: an index into `groups` and the owner's path.
    chosen: Option<(usize, String)>,
    /// The owner the user picked, by forge host and path: kept through the
    /// sign-in reports, and chosen again when its host lists it as one that
    /// can take a repository.
    picked: Option<(Source, String)>,
    menu: Option<(Entity<PopupMenu>, Subscription)>,
    /// The owner select's, so Tab reaches it and Space opens it.
    owner_focus: FocusHandle,
    /// A scene's daemon, which answers though no client runs.
    scene_online: bool,
    /// Follows the Environment's Setup while the dialog is open; dropped with it.
    follow: Option<Task<()>>,
    /// The sign-in checks of the Environment haven't settled: the owners
    /// can't be asked for yet, and Create waits.
    discovering: bool,
    /// Why the Environment's sign-ins couldn't be followed.
    failed: Option<String>,
    /// Counts each replacement of `groups`; an owner answer carries the one
    /// it was asked under and is dropped when it is older.
    generation: u64,
    _changed: Subscription,
}

impl QuickStartDialog {
    /// Builds the dialog for `app`: its name field, and the owners of every
    /// forge the Setup report says is signed in, following the sign-ins
    /// until they settle. Create is held back only by a report that says they
    /// haven't: before the first one, GitHub alone is offered.
    pub(super) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder_following(window, cx, || words::NAME_PLACEHOLDER)
        });
        let changed = cx.subscribe(&name, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let env = crate::state::folders::own(&app, cx);
        let report = crate::state::prefs::Prefs::get(cx)
            .and_then(|prefs| prefs.setup.read(cx).report().cloned());
        let mut dialog = Self {
            app,
            env,
            name,
            parent: None,
            groups: sources(report.as_ref(), true)
                .into_iter()
                .map(|target| Group {
                    target,
                    owners: Loaded::Loading,
                })
                .collect(),
            chosen: None,
            picked: None,
            menu: None,
            owner_focus: cx.focus_handle(),
            scene_online: false,
            follow: None,
            discovering: false,
            failed: None,
            generation: 0,
            _changed: changed,
        };
        dialog.load(cx);
        if report.as_ref().is_none_or(|report| !settled(report)) {
            dialog.discover(cx);
            dialog.discovering &= report.is_some();
        }
        dialog
    }

    /// Asks each signed-in forge host for the owners, through the daemon.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            let why = failures::of(&ClientError::Disconnected);
            for group in &mut self.groups {
                group.owners = Loaded::Failed(why.clone());
            }
            return;
        };
        let env = self.env;
        let generation = self.generation;
        for group in &self.groups {
            let (forge, host) = (group.target.forge, group.target.host.clone());
            let client = client.clone();
            let target = Source {
                forge,
                host: host.clone(),
            };
            let asked = io.run(async move { client.list_forge_owners(forge, host).await });
            cx.spawn(async move |this, cx| {
                let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
                let _gone = this.update(cx, |this, cx| {
                    this.answered(env, generation, &target, answer, cx);
                });
            })
            .detach();
        }
    }

    /// Takes the owners `target` gave in `env`, asked under `generation`, or
    /// why it gave none; dropped once another Environment is picked, whose
    /// own lookup answers for it, or once the Setup feed has replaced the
    /// groups, and when no group is for `target` any more.
    pub(super) fn answered(
        &mut self,
        env: EnvironmentId,
        generation: u64,
        target: &Source,
        answer: Result<ForgeOwners, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if env != self.env || generation != self.generation {
            return;
        }
        let Some(index) = self.groups.iter().position(|group| group.target == *target) else {
            return;
        };
        match answer {
            Ok(owners) => self.take(index, owners, cx),
            Err(error) => {
                if let Some(group) = self.groups.get_mut(index) {
                    group.owners = Loaded::Failed(failures::of(&error));
                }
                cx.notify();
            }
        }
    }

    /// Keeps the `owners` of the group at `index` and chooses the user's
    /// pick when it is one of them that can take a repository. Failing that,
    /// chooses the group's default owner, unless an earlier group's owner or
    /// the pick is chosen already. `cx` redraws.
    fn take(&mut self, index: usize, owners: ForgeOwners, cx: &mut Context<'_, Self>) {
        let Some(group) = self.groups.get_mut(index) else {
            return;
        };
        let restored = self
            .picked
            .as_ref()
            .filter(|(target, path)| *target == group.target && takes(&owners, path))
            .map(|(_, path)| path.clone());
        let default = default_pick(&owners);
        group.owners = Loaded::Ready(owners);
        let held = self.chosen.as_ref().is_some_and(|(at, path)| {
            *at < index
                || self.picked.as_ref().is_some_and(|(target, picked)| {
                    picked == path
                        && self
                            .groups
                            .get(*at)
                            .is_some_and(|group| group.target == *target)
                })
        });
        if let Some(path) = restored.or_else(|| default.filter(|_| !held)) {
            self.chosen = Some((index, path));
        }
        cx.notify();
    }

    /// Takes the user's pick of the owner at `path` on `target` and closes
    /// the menu; a host no group is for any more is ignored. `cx` redraws.
    pub(super) fn pick(&mut self, target: Source, path: String, cx: &mut Context<'_, Self>) {
        if let Some(index) = self.groups.iter().position(|group| group.target == target) {
            self.chosen = Some((index, path.clone()));
            self.picked = Some((target, path));
        }
        self.menu = None;
        cx.notify();
    }

    /// Replaces the groups with a loading one for each host of `targets`.
    /// What was read from the old ones goes with them: the chosen owner, the
    /// open menu and, by the generation, the answers still on their way.
    fn regroup(&mut self, targets: Vec<Source>) {
        self.generation += 1;
        self.groups = targets
            .into_iter()
            .map(|target| Group {
                target,
                owners: Loaded::Loading,
            })
            .collect();
        self.chosen = None;
        self.menu = None;
    }

    /// For a scene: signed in to GitHub with `github`'s owners, when it has
    /// any, and to each GitLab host of `gitlab` with its own.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_signed_in(
        &mut self,
        github: Option<ForgeOwners>,
        gitlab: Vec<(&str, ForgeOwners)>,
        cx: &mut Context<'_, Self>,
    ) {
        self.scene_online = true;
        let hosts = github
            .map(|owners| (Forge::Github, "github.com", owners))
            .into_iter()
            .chain(
                gitlab
                    .into_iter()
                    .map(|(host, owners)| (Forge::Gitlab, host, owners)),
            )
            .collect::<Vec<_>>();
        self.groups = hosts
            .iter()
            .map(|(forge, host, _)| Group {
                target: Source {
                    forge: *forge,
                    host: (*host).to_owned(),
                },
                owners: Loaded::Loading,
            })
            .collect();
        self.chosen = None;
        self.picked = None;
        for (index, (_, _, owners)) in hosts.into_iter().enumerate() {
            self.take(index, owners, cx);
        }
        cx.notify();
    }

    /// Takes GitHub's owners, as a scene or a test gives them.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn receive(&mut self, owners: &ForgeOwners, cx: &mut Context<'_, Self>) {
        let index = self
            .groups
            .iter()
            .position(|group| group.target.forge == Forge::Github)
            .unwrap_or_else(|| {
                self.groups.insert(
                    0,
                    Group {
                        target: Source {
                            forge: Forge::Github,
                            host: "github.com".to_owned(),
                        },
                        owners: Loaded::Loading,
                    },
                );
                self.chosen = None;
                0
            });
        self.take(index, owners.clone(), cx);
    }

    /// The rows of the owner list, every group's that is in.
    fn entries(&self) -> Vec<Entry> {
        entries(self.groups.iter().map(|group| match &group.owners {
            Loaded::Ready(owners) => Some(owners),
            Loaded::Loading | Loaded::Failed(_) => None,
        }))
    }

    /// What the owner part shows.
    pub(super) fn choice(&self) -> OwnerChoice {
        let entries = self.entries();
        if entries.len() > 1 {
            OwnerChoice::Picker { entries }
        } else {
            OwnerChoice::Hidden
        }
    }

    /// The owner and the forge host the Project is published to; `None`
    /// when it stays on this computer.
    pub(super) fn publish_to(&self) -> Option<(String, Source)> {
        let (index, path) = self.chosen.as_ref()?;
        let group = self.groups.get(*index)?;
        Some((path.clone(), group.target.clone()))
    }

    /// Types `name`, sets the Parent folder and, with `menu`, opens the
    /// owner menu, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fill(
        &mut self,
        name: &str,
        parent: PathBuf,
        menu: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.name
            .update(cx, |input, cx| input.set_value(name.to_owned(), window, cx));
        self.parent = Some(parent);
        if menu {
            self.open_owners(window, cx);
        }
    }

    /// The picker's rows: each group's `entries`, group after group.
    fn owner_rows(&self, entries: &[Entry]) -> Vec<OwnerRow> {
        let chosen = self.chosen.as_ref();
        self.groups
            .iter()
            .enumerate()
            .flat_map(|(index, group)| {
                let Source { forge, host } = &group.target;
                entries
                    .iter()
                    .filter(move |entry| entry.group == index)
                    .map(move |entry| {
                        let owner = &entry.owner;
                        OwnerRow {
                            checked: chosen
                                .is_some_and(|(at, path)| *at == index && *path == owner.path),
                            blocked: owner.blocked.is_some(),
                            line: OwnerLine {
                                app: self.app.clone(),
                                forge: *forge,
                                host: host.clone(),
                                login: owner.path.clone(),
                                label: owner_label(owner, *forge),
                                reason: owner.blocked.map(words::blocked),
                            },
                        }
                    })
            })
            .collect()
    }

    /// Opens the owner picker in `window` with `cx`: each owner after its
    /// forge's mark, a self-managed host beside it, the blocked owners
    /// disabled with their reason.
    fn open_owners(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let OwnerChoice::Picker { entries } = self.choice() else {
            return;
        };
        let owners = self.owner_rows(&entries);
        let this = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            let mut rows = Menu::new();
            for owner in owners {
                let this = this.clone();
                let target = Source {
                    forge: owner.line.forge,
                    host: owner.line.host.clone(),
                };
                let login = owner.line.login.clone();
                rows = rows.item_with_icon(
                    owner_item(owner.line)
                        .checked(owner.checked)
                        .disabled(owner.blocked)
                        .on_click(move |_, _, cx| {
                            let _gone = this.update(cx, |this, cx| {
                                this.pick(target.clone(), login.clone(), cx);
                            });
                        }),
                );
            }
            rows.build(menu.min_w(px(MENU_WIDTH)), window, cx)
        });
        menu.focus_handle(cx).focus(window, cx);
        let dismissed = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some((menu, dismissed));
        cx.notify();
    }

    /// Asks, through `window` and `cx`, for another Parent folder.
    fn choose_parent(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        crate::ui::projects::choose_folder(
            &self.app,
            self.env,
            words::PARENT.get(),
            |this: &mut Self, path| this.parent = Some(path),
            window,
            cx,
        );
    }

    /// Creates the Project, says what went differently and opens its first
    /// Workspace. Answers once the daemon did; a failure is its words.
    pub(super) fn create(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let name = self.name.read(cx).value().trim().to_owned();
        let env = self.env;
        let Some((client, io)) = crate::state::folders::link(&self.app, env, cx) else {
            return Task::ready(Ok(false));
        };
        let parent = self.parent.clone();
        let (owner, forge) = match self.publish_to() {
            Some((owner, target)) => (
                Some(owner),
                (target.forge == Forge::Gitlab).then_some(ForgeTarget {
                    forge: target.forge,
                    host: target.host,
                }),
            ),
            None => (None, None),
        };
        let asked = io.run(async move { client.create_project(name, parent, owner, forge).await });
        let handle = window.window_handle();
        let app = self.app.clone();
        cx.spawn(async move |_, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let created = answer.map_err(|error| failures::of(&error))?;
            let _closed = handle.update(cx, |_, window, cx| {
                for notice in &created.notices {
                    window.push_notification(Notification::info(notices::of(notice)), cx);
                }
                crate::state::folders::open_first_workspace(
                    &app,
                    env,
                    created.project.id,
                    window.window_handle(),
                    cx,
                );
            });
            Ok(true)
        })
    }
}

impl QuickStartDialog {
    /// The owner select: the chosen owner's avatar, forge mark and login, a
    /// self-managed host, and a chevron, with the menu under it while open.
    /// `cx` reads the theme.
    fn owner_select(&self, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let working = dialog::working(cx.entity_id());
        let (forge, host) = self
            .publish_to()
            .map_or((Forge::Github, String::new()), |(_, target)| {
                (target.forge, target.host)
            });
        let selected = self.chosen.as_ref().map(|(_, path)| path.clone());
        let avatar = owner_mark(
            &self.app,
            forge,
            &host,
            selected.as_deref().unwrap_or(""),
            cx,
        );
        let (ring, muted) = (cx.theme().ring, cx.theme().muted_foreground);
        let mark = forge_tag("owner-forge", Some(forge), &host, cx);
        let own_host = self_managed_host(Some(forge), &host).map(str::to_owned);
        let trigger = select_frame(cx)
            .id("owner")
            .track_focus(&self.owner_focus)
            .tab_index(0)
            .tab_stop(!working)
            .focus(|style| style.border_color(ring))
            .cursor_pointer()
            .when(working, |trigger| trigger.opacity(0.5))
            .child(avatar)
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_body()
                    .child(selected.unwrap_or_default()),
            )
            .when_some(own_host, |trigger, host| {
                trigger.child(div().text_small().text_color(muted).child(host))
            })
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(16.))
                    .text_color(muted),
            )
            .when(!working, |trigger| {
                trigger
                    .on_click(cx.listener(|this, _, window, cx| this.open_owners(window, cx)))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "space" | "down") {
                            cx.stop_propagation();
                            this.open_owners(window, cx);
                        }
                    }))
            });
        div().relative().w_full().child(trigger).when_some(
            self.menu.as_ref(),
            |select, (menu, _)| {
                select.child(
                    div().absolute().top_full().left_0().child(
                        deferred(
                            anchored()
                                .anchor(Anchor::TopLeft)
                                .snap_to_window_with_margin(px(ensemblr_ui::menu::EDGE))
                                .child(div().mt_1().child(menu.clone())),
                        )
                        .with_priority(crate::ui::open_in::POPUP),
                    ),
                )
            },
        )
    }
}

impl QuickStartDialog {
    /// The forge asked first among those still loading, whose owners the
    /// select waits for.
    fn loading_forge(&self) -> Option<Forge> {
        self.groups
            .iter()
            .find(|group| matches!(group.owners, Loaded::Loading))
            .map(|group| group.target.forge)
    }

    /// Why no owner came: the sign-ins couldn't be followed, or every group
    /// failed to give one.
    pub(super) fn failure(&self) -> Option<&str> {
        self.failed.as_deref().or_else(|| {
            self.groups.iter().find_map(|group| match &group.owners {
                Loaded::Failed(why) => Some(why.as_str()),
                Loaded::Loading | Loaded::Ready(_) => None,
            })
        })
    }

    /// The choice of Environment to make the Project on, when there is one.
    fn environment_field(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let this = cx.entity().downgrade();
        super::environment_field(
            &self.app,
            "quick-start-env",
            self.env,
            move |env, cx| {
                let _gone = this.update(cx, |this, cx| this.switch_env(env, cx));
            },
            cx,
        )
    }

    /// Makes the Project on `env` instead: its `gh` and `glab` name the
    /// owners, and the Parent folder is one there.
    fn switch_env(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if !crate::ui::folder_browser::move_to(&mut self.env, env, dialog::working(cx.entity_id()))
        {
            return;
        }
        self.parent = None;
        self.chosen = None;
        self.picked = None;
        self.failed = None;
        for group in &mut self.groups {
            group.owners = Loaded::Loading;
        }
        self.generation += 1;
        self.discover(cx);
        cx.notify();
    }

    /// Asks the daemon of the Environment picked which forge hosts it is
    /// signed in to, then asks each for its owners: this computer's sign-ins
    /// say nothing about another Environment's.
    fn discover(&mut self, cx: &mut Context<'_, Self>) {
        self.follow = None;
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            self.load(cx);
            return;
        };
        self.discovering = true;
        self.follow = Some(follow_into(&io, client, self.env, Self::discovered, cx));
    }

    /// Takes the sign-ins `env` reported and asks each host for its owners;
    /// an answer for an Environment no longer picked is dropped. A feed that
    /// failed leaves no owner and no pick, so the Project stays on this
    /// computer, and keeps the words of `answer`'s error. `cx` redraws.
    pub(super) fn discovered(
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
                self.regroup(Vec::new());
            }
            Ok(report) => {
                self.discovering = false;
                self.failed = None;
                self.regroup(sources(Some(&report), true));
                self.load(cx);
            }
            Err(error) => {
                self.discovering = false;
                self.regroup(Vec::new());
                self.picked = None;
                self.failed = Some(failures::of(&error));
            }
        }
        cx.notify();
    }

    /// The generation the groups are asked under, for the tests.
    #[cfg(test)]
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    /// The hosts whose owners are in, for the tests.
    #[cfg(test)]
    pub(super) fn owners_ready(&self) -> Vec<String> {
        self.groups
            .iter()
            .filter(|group| matches!(group.owners, Loaded::Ready(_)))
            .map(|group| group.target.host.clone())
            .collect()
    }

    /// The forge hosts asked for owners, in order, for the tests.
    #[cfg(test)]
    pub(super) fn hosts(&self) -> Vec<String> {
        self.groups
            .iter()
            .map(|group| group.target.host.clone())
            .collect()
    }

    /// Whether a forge is still being asked for its owners: Create waits.
    pub(super) fn loading(&self) -> bool {
        self.discovering || self.loading_forge().is_some()
    }

    /// Whether the daemon is there to make the Project: Create waits for it.
    fn online(&self, cx: &App) -> bool {
        self.scene_online || crate::state::folders::link(&self.app, self.env, cx).is_some()
    }

    /// For a scene: draws the dialog as a connected daemon would.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_online(&mut self, cx: &mut Context<'_, Self>) {
        self.scene_online = true;
        for group in &mut self.groups {
            group.owners = Loaded::Loading;
        }
        cx.notify();
    }

    /// The owner part of the form: the select, a spinner while it loads,
    /// the way the Project stays here, or nothing when there is one owner.
    fn owner_part(&self, online: bool, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let label = forge_words::QUICK_START_OWNER.get();
        if !online {
            return None;
        }
        if let Some(forge) = self
            .loading_forge()
            .or_else(|| self.discovering.then_some(Forge::Github))
        {
            return Some(field(label, owners_loading(forge, cx)).into_any_element());
        }
        if self.groups.is_empty() && self.failed.is_none() {
            return Some(this_computer_only(cx));
        }
        match self.choice() {
            OwnerChoice::Picker { .. } => {
                Some(field(label, self.owner_select(cx)).into_any_element())
            }
            OwnerChoice::Hidden => self.entries().is_empty().then(|| {
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(match self.failure() {
                        Some(why) => SharedString::from(words::kept_local(why)),
                        None => forge_words::QUICK_START_LOCAL_ONLY.get().into(),
                    })
                    .into_any_element()
            }),
        }
    }
}

impl Render for QuickStartDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let online = self.online(cx);
        let offline = (!online).then(|| {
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
            .child(
                div()
                    .text_body()
                    .text_color(muted)
                    .child(words::QUICK_START_NOTE),
            )
            .child(field(
                words::NAME.get(),
                Input::new(&self.name).h(px(CONTROL)).disabled(working),
            ))
            .children(self.owner_part(online, cx))
            .child(field(
                words::PARENT.get(),
                location_row(
                    self.parent.as_deref(),
                    working,
                    cx.listener(|this, _, window, cx| this.choose_parent(window, cx)),
                    cx,
                ),
            ))
    }
}

impl Dialog for QuickStartDialog {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::QUICK_START_TITLE.into())
    }

    fn button(&self, cx: &Context<'_, Self>) -> Option<SharedString> {
        let label = if dialog::working(cx.entity_id()) {
            words::CREATING
        } else {
            words::CREATE
        };
        Some(label.into())
    }

    fn ready(&self, cx: &Context<'_, Self>) -> bool {
        let named = !self.name.read(cx).value().trim().is_empty();
        named && self.online(cx) && !self.loading()
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        self.create(window, cx)
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.name.focus_handle(cx))
    }

    /// A Project still being made says it goes on.
    fn dismissed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if dialog::working(cx.entity_id()) {
            window.push_notification(Notification::info(words::CREATE_GOES_ON), cx);
        }
    }
}

#[cfg(test)]
mod forge_tests {
    use gpui::{AppContext as _, TestAppContext};

    use crate::state::app::AppState;
    use crate::ui::projects::owners::OwnerChoice;
    use crate::ui::projects::{
        show_quick_start, testing_gitlab_owners, testing_owners, testing_self_managed_owners,
    };

    #[gpui::test]
    fn one_list_holds_every_hosts_owners_and_the_row_picked_names_the_forge(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
        let dialog = window.update(|window, cx| show_quick_start(&app, window, cx));
        window.update(|_, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.as_signed_in(
                    Some(testing_owners()),
                    vec![
                        ("gitlab.com", testing_gitlab_owners()),
                        ("git.corp.example", testing_self_managed_owners()),
                    ],
                    cx,
                );
            });
            let dialog = dialog.read(cx);
            assert!(matches!(
                dialog.choice(),
                OwnerChoice::Picker { entries } if entries.len() == 8
            ));
            let (owner, target) = dialog.publish_to().expect("GitHub's last owner is chosen");
            assert_eq!(
                (owner.as_str(), target.host.as_str()),
                ("ensemblr-hq", "github.com")
            );
        });
        window.update(|_, cx| {
            dialog.update(cx, |dialog, _| {
                dialog.chosen = Some((2, "corp/tools".to_owned()));
            });
            let (owner, target) = dialog.read(cx).publish_to().expect("a row is picked");
            assert_eq!(
                (owner.as_str(), target.host.as_str()),
                ("corp/tools", "git.corp.example")
            );
        });
    }

    #[gpui::test]
    fn with_no_forge_signed_in_the_project_stays_on_this_computer(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let (_, window) = cx.add_window_view(|window, cx| {
            let body = cx.new(|_| gpui::Empty);
            gpui::base::Root::new(body, window, cx)
        });
        let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
        let dialog = window.update(|window, cx| show_quick_start(&app, window, cx));
        window.update(|_, cx| {
            dialog.update(cx, |dialog, cx| dialog.as_signed_in(None, Vec::new(), cx));
            let dialog = dialog.read(cx);
            assert!(!dialog.loading());
            assert_eq!(dialog.choice(), OwnerChoice::Hidden);
            assert!(dialog.publish_to().is_none());
        });
    }
}
