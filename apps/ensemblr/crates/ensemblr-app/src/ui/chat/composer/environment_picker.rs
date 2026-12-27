//! The composer's Environment picker (phase 19, ADR 0189): on a draft tab of
//! a Workspace nothing has happened in, a button beside the model's names the
//! Machine it runs on and lists the others. Picking one makes the Workspace
//! again there and removes this empty one; once a message is sent the button
//! is gone. It shows only with more than one Environment in the app's list.

use ensemblr_ui::parts::MenuCaret as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::Disableable as _;
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use super::ComposerView;
use crate::model::environment_picker::{Choice, PickerFacts, Switching};
use crate::strings::picker as words;

/// Whether the menu shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Menu {
    #[default]
    Closed,
    Open,
}

/// The menu's width.
const MENU_WIDTH: f32 = 288.;

impl ComposerView {
    /// The button and its menu, or nothing when this isn't an untouched
    /// Workspace's draft or the app has only one Environment.
    pub(super) fn environment_picker(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let facts = self.facts.environment.clone()?;
        let running = facts.switching.as_ref().is_some_and(Switching::running);
        let blocked = facts.held || running;
        let workspace = self.state.read(cx).workspace();
        let app = self.state.read(cx).app().clone();
        let view = cx.entity().downgrade();
        let tip = if facts.held {
            words::PICKER_HELD
        } else {
            words::PICKER_TIP
        };
        let current = facts.current.clone();
        Some(
            ensemblr_ui::chrome::overlay(Popover::new("composer-environment"), cx)
                .anchor(Anchor::BottomLeft)
                .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
                .p_0()
                .open(self.environment_menu == Menu::Open && !blocked)
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.set_environment_open(*open, cx);
                }))
                .trigger(
                    Button::new("composer-environment-button")
                        .ghost()
                        .icon(Icon::default().path("icons/server.svg"))
                        .label(current)
                        .disabled(blocked)
                        .menu_caret(blocked)
                        .tip(Tip::new(tip))
                        .probe("composer-environment-button"),
                )
                .content(move |_, _, cx| menu(&facts, &app, &view, workspace, cx))
                .into_any_element(),
        )
    }

    /// Opens the menu when this is the draft in front, which Switch
    /// Environment asks for.
    pub(super) fn open_environment_picker(&mut self, cx: &mut Context<'_, Self>) {
        let state = self.state.read(cx);
        let front = state
            .app()
            .read(cx)
            .chat()
            .workspaces
            .get(&state.workspace())
            .and_then(|tabs| tabs.active);
        let free = self.facts.environment.as_ref().is_some_and(|facts| {
            !facts.held && !facts.switching.as_ref().is_some_and(Switching::running)
        });
        if free && front.is_none_or(|active| active == self.tab) {
            self.set_environment_open(true, cx);
        }
    }

    /// Opens or closes the menu.
    pub(super) fn set_environment_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        let menu = if open { Menu::Open } else { Menu::Closed };
        if self.environment_menu != menu {
            self.environment_menu = menu;
            cx.notify();
        }
    }

    /// Why the last switch stopped, in the box above the toolbar, with a way
    /// to dismiss it.
    pub(super) fn switch_error(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let error = self
            .facts
            .environment
            .as_ref()?
            .switching
            .as_ref()?
            .error
            .clone()?;
        let state = self.state.clone();
        Some(
            h_flex()
                .id("composer-switch-error")
                .probe("composer-switch-error")
                .w_full()
                .gap_2()
                .px_3()
                .pb_2()
                .items_start()
                .text_small()
                .text_color(cx.theme().danger)
                .child(div().flex_1().min_w_0().child(error))
                .child(
                    Button::new("composer-switch-dismiss")
                        .ghost()
                        .icon(IconName::Close)
                        .tip(Tip::new(crate::strings::picker::DISMISS))
                        .on_click(move |_, _, cx| {
                            let (app, workspace) = {
                                let state = state.read(cx);
                                (state.app().clone(), state.workspace())
                            };
                            app.update(cx, |app, cx| app.cancel_switch(workspace, cx));
                        }),
                )
                .into_any_element(),
        )
    }

    /// Opens the menu without the pointer, for the scenes.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_environment_menu(&mut self, cx: &mut Context<'_, Self>) {
        self.set_environment_open(true, cx);
    }

    /// Whether the button shows, for the tests.
    #[cfg(test)]
    pub(crate) fn shows_environment_picker(&self) -> bool {
        self.facts.environment.is_some()
    }
}

/// Returns the menu `facts` describes for `workspace`: each Environment,
/// which `app` switches to and `view` closes on, drawn through `cx`.
fn menu(
    facts: &PickerFacts,
    app: &gpui::Entity<crate::state::app::AppState>,
    view: &gpui::WeakEntity<ComposerView>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> AnyElement {
    v_flex()
        .w(px(MENU_WIDTH))
        .py_1()
        .probe("composer-environment-menu")
        .child(
            div()
                .px_3()
                .py_1()
                .text_small()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(words::PICKER_HEADING),
        )
        .children(
            facts
                .choices
                .iter()
                .enumerate()
                .map(|(at, choice)| entry(at, choice, app, view, workspace, cx)),
        )
        .child(
            div()
                .mt_1()
                .px_3()
                .pt_2()
                .pb_1()
                .border_t_1()
                .border_color(cx.theme().border)
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(words::PICKER_NOTE),
        )
        .into_any_element()
}

/// Returns row `at` of the menu, for `choice`: picking it moves `workspace`
/// in `app` and closes the menu of `view`.
fn entry(
    at: usize,
    choice: &Choice,
    app: &gpui::Entity<crate::state::app::AppState>,
    view: &gpui::WeakEntity<ComposerView>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> AnyElement {
    let pickable = choice.unavailable.is_none() && !choice.current;
    let said: Option<SharedString> = match &choice.unavailable {
        Some(why) => Some(words::unavailable(why).into()),
        None if choice.clones && !choice.current => Some(words::CLONES_FIRST.into()),
        None => None,
    };
    let (app, view, env) = (app.clone(), view.clone(), choice.env);
    let row = h_flex()
        .id(ElementId::NamedInteger(
            "composer-environment-entry".into(),
            at as u64,
        ))
        .probe(format!("composer-environment-entry-{at}"))
        .h(px(32.))
        .gap_2()
        .px_3()
        .text_body()
        .text_color(if choice.unavailable.is_some() {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        })
        .child(div().flex_none().w(px(14.)).when(choice.current, |slot| {
            slot.child(Icon::new(IconName::Check).size(px(14.)))
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(choice.name.clone()),
        )
        .children(said.map(|said| {
            div()
                .flex_none()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(said)
        }));
    if pickable {
        row.cursor_pointer()
            .hover(|style| style.bg(Fill::Hover.color(cx)))
            .on_click(move |_, _, cx| {
                let _gone = view.update(cx, |this, cx| this.set_environment_open(false, cx));
                app.update(cx, |app, cx| {
                    app.switch_environment(workspace, env, cx);
                });
            })
            .into_any_element()
    } else {
        row.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{Client, SessionState, WorkspacesEvent};
    use ensemblr_core::EnvironmentId;
    use ensemblr_core::attachment::{Attachment, AttachmentKind};
    use ensemblr_core::message::{Message, Token};
    use gpui::{AppContext as _, Context, TestAppContext, VisualTestContext};
    use serde_json::{Value, json};

    use crate::command::chat::ChatTabCommand;
    use crate::model::chat::TabKey;
    use crate::model::workspaces::Everything;
    use crate::model::workspaces::testing::{project, workspace, workspace_id};
    use crate::state::app::{AppState, Feed};
    use crate::state::chat::composer::{ComposerEvent, ComposerState};
    use crate::state::fake_daemon::{FakeDaemon, gate};
    use crate::strings::chat::composer as words;
    use crate::ui::chat::composer::ComposerView;
    use crate::ui::chat::view::ChatTabsView;
    use crate::ui::chat::view::tests::{connected, fake, field, run, session, settle, window};

    fn env(n: u128) -> EnvironmentId {
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
    }

    /// Workspace 1, untouched, selected, of a Project both Environments
    /// clone.
    fn two_environments(cx: &mut TestAppContext) -> gpui::Entity<AppState> {
        cx.update(ensemblr_ui::theme::init);
        let origin = Some("github.com/you/ensemblr".to_owned());
        let (mut mine, mut theirs) = (project(1, "ensemblr"), project(101, "ensemblr"));
        mine.origin.clone_from(&origin);
        theirs.origin = origin;
        let mut app = AppState::offline();
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![mine],
            workspaces: vec![workspace(1, 1, "One")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        let app = app.with_own_environment(env(1)).with_ready_environment(
            env(2),
            "Studio server",
            Everything {
                projects: vec![theirs],
                ..Everything::default()
            },
        );
        cx.new(|_| app.selecting(workspace_id(1)))
    }

    /// Returns a stored attachment of `kind`.
    fn attachment(kind: AttachmentKind) -> Attachment {
        Attachment {
            kind,
            name: "notes.txt".into(),
            path: ".context/attachments/abc/notes.txt".into(),
            bytes: 4,
            preview: None,
        }
    }

    /// Opens the chat of `app`'s untouched Workspace, hands its composer to
    /// `change`, and returns whether the picker is held afterwards, read
    /// through `cx`.
    fn held_after(
        app: &gpui::Entity<AppState>,
        cx: &mut TestAppContext,
        change: impl FnOnce(&mut ComposerState, &mut Context<'_, ComposerState>),
    ) -> bool {
        let (chat, cx) = window(app, cx);
        let composer = cx
            .update(|_, cx| chat.read(cx).composer().cloned())
            .expect("a Workspace shows a composer");
        let state = cx.update(|_, cx| composer.read(cx).state().clone());
        cx.update(|_, cx| state.update(cx, change));
        cx.run_until_parked();
        cx.update(|_, cx| {
            composer
                .read(cx)
                .facts
                .environment
                .as_ref()
                .expect("two Environments show the picker")
                .held
        })
    }

    #[gpui::test]
    fn a_stored_text_in_the_tray_holds_the_picker(cx: &mut TestAppContext) {
        let app = two_environments(cx);
        assert!(held_after(&app, cx, |state, cx| {
            state.adopt_stored(attachment(AttachmentKind::Text), cx);
        }));
    }

    #[gpui::test]
    fn a_file_in_the_field_holds_the_picker(cx: &mut TestAppContext) {
        let app = two_environments(cx);
        assert!(held_after(&app, cx, |_, cx| {
            cx.emit(ComposerEvent::GiveBack(token_message(AttachmentKind::File)));
        }));
    }

    #[gpui::test]
    fn a_link_in_the_field_leaves_the_picker_free(cx: &mut TestAppContext) {
        let app = two_environments(cx);
        assert!(!held_after(&app, cx, |_, cx| {
            cx.emit(ComposerEvent::GiveBack(token_message(
                AttachmentKind::GithubIssue,
            )));
        }));
    }

    #[gpui::test]
    fn a_file_in_another_draft_tab_holds_the_picker(cx: &mut TestAppContext) {
        let app = two_environments(cx);
        cx.update(|cx| {
            app.update(cx, |app, _| {
                let chat = app.chat_mut();
                chat.workspaces
                    .entry(workspace_id(1))
                    .or_default()
                    .drafts
                    .push(u32::MAX);
                chat.drafts
                    .entry(TabKey::Draft(u32::MAX))
                    .or_default()
                    .message = token_message(AttachmentKind::File);
            });
        });
        assert!(held_after(&app, cx, |_, _| {}));
    }

    /// The app connected to `fake`, whose Workspace 1 another Ready
    /// Environment can take, as it holds the Project too. That one answers on a
    /// connection of its own, so a held answer there holds up nothing here.
    /// Returns the app and the runtime its clients run on, both made in `cx`.
    fn connected_to_two(
        fake: &FakeDaemon,
        cx: &mut TestAppContext,
    ) -> (gpui::Entity<AppState>, tokio::runtime::Runtime) {
        let origin = Some("github.com/you/ensemblr".to_owned());
        let (mut mine, mut theirs) = (project(1, "ensemblr"), project(101, "ensemblr"));
        mine.origin.clone_from(&origin);
        theirs.origin = origin;
        let (app, runtime) = connected(fake, 0, cx);
        let client = runtime
            .block_on(Client::connect(fake.socket(), "picker tests"))
            .expect("the fake answers");
        app.update(cx, |app, cx| {
            app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(mine)));
            *app = std::mem::take(app)
                .with_ready_environment(
                    env(2),
                    "Studio server",
                    Everything {
                        projects: vec![theirs],
                        ..Everything::default()
                    },
                )
                .with_environment_client(env(2), client);
            cx.notify();
        });
        (app, runtime)
    }

    /// The composer `chat` shows, read in `cx`.
    fn shown(
        chat: &gpui::Entity<ChatTabsView>,
        cx: &mut VisualTestContext,
    ) -> gpui::Entity<ComposerView> {
        cx.update(|_, cx| chat.read(cx).composer().cloned())
            .expect("a Workspace shows a composer")
    }

    /// Whether the Environment button `chat` shows is held, read in `cx`.
    fn held(chat: &gpui::Entity<ChatTabsView>, cx: &mut VisualTestContext) -> bool {
        let composer = shown(chat, cx);
        cx.update(|_, cx| {
            let facts = &composer.read(cx).facts;
            let picker = facts.environment.as_ref();
            picker.expect("two Environments show the picker").held
        })
    }

    /// Asks `state` to store a long paste, in `cx`.
    fn paste(state: &gpui::Entity<ComposerState>, cx: &mut VisualTestContext) {
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.attach_text(
                    "a long paste".to_owned(),
                    AttachmentKind::Text,
                    "paste.txt".to_owned(),
                    cx,
                );
            });
        });
        cx.run_until_parked();
    }

    /// Starts storing a long paste in the first draft tab of an untouched
    /// Workspace, whose daemon holds its answer, then opens a second tab. Checks
    /// through `cx` that the picker stays held and a switch refused, both while
    /// the store is on its way and after the daemon answers `reply`; `lands`
    /// says whether that answer leaves a file in the first draft.
    fn switch_tabs_while_storing(cx: &mut TestAppContext, reply: Value, lands: bool) {
        FakeDaemon::allow(cx);
        let (release, wait) = gate();
        let fake = fake(Vec::new(), move |request| {
            (request["chat_tab"] == "store_attachment").then(|| {
                wait();
                reply.clone()
            })
        });
        let (app, _runtime) = connected_to_two(&fake, cx);
        let (chat, cx) = window(&app, cx);
        let first = shown(&chat, cx);
        let state = cx.update(|_, cx| first.read(cx).state().clone());
        let tab = cx.update(|_, cx| state.read(cx).tab());
        run(&chat, ChatTabCommand::FocusComposer, cx);
        cx.simulate_input("see");
        paste(&state, cx);
        let gone = state.downgrade();
        drop((first, state));
        assert!(
            cx.update(|_, cx| app.read(cx).chat().drafts.contains_key(&tab)),
            "the first draft is kept"
        );
        run(&chat, ChatTabCommand::NewTab, cx);
        cx.run_until_parked();
        assert!(gone.upgrade().is_none(), "the first tab's composer is gone");
        let switch_refused = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                app.update(cx, |app, cx| {
                    app.switch_environment(workspace_id(1), env(2), cx);
                    app.environment_picker(workspace_id(1))
                        .is_some_and(|facts| facts.held && facts.switching.is_none())
                })
            })
        };

        assert!(held(&chat, cx), "on its way");
        assert!(switch_refused(cx), "on its way");

        release.send(()).expect("the daemon waits");
        settle(cx, |cx| {
            let app = cx.update(|_, cx| {
                let app = app.read(cx);
                let landed = !app.chat().drafts[&tab].message.tray.is_empty();
                let picker = app.environment_picker(workspace_id(1));
                (landed, picker.is_some_and(|facts| facts.held))
            });
            app == (lands, lands) && held(&chat, cx) == lands
        });
        if lands {
            assert!(switch_refused(cx), "stored");
        }
    }

    #[gpui::test]
    fn a_store_on_its_way_from_another_tab_holds_the_picker_until_the_file_lands(
        cx: &mut TestAppContext,
    ) {
        let stored = serde_json::to_value(attachment(AttachmentKind::Text)).expect("it encodes");
        let reply = json!({"ok": {
            "type": "chat_tab", "chat_tab": "attached", "attachment": stored,
        }});
        switch_tabs_while_storing(cx, reply, true);
    }

    #[gpui::test]
    fn a_refused_store_from_another_tab_frees_the_picker(cx: &mut TestAppContext) {
        let reply = json!({"err": {"code": "no_live_workspace"}});
        switch_tabs_while_storing(cx, reply, false);
    }

    /// A daemon that stores every attachment as the same file, and holds the
    /// answer to making a Workspace. Returns it and what lets that answer go.
    fn remaking() -> (FakeDaemon, std::sync::mpsc::Sender<()>) {
        let (release, wait) = gate();
        let stored = serde_json::to_value(attachment(AttachmentKind::File)).expect("it encodes");
        let fake = fake(Vec::new(), move |request| {
            if request["chat_tab"] == "store_attachment" {
                return Some(json!({"ok": {
                    "type": "chat_tab", "chat_tab": "attached", "attachment": stored,
                }}));
            }
            (request["type"] == "create_workspace").then(|| {
                wait();
                json!({"ok": {"type": "workspace",
                    "summary": workspace(201, 101, "made"), "notices": []}})
            })
        });
        (fake, release)
    }

    /// The names of the tokens in the field `chat` shows, read in `cx`.
    fn chips(chat: &gpui::Entity<ChatTabsView>, cx: &mut VisualTestContext) -> Vec<String> {
        let composer = shown(chat, cx);
        cx.update(|_, cx| {
            let input = composer.read(cx).input().read(cx);
            let tokens = input.tokens().iter();
            tokens.map(|span| span.token().text().to_string()).collect()
        })
    }

    /// Undoes the last edit of the focused field in `cx`, or redoes the last
    /// one undone when `redo`, as its key would.
    fn replay(redo: bool, cx: &mut VisualTestContext) {
        if redo {
            cx.dispatch_action(gpui_component::input::Redo);
        } else {
            cx.dispatch_action(gpui_component::input::Undo);
        }
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_deleted_file_an_undo_brings_back_never_moves_with_a_switch(cx: &mut TestAppContext) {
        FakeDaemon::allow(cx);
        let (fake, release) = remaking();
        let (app, _runtime) = connected_to_two(&fake, cx);
        let (chat, cx) = window(&app, cx);
        let composer = shown(&chat, cx);
        let state = cx.update(|_, cx| composer.read(cx).state().clone());
        let tab = cx.update(|_, cx| state.read(cx).tab());
        cx.simulate_input("see ");
        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.attach_paths(vec!["/nowhere/notes.txt".into()], cx);
            });
        });
        settle(cx, |cx| {
            cx.update(|_, cx| !app.read(cx).chat().drafts[&tab].message.tokens.is_empty())
        });
        cx.simulate_keystrokes("backspace backspace");
        assert_eq!(field(&chat, cx), "see ");
        replay(false, cx);
        assert_eq!(chips(&chat, cx), ["notes.txt"], "no switch: undo works");
        replay(true, cx);
        assert_eq!(chips(&chat, cx), Vec::<String>::new());
        settle(cx, |cx| !held(&chat, cx));

        cx.update(|_, cx| {
            app.update(cx, |app, cx| {
                app.switch_environment(workspace_id(1), env(2), cx);
            });
        });
        settle(cx, |_| fake.requests("create_workspace").len() == 1);
        let stays_out = |cx: &mut VisualTestContext, when: &str| {
            assert_eq!(chips(&chat, cx), Vec::<String>::new(), "{when}");
            assert_eq!(field(&chat, cx), "see ", "{when}");
            cx.update(|_, cx| {
                let message = &app.read(cx).chat().drafts[&tab].message;
                assert_eq!(*message, Message::text("see "), "{when}");
            });
        };
        replay(false, cx);
        stays_out(cx, "the switch works");
        replay(true, cx);
        stays_out(cx, "the switch works, redone");
        let why = cx.update(|_, cx| state.read(cx).problem().map(ToString::to_string));
        assert_eq!(why.as_deref(), Some(words::SWITCHING.get()));
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.cancel_switch(workspace_id(1), cx));
        });
        replay(false, cx);
        stays_out(cx, "cancelled, its work runs on");

        release.send(()).expect("the daemon waits");
        settle(cx, |cx| {
            cx.update(|_, cx| app.read(cx).successor(workspace_id(1)).is_some())
        });
        stays_out(cx, "moved");
        replay(false, cx);
        stays_out(cx, "moved, its first worktree gone");
    }

    #[gpui::test]
    fn nothing_is_attached_from_a_switchs_start_until_its_work_ended(cx: &mut TestAppContext) {
        FakeDaemon::allow(cx);
        let (fake, release) = remaking();
        let (app, _runtime) = connected_to_two(&fake, cx);
        let (chat, cx) = window(&app, cx);
        let composer = shown(&chat, cx);
        let state = cx.update(|_, cx| composer.read(cx).state().clone());
        let tab = cx.update(|_, cx| state.read(cx).tab());
        cx.update(|_, cx| {
            app.update(cx, |app, cx| {
                app.switch_environment(workspace_id(1), env(2), cx);
            });
        });
        settle(cx, |_| fake.requests("create_workspace").len() == 1);

        cx.update(|_, cx| {
            state.update(cx, |state, cx| {
                state.attach_paths(vec!["/nowhere/spec.txt".into()], cx);
            });
        });
        cx.run_until_parked();
        assert_eq!(field(&chat, cx).trim(), "", "the file is refused");
        paste(&state, cx);
        assert_eq!(field(&chat, cx), "a long paste", "a paste stays as text");
        cx.update(|_, cx| {
            app.update(cx, |app, cx| app.cancel_switch(workspace_id(1), cx));
        });
        paste(&state, cx);
        let both = "a long paste\n\na long paste";
        assert_eq!(field(&chat, cx), both, "a cancelled switch's work runs on");
        cx.update(|_, cx| {
            let state = state.read(cx);
            let why = state.problem().map(ToString::to_string);
            assert_eq!(why.as_deref(), Some(words::SWITCHING.get()));
            assert!(state.tray().is_empty() && !state.any_storing());
        });

        release.send(()).expect("the daemon waits");
        settle(cx, |cx| {
            cx.update(|_, cx| app.read(cx).successor(workspace_id(1)).is_some())
        });
        let stores = fake.requests("chat_tab").into_iter();
        let stores = stores.filter(|request| request["chat_tab"] == "store_attachment");
        assert_eq!(stores.count(), 0);
        cx.update(|_, cx| {
            let message = &app.read(cx).chat().drafts[&tab].message;
            assert_eq!(*message, Message::text(both));
        });
    }

    /// Returns a message whose whole text is one token of `kind`.
    fn token_message(kind: AttachmentKind) -> Message {
        Message {
            text: "@notes.txt".into(),
            tokens: vec![Token {
                range: 0..10,
                attachment: attachment(kind),
            }],
            tray: Vec::new(),
        }
    }

    #[gpui::test]
    fn switch_environment_on_a_held_picker_leaves_no_menu_waiting(cx: &mut TestAppContext) {
        let app = two_environments(cx);
        let (chat, cx) = window(&app, cx);
        let composer = cx
            .update(|_, cx| chat.read(cx).composer().cloned())
            .expect("a Workspace shows a composer");
        cx.update(|_, cx| {
            composer.update(cx, |composer, cx| {
                if let Some(facts) = composer.facts.environment.as_mut() {
                    facts.held = true;
                }
                composer.open_environment_picker(cx);
                assert_eq!(composer.environment_menu, super::Menu::Closed);
            });
        });
    }

    #[gpui::test]
    fn the_picker_shows_on_an_untouched_workspaces_draft_and_goes_with_its_first_session(
        cx: &mut TestAppContext,
    ) {
        let app = two_environments(cx);
        let (chat, cx) = window(&app, cx);
        let composer = cx
            .update(|_, cx| chat.read(cx).composer().cloned())
            .expect("a Workspace shows a composer");
        assert!(
            cx.update(|_, cx| composer.read(cx).shows_environment_picker()),
            "two Environments and nothing sent: the picker shows"
        );

        cx.update(|_, cx| {
            app.update(cx, |app, cx| {
                app.receive(
                    Feed::Event(WorkspacesEvent::SessionsChanged(vec![session(
                        1,
                        SessionState::Running,
                        0,
                    )])),
                    cx,
                );
            });
        });
        cx.run_until_parked();

        assert!(
            !cx.update(|_, cx| composer.read(cx).shows_environment_picker()),
            "a Session exists: the picker is gone"
        );
    }

    #[gpui::test]
    fn with_one_environment_there_is_no_picker(cx: &mut TestAppContext) {
        cx.update(ensemblr_ui::theme::init);
        let mut app = AppState::offline();
        app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
            projects: vec![project(1, "ensemblr")],
            workspaces: vec![workspace(1, 1, "One")],
            sessions: Vec::new(),
            harnesses: Vec::new(),
        }));
        let app = cx.new(|_| app.selecting(workspace_id(1)));
        let (chat, cx) = window(&app, cx);
        let composer = cx
            .update(|_, cx| chat.read(cx).composer().cloned())
            .expect("a Workspace shows a composer");
        assert!(!cx.update(|_, cx| composer.read(cx).shows_environment_picker()));
    }
}
