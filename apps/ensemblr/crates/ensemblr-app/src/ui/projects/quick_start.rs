//! Quick start (phase 15 §1.6): a name, a GitHub owner select with the
//! owner's avatar, and a Parent folder (the root's `repos/` unless
//! changed). The owner menu lists the user then the
//! organizations, one that can't take a repository disabled and saying
//! why; the one used last is chosen. The picker hides itself when `gh`
//! can't say or the user has no organization. Publishing is best effort:
//! the daemon keeps the local Project with a notice when it fails. It ends
//! with the Project's first Workspace open.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::path::PathBuf;

use ensemblr_client::ClientError;
#[cfg(any(test, feature = "ui-snapshots"))]
use ensemblr_client::settings::GhOwners;
use ensemblr_client::settings::{ForgeOwnerKind, ForgeOwners, ForgeTarget};
use ensemblr_core::EnvironmentId;
use ensemblr_core::forge::Forge;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::menu::Menu;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, AppContext as _, Context, DismissEvent, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, anchored, deferred, div,
    px,
};
use gpui_component::Selectable as _;
use gpui_component::button::Button;
use gpui_component::input::{Enter, Input, InputEvent, InputState};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::spinner::Spinner;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use super::owners::{OwnerChoice, Target, choice, from_gh, targets};
use super::{CONTROL, Loaded, confirm, field, footer, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, notices, setup as words};
use crate::ui::avatar::owner_avatar;

/// The owner menu's width: the select's.
const MENU_WIDTH: f32 = super::WIDTH - 2. * super::PADDING;

/// The avatar in the owner select.
const OWNER_AVATAR: f32 = 20.;

/// What the dialog keeps.
pub(crate) struct QuickStartDialog {
    app: Entity<AppState>,
    /// The Environment the Project is made on.
    env: EnvironmentId,
    name: Entity<InputState>,
    parent: Option<PathBuf>,
    owners: Loaded<ForgeOwners>,
    /// The forges the user is signed in to.
    targets: Vec<Target>,
    /// The one the Project is published to, an index into `targets`.
    target: usize,
    /// The owner chosen in the picker.
    owner: Option<String>,
    menu: Option<(Entity<PopupMenu>, Subscription)>,
    /// The owner select's, so Tab reaches it and Space opens it.
    owner_focus: FocusHandle,
    creating: bool,
    /// The user closed the dialog; a Project still being made goes on.
    dismissed: bool,
    /// A scene's daemon, which answers though no client runs.
    scene_online: bool,
    _changed: Subscription,
}

impl QuickStartDialog {
    /// The field that takes the keyboard once the dialog opens.
    pub(super) fn field(view: &Entity<Self>, cx: &App) -> Entity<InputState> {
        view.read(cx).name.clone()
    }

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
        let mut dialog = Self {
            app,
            env,
            name,
            parent: None,
            owners: Loaded::Loading,
            targets: targets(
                crate::state::prefs::Prefs::get(cx)
                    .and_then(|prefs| prefs.setup.read(cx).report().cloned())
                    .as_ref(),
            ),
            target: 0,
            owner: None,
            menu: None,
            owner_focus: cx.focus_handle(),
            creating: false,
            dismissed: false,
            scene_online: false,
            _changed: changed,
        };
        dialog.load(cx);
        dialog
    }

    /// Asks `gh` for the owners, through the daemon.
    fn load(&mut self, cx: &mut Context<'_, Self>) {
        let Some((client, io)) = crate::state::folders::link(&self.app, self.env, cx) else {
            // Nothing to ask: say so instead of loading for ever.
            self.owners = Loaded::Failed(failures::of(&ClientError::Disconnected));
            return;
        };
        let target = self.target();
        let env = self.env;
        let asked = io.run(async move {
            match target.forge {
                Forge::Github => client.list_gh_owners().await.map(|owners| from_gh(&owners)),
                Forge::Gitlab => client.list_forge_owners(Forge::Gitlab, target.host).await,
            }
        });
        let shown = self.target;
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                if this.target == shown {
                    this.answered(env, answer, cx);
                }
            });
        })
        .detach();
    }

    /// Takes `env`'s owners, or why `gh` gave none; dropped once another
    /// Environment is picked, whose own lookup answers for it.
    pub(super) fn answered(
        &mut self,
        env: EnvironmentId,
        answer: Result<ForgeOwners, ClientError>,
        cx: &mut Context<'_, Self>,
    ) {
        if env != self.env {
            return;
        }
        match answer {
            Ok(owners) => self.receive_forge(owners, cx),
            Err(error) => {
                self.owners = Loaded::Failed(failures::of(&error));
                cx.notify();
            }
        }
    }

    /// For a scene: signed in to GitHub and to `hosts` on GitLab, publishing
    /// to the first of them, whose `owners` are in.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_gitlab(
        &mut self,
        hosts: &[&str],
        owners: ForgeOwners,
        cx: &mut Context<'_, Self>,
    ) {
        self.scene_online = true;
        self.targets = std::iter::once(Target {
            forge: Forge::Github,
            host: "github.com".to_owned(),
        })
        .chain(hosts.iter().map(|host| Target {
            forge: Forge::Gitlab,
            host: (*host).to_owned(),
        }))
        .collect();
        self.target = 1;
        self.receive_forge(owners, cx);
    }

    /// The forge and host the Project is published to.
    fn target(&self) -> Target {
        self.targets.get(self.target).cloned().unwrap_or(Target {
            forge: Forge::Github,
            host: "github.com".to_owned(),
        })
    }

    /// Takes GitHub's owners, as a scene gives them.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn receive(&mut self, owners: &GhOwners, cx: &mut Context<'_, Self>) {
        self.receive_forge(from_gh(owners), cx);
    }

    /// Takes the owners of the chosen forge.
    pub(crate) fn receive_forge(&mut self, owners: ForgeOwners, cx: &mut Context<'_, Self>) {
        self.owner = match choice(Some(&owners)) {
            OwnerChoice::Picker { selected, .. } => Some(selected),
            OwnerChoice::Hidden { owner } => owner,
        };
        self.owners = Loaded::Ready(owners);
        cx.notify();
    }

    /// What the owner part shows.
    pub(super) fn choice(&self) -> OwnerChoice {
        match &self.owners {
            Loaded::Ready(owners) => match choice(Some(owners)) {
                OwnerChoice::Picker { owners, .. } => OwnerChoice::Picker {
                    owners,
                    selected: self.owner.clone().unwrap_or_default(),
                },
                hidden @ OwnerChoice::Hidden { .. } => hidden,
            },
            Loaded::Loading | Loaded::Failed(_) => OwnerChoice::Hidden { owner: None },
        }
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

    /// Opens the owner picker, the blocked ones disabled with their reason.
    fn open_owners(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let OwnerChoice::Picker { owners, selected } = self.choice() else {
            return;
        };
        let this = cx.entity().downgrade();
        let app = self.app.clone();
        let forge = self.target().forge;
        let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
            owners
                .iter()
                .fold(Menu::new(), |rows, owner| {
                    let login = owner.path.clone();
                    let label = match (owner.kind, forge) {
                        (ForgeOwnerKind::User, Forge::Github) => words::owner_you(&owner.path),
                        (ForgeOwnerKind::User, Forge::Gitlab) => {
                            crate::strings::settings::gitlab_you(&owner.path)
                        }
                        (ForgeOwnerKind::Group, _) => owner.path.clone(),
                    };
                    // A blocked owner's reason, beside its name in the muted ink.
                    let reason = owner.blocked.map(words::blocked);
                    let (this, app, shown) = (this.clone(), app.clone(), login.clone());
                    rows.item_with_icon(
                        // Each owner with its avatar, as the select shows it.
                        PopupMenuItem::element(move |_, cx| {
                            h_flex()
                                .gap_2()
                                .child(owner_mark(&app, forge, &shown, cx))
                                .child(label.clone())
                                .when_some(reason, |row, reason| {
                                    row.child(
                                        div()
                                            .text_small()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(reason),
                                    )
                                })
                        })
                        .checked(owner.path == selected)
                        .disabled(owner.blocked.is_some())
                        .on_click(move |_, _, cx| {
                            let _gone = this.update(cx, |this, cx| {
                                this.owner = Some(login.clone());
                                this.menu = None;
                                cx.notify();
                            });
                        }),
                    )
                })
                .build(menu.min_w(px(MENU_WIDTH)), window, cx)
        });
        menu.focus_handle(cx).focus(window, cx);
        let dismissed = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some((menu, dismissed));
        cx.notify();
    }

    fn choose_parent(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let picked = crate::state::folders::pick(
            &self.app,
            self.env,
            crate::state::folders::Pick::folder_on(words::PARENT.get()),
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
                this.parent = Some(path);
                cx.notify();
            });
        })
        .detach();
    }

    fn on_enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.stop_propagation();
        self.create(window, cx);
    }

    /// Creates the Project, says what went differently, opens its first
    /// Workspace and closes.
    pub(super) fn create(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        // Not before the owners are in: the Project would stay local
        // without the user having seen where it could go.
        if name.is_empty() || self.creating || self.loading() {
            return;
        }
        let env = self.env;
        let Some((client, io)) = crate::state::folders::link(&self.app, env, cx) else {
            return;
        };
        let (parent, owner) = (self.parent.clone(), self.owner.clone());
        let target = self.target();
        let forge = (target.forge == Forge::Gitlab).then_some(ForgeTarget {
            forge: target.forge,
            host: target.host,
        });
        self.creating = true;
        cx.notify();
        let asked = io.run(async move { client.create_project(name, parent, owner, forge).await });
        let handle = window.window_handle();
        let app = self.app.clone();
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            // Closed meanwhile, the dialog isn't the one on top to close;
            // its Project still gets its first Workspace.
            let shown = this
                .update(cx, |this, cx| {
                    this.creating = false;
                    cx.notify();
                    !this.dismissed
                })
                .unwrap_or(false);
            let _closed = handle.update(cx, |_, window, cx| match answer {
                Ok(created) => {
                    if shown {
                        window.close_dialog(cx);
                    }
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
                }
                Err(error) => {
                    window.push_notification(Notification::error(failures::of(&error)), cx);
                }
            });
        })
        .detach();
    }
}

impl QuickStartDialog {
    /// The owner select: the chosen owner's avatar and login, and a
    /// chevron, with the menu under it while open.
    fn owner_select(&self, selected: String, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let avatar = owner_mark(&self.app, self.target().forge, &selected, cx);
        let (ring, muted) = (cx.theme().ring, cx.theme().muted_foreground);
        let trigger = select_frame(cx)
            .id("owner")
            .track_focus(&self.owner_focus)
            .tab_index(0)
            .tab_stop(!self.creating)
            .focus(|style| style.border_color(ring))
            .cursor_pointer()
            .when(self.creating, |trigger| trigger.opacity(0.5))
            .child(avatar)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_body()
                    .child(selected),
            )
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(px(16.))
                    .text_color(muted),
            )
            .when(!self.creating, |trigger| {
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

/// An owner's picture: its avatar on GitHub, GitLab's mark on GitLab, which
/// has no avatar the app can ask for.
fn owner_mark(app: &Entity<AppState>, forge: Forge, owner: &str, cx: &mut App) -> AnyElement {
    match forge {
        Forge::Github => owner_avatar(app, owner, px(OWNER_AVATAR), cx),
        Forge::Gitlab => crate::ui::forge_mark::forge_icon(Some(Forge::Gitlab))
            .size(px(16.))
            .text_color(cx.theme().muted_foreground)
            .into_any_element(),
    }
}

/// The owner select's frame: an input's height, border and corners.
fn select_frame(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .h(px(CONTROL))
        .px_3()
        .gap_2()
        .border_1()
        .border_color(theme.input)
        .rounded(theme.radius)
}

/// The owner select while `gh` is asked: the select's frame with a spinner
/// in it, so the dialog keeps its height when the owners come.
fn owners_loading(forge: Forge, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    select_frame(cx)
        .text_color(muted)
        .child(Spinner::new().small().color(muted))
        .child(div().text_body().child(match forge {
            Forge::Github => words::OWNERS_LOADING.get(),
            Forge::Gitlab => crate::strings::settings::QUICK_START_GITLAB_LOADING.get(),
        }))
}

impl QuickStartDialog {
    /// The owner field's label: GitHub's owner or GitLab's group.
    fn owner_label(&self) -> &'static str {
        match self.target().forge {
            Forge::Github => words::OWNER.get(),
            Forge::Gitlab => crate::strings::settings::QUICK_START_GITLAB_OWNER.get(),
        }
    }

    /// Publishes to the forge at `index` of the targets instead, and asks it
    /// for its owners.
    pub(crate) fn choose_target(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if self.creating || index == self.target || index >= self.targets.len() {
            return;
        }
        self.target = index;
        self.owner = None;
        self.owners = Loaded::Loading;
        self.load(cx);
        cx.notify();
    }

    /// The choice of forge: one button per signed-in forge and host, shown
    /// when there are two or more.
    fn forge_field(&self, online: bool, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        (online && self.targets.len() > 1).then(|| {
            let buttons = self.targets.iter().enumerate().map(|(at, target)| {
                Button::new(("quick-start-forge", at))
                    .outline()
                    .h(px(CONTROL))
                    .px_3()
                    .icon(crate::ui::forge_mark::forge_icon(Some(target.forge)))
                    .label(crate::strings::settings::forge_choice(
                        Some(target.forge),
                        &target.host,
                    ))
                    .selected(at == self.target)
                    .disabled(self.creating)
                    .on_click(cx.listener(move |this, _, _, cx| this.choose_target(at, cx)))
            });
            field(
                crate::strings::settings::QUICK_START_FORGE.get(),
                h_flex().gap_2().flex_wrap().children(buttons),
            )
            .into_any_element()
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

    /// Makes the Project on `env` instead: its `gh` names the owners, and
    /// the Parent folder is one there.
    fn switch_env(&mut self, env: EnvironmentId, cx: &mut Context<'_, Self>) {
        if !crate::ui::folder_browser::move_to(&mut self.env, env, self.creating) {
            return;
        }
        self.parent = None;
        self.owner = None;
        self.owners = Loaded::Loading;
        self.load(cx);
        cx.notify();
    }

    /// Whether `gh` is still being asked for the owners: Create waits.
    fn loading(&self) -> bool {
        matches!(self.owners, Loaded::Loading)
    }

    /// Whether the daemon is there to make the Project: Create waits for it.
    fn online(&self, cx: &App) -> bool {
        self.scene_online || crate::state::folders::link(&self.app, self.env, cx).is_some()
    }

    /// For a scene: draws the dialog as a connected daemon would.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn as_online(&mut self, cx: &mut Context<'_, Self>) {
        self.scene_online = true;
        // Its `gh` hasn't answered yet: a scene feeds the owners itself.
        self.owners = Loaded::Loading;
        cx.notify();
    }
}

impl Render for QuickStartDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let online = self.online(cx);
        // Without the daemon nothing can be made, local or not: a warning
        // banner over the form says why, and Create waits.
        let offline = (!online).then(|| {
            ensemblr_ui::settings_parts::alert(
                IconName::CircleAlert,
                ensemblr_ui::theme::hues(cx).attention,
                failures::of(&ClientError::Disconnected),
                cx,
            )
        });
        let owner = match self.choice() {
            _ if !online => None,
            _ if self.loading() => Some(
                field(self.owner_label(), owners_loading(self.target().forge, cx))
                    .into_any_element(),
            ),
            OwnerChoice::Picker { selected, .. } => {
                Some(field(self.owner_label(), self.owner_select(selected, cx)).into_any_element())
            }
            OwnerChoice::Hidden { owner: None } => Some(
                div()
                    .text_body()
                    .text_color(muted)
                    .child(match &self.owners {
                        Loaded::Failed(why) => gpui::SharedString::from(words::kept_local(why)),
                        _ => gpui::SharedString::from(match self.target().forge {
                            Forge::Github => words::LOCAL_ONLY.get(),
                            Forge::Gitlab => {
                                crate::strings::settings::QUICK_START_GITLAB_LOCAL_ONLY.get()
                            }
                        }),
                    })
                    .into_any_element(),
            ),
            OwnerChoice::Hidden { .. } => None,
        };
        v_flex()
            .w_full()
            .gap_4()
            .capture_action(cx.listener(Self::on_enter))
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
                Input::new(&self.name)
                    .h(px(CONTROL))
                    .disabled(self.creating),
            ))
            .children(self.forge_field(online, cx))
            .children(owner)
            .child(field(
                words::PARENT.get(),
                location_row(
                    self.parent.as_deref(),
                    self.creating,
                    cx.listener(|this, _, window, cx| this.choose_parent(window, cx)),
                    cx,
                ),
            ))
    }
}

impl QuickStartDialog {
    /// The user closed the dialog: a Project still being made says it goes
    /// on.
    pub(super) fn closed(view: &Entity<Self>, window: &mut Window, cx: &mut App) {
        let creating = view.update(cx, |this, _| {
            this.dismissed = true;
            this.creating
        });
        if creating {
            window.push_notification(Notification::info(words::CREATE_GOES_ON), cx);
        }
    }

    /// The foot: Create, busy while it works.
    pub(super) fn foot(view: &Entity<Self>, cx: &App) -> AnyElement {
        let this = view.read(cx);
        let named = !this.name.read(cx).value().trim().is_empty();
        let ready = this.online(cx) && !this.loading();
        let view = view.clone();
        footer(
            confirm(
                "create",
                words::CREATE.get(),
                this.creating.then_some(words::CREATING.get()),
            )
            .disabled((!named || !ready) && !this.creating)
            .on_click(move |_, window, cx| {
                view.update(cx, |this, cx| this.create(window, cx));
            }),
            cx,
        )
    }
}

#[cfg(test)]
mod forge_tests {
    use gpui::{AppContext as _, TestAppContext};

    use crate::state::app::AppState;
    use crate::ui::projects::{show_quick_start, testing_gitlab_owners};

    #[gpui::test]
    fn choosing_the_gitlab_forge_asks_for_its_groups_and_labels_them(cx: &mut TestAppContext) {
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
                dialog.as_gitlab(&["gitlab.com"], testing_gitlab_owners(), cx);
            });
            let dialog = dialog.read(cx);
            assert_eq!(dialog.owner.as_deref(), Some("acme/platform"));
            assert_eq!(dialog.owner_label(), "GitLab group");
        });
        window.update(|_, cx| {
            dialog.update(cx, |dialog, cx| dialog.choose_target(0, cx));
            let dialog = dialog.read(cx);
            assert_eq!(dialog.owner_label(), "GitHub owner");
            assert!(dialog.owner.is_none());
        });
    }
}
