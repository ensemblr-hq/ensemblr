//! Quick start (phase 15 §1.6): a name, a Parent folder (the root's
//! `repos/` unless changed) and a GitHub owner picker, the user then the
//! organizations, one that can't take a repository disabled and saying
//! why; the one used last is chosen. The picker hides itself when `gh`
//! can't say or the user has no organization. Publishing is best effort:
//! the daemon keeps the local Project with a notice when it fails. It ends
//! with the Project's first Workspace open.

use std::path::PathBuf;

use ensemblr_client::ClientError;
use ensemblr_client::settings::{GhOwners, OwnerKind};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AppContext as _, Context, DismissEvent, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render,
    Styled as _, Subscription, Window, anchored, deferred, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Input, InputEvent, InputState};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex,
    v_flex,
};

use super::owners::{OwnerChoice, choice};
use super::{Loaded, footer, location_row};
use crate::state::app::AppState;
use crate::strings::{failures, notices, setup as words};

/// The owner menu's width.
const MENU_WIDTH: f32 = 240.;

/// What the dialog keeps.
pub(crate) struct QuickStartDialog {
    app: Entity<AppState>,
    name: Entity<InputState>,
    parent: Option<PathBuf>,
    owners: Loaded<GhOwners>,
    /// The owner chosen in the picker.
    owner: Option<String>,
    menu: Option<(Entity<PopupMenu>, Subscription)>,
    creating: bool,
    _changed: Subscription,
}

impl QuickStartDialog {
    pub(super) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(words::NAME_PLACEHOLDER));
        name.update(cx, |name, cx| name.focus(window, cx));
        let changed = cx.subscribe(&name, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let dialog = Self {
            app,
            name,
            parent: None,
            owners: Loaded::Loading,
            owner: None,
            menu: None,
            creating: false,
            _changed: changed,
        };
        dialog.load(cx);
        dialog
    }

    /// Asks `gh` for the owners, through the daemon.
    fn load(&self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        let asked = io.run(async move { client.list_gh_owners().await });
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| match answer {
                Ok(owners) => this.receive(owners, cx),
                Err(error) => {
                    this.owners = Loaded::Failed(failures::of(&error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Takes the owners, as the daemon or a scene gives them.
    pub(crate) fn receive(&mut self, owners: GhOwners, cx: &mut Context<'_, Self>) {
        self.owner = match choice(Some(&owners)) {
            OwnerChoice::Picker { selected, .. } => Some(selected),
            OwnerChoice::Hidden { owner } => owner,
        };
        self.owners = Loaded::Ready(owners);
        cx.notify();
    }

    /// What the owner part shows.
    fn choice(&self) -> OwnerChoice {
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

    /// Types `name` and opens the owner picker, as the scenes do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn fill(&mut self, name: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.name
            .update(cx, |input, cx| input.set_value(name.to_owned(), window, cx));
        self.open_owners(window, cx);
    }

    /// Opens the owner picker, the blocked ones disabled with their reason.
    fn open_owners(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let OwnerChoice::Picker { owners, selected } = self.choice() else {
            return;
        };
        let this = cx.entity().downgrade();
        let menu = PopupMenu::build(window, cx, move |menu, _, _| {
            owners
                .iter()
                .fold(menu.min_w(px(MENU_WIDTH)), |menu, owner| {
                    let login = owner.login.clone();
                    let label = match (owner.kind, owner.blocked) {
                        (OwnerKind::User, _) => format!("{} ({})", owner.login, words::YOU),
                        (_, Some(block)) => format!("{} · {}", owner.login, words::blocked(block)),
                        (_, None) => owner.login.clone(),
                    };
                    let this = this.clone();
                    menu.item(
                        PopupMenuItem::new(label)
                            .checked(owner.login == selected)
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
        });
        menu.focus_handle(cx).focus(window, cx);
        let dismissed = cx.subscribe(&menu, |this, _, _: &DismissEvent, cx| {
            this.menu = None;
            cx.notify();
        });
        self.menu = Some((menu, dismissed));
        cx.notify();
    }

    fn choose_parent(cx: &mut Context<'_, Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(words::PARENT.into()),
        });
        cx.spawn(async move |this, cx| {
            let Some(path) = picked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .and_then(|paths| paths.into_iter().next())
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
    fn create(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        if name.is_empty() || self.creating {
            return;
        }
        let app = self.app.read(cx);
        let (Some(client), Some(io)) = (app.client().cloned(), app.io().cloned()) else {
            return;
        };
        let (parent, owner) = (self.parent.clone(), self.owner.clone());
        self.creating = true;
        cx.notify();
        let asked = io.run(async move { client.create_project(name, parent, owner).await });
        let handle = window.window_handle();
        let app = self.app.clone();
        cx.spawn(async move |this, cx| {
            let answer = asked.await.unwrap_or(Err(ClientError::Disconnected));
            let _gone = this.update(cx, |this, cx| {
                this.creating = false;
                cx.notify();
            });
            let _closed = handle.update(cx, |_, window, cx| match answer {
                Ok(created) => {
                    window.close_dialog(cx);
                    for notice in &created.notices {
                        window.push_notification(Notification::info(notices::of(notice)), cx);
                    }
                    let shown = Some(window.window_handle());
                    app.update(cx, |app, cx| {
                        app.create_workspace(created.project.id, shown, cx).detach();
                    });
                }
                Err(error) => {
                    window.push_notification(Notification::error(failures::of(&error)), cx);
                }
            });
        })
        .detach();
    }
}

impl Render for QuickStartDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let label = |text: &'static str| {
            div()
                .flex_none()
                .w(px(96.))
                .text_sm()
                .text_color(muted)
                .child(text)
        };
        let owner = match self.choice() {
            OwnerChoice::Picker { selected, .. } => {
                let picker = Button::new("owner")
                    .outline()
                    .small()
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(selected)
                            .child(Icon::new(IconName::ChevronDown).size(px(14.))),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_owners(window, cx)));
                Some(
                    h_flex()
                        .w_full()
                        .gap_3()
                        .child(label(words::OWNER))
                        .child(div().relative().child(picker).when_some(
                            self.menu.as_ref(),
                            |picker, (menu, _)| {
                                picker.child(
                                    div().absolute().top_full().left_0().child(
                                        deferred(
                                            anchored()
                                                .anchor(Anchor::TopLeft)
                                                .snap_to_window_with_margin(px(8.))
                                                .child(div().mt_1().child(menu.clone())),
                                        )
                                        .with_priority(crate::ui::open_in::POPUP),
                                    ),
                                )
                            },
                        ))
                        .into_any_element(),
                )
            }
            OwnerChoice::Hidden { owner: None } if !matches!(self.owners, Loaded::Loading) => Some(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(words::LOCAL_ONLY)
                    .into_any_element(),
            ),
            OwnerChoice::Hidden { .. } => None,
        };
        let named = !self.name.read(cx).value().trim().is_empty();
        v_flex()
            .w_full()
            .gap_3()
            .capture_action(cx.listener(Self::on_enter))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(words::QUICK_START_NOTE),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap_3()
                    .child(label(words::NAME))
                    .child(div().flex_1().child(Input::new(&self.name))),
            )
            .child(location_row(
                words::PARENT,
                self.parent.as_deref(),
                cx.listener(|_, _, _, cx| Self::choose_parent(cx)),
                cx,
            ))
            .children(owner)
            .child(footer(
                Button::new("create")
                    .primary()
                    .small()
                    .label(words::CREATE)
                    .loading(self.creating)
                    .disabled(!named || self.creating)
                    .on_click(cx.listener(|this, _, window, cx| this.create(window, cx))),
            ))
    }
}
