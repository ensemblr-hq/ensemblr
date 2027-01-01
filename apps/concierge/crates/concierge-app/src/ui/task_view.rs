//! The Task view: the open Task's history, the answer Claude is writing,
//! its permission requests, its Outputs, and the composer the user writes
//! in (`ui::composer`).
//! The history folds a finished turn's work behind one row (`model::rows`);
//! the user opens and folds it again, and opens each tool call and each
//! text file's first lines among the Outputs.
//! The user can hide the Outputs panel; each Task remembers whether it is
//! hidden. The view keeps checking that the Task's files are still there: a
//! file found gone leaves the panel, and its chip in its turn can't be
//! opened until it is back.
//! The text of every message can be selected and copied: a right click on a
//! message offers Copy and Select All, Ctrl+A selects the message under the
//! pointer, and Claude's answer to a turn has a button that copies it.

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::time::Duration;

use concierge_client::{ConnectorScope, PermissionPrompt, TaskStatus};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::timeline::{READING_WIDTH, ReadPictures};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled,
    Subscription, Task, UniformListScrollHandle, Window, div, px,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::message_scroller::MessageScrollerState;
use gpui_component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _, h_flex, v_flex,
};

use crate::model::harness::missing_line;
use crate::model::outputs::{OutputList, PanelRow};
use crate::model::rows::{History, Row};
use crate::model::sharing::{removed_line, typing_line};
use crate::model::timeline::Item;
use crate::state::connectors::{ConnectorsModel, Target};
use crate::state::pictures;
use crate::state::presence::{Flipped, Presence};
use crate::state::previews::Previews;
use crate::state::task::{Invited, Sent, TaskModel};
use crate::state::transcript::Messages;
use crate::ui::collaborators::INVITE_PLACEHOLDER;
use crate::ui::composer::Composer;
use crate::ui::connectors::{ConnectorList, Place};
use crate::ui::main_window::SIDEBAR_WIDTH;
use crate::ui::outputs::{Outputs, outputs_fit};
use crate::ui::parts::{brand, no_text_selection};
use crate::words::{tr, tr_with};
use ensemblr_ui::question::{Place as CardPlace, QuestionCard};

mod column;
mod context_line;
mod controls;
mod layout;
pub(crate) use controls::status_mark as task_status_mark;
mod deleted;
mod header;
mod history;
mod lines;
mod menu;
mod panel;
mod permission;
mod rail;
pub(crate) mod reach;
mod recover;
#[cfg(test)]
mod tests;
mod transcript;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) use self::menu::transcript_items;

pub(crate) use self::controls::elsewhere_label;
use self::controls::shortened;
use self::permission::permission_card;
pub(crate) use self::recover::follow_in_app;

/// The longest tool input or output the Task view shows before cutting it.
const SHOWN_TOOL_TEXT: usize = 4_000;

/// The height of the Task's header, and of the Outputs panel's beside it.
pub(crate) const HEADER_HEIGHT: f32 = 44.;

/// A file that went or came back is previewed again, and its chip turns
/// off or on.
fn follow_presence(presence: &Entity<Presence>, cx: &mut Context<'_, TaskView>) -> Subscription {
    cx.subscribe(presence, |this, _, Flipped(paths), cx| {
        this.previews.update(cx, |previews, cx| {
            for path in paths {
                previews.refresh(path, cx);
            }
        });
        this.follow(cx);
    })
}

/// How often the working row's clock moves on.
const TICK: Duration = Duration::from_secs(1);

/// The Outputs panel in a window too narrow for it.
#[derive(Debug, Default)]
struct OutputsFold {
    /// Whether the window was too narrow for the panel when last drawn, so
    /// it folded away.
    folded: bool,
    /// Whether the Task had a single Output when last drawn: the history's
    /// card shows it already, so the panel starts closed.
    single: bool,
    /// Whether the user opened the folded panel anyway.
    opened: bool,
}

/// The open Task.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is whether one of the Task's panels is open, and they change independently"
)]
pub(crate) struct TaskView {
    model: Entity<TaskModel>,
    composer: Entity<Composer>,
    /// Claude's Questions, above the composer while they wait.
    questions: Entity<QuestionCard>,
    rows: Entity<MessageScrollerState>,
    /// The ticks of the user's prompts beside the history.
    rail: Entity<ensemblr_ui::timeline::rail::Rail>,
    history: History,
    /// The permission requests whose raw input the user opened.
    open_details: HashSet<String>,
    /// How the history draws, and what its presses do (`task_view::column`).
    column: ensemblr_ui::timeline::Column,
    /// How the permission cards above the composer draw.
    cards: ensemblr_ui::timeline::Column,
    /// Whether the window folded the Outputs panel away.
    fold: OutputsFold,
    /// The previews of the pictures and files the history shows.
    previews: Entity<Previews>,
    /// The pictures the opened image reads show.
    read_pictures: Entity<ReadPictures>,
    /// Which of the Task's Outputs and Work files are gone.
    presence: Entity<Presence>,
    /// What the Outputs panel lists, as last laid out.
    outputs: OutputList,
    /// The Outputs panel's rows, as last laid out, and where it is scrolled.
    panel_rows: Vec<PanelRow>,
    panel_scroll: UniformListScrollHandle,
    /// Whether the user opened the Outputs panel's Work files.
    work_files_open: bool,
    /// Moves the working row's clock on while Claude works.
    ticking: Option<Task<()>>,
    /// The messages' text, which the user selects and copies.
    messages: Messages,
    /// The message the pointer is over, by its item, for Ctrl+A.
    pointed: Rc<Cell<Option<usize>>>,
    /// The answer copied a moment ago, by its item.
    copied: Option<usize>,
    clearing: Option<Task<()>>,
    /// The Connectors the Task gets, and its list in the context line's panel.
    connectors: Entity<ConnectorsModel>,
    connector_list: Entity<ConnectorList>,
    /// Other Connectors, in the panel's footer.
    connector_others: Entity<ConnectorList>,
    /// Whether the context line's Connectors panel is open.
    connectors_open: bool,
    /// The room above the Connectors panel's button, which the panel
    /// sizes to.
    connectors_lift: ensemblr_ui::model_picker::Lift,
    /// The context line's menu of the modes to attach a Folder with, while
    /// open.
    folder_menu: Option<Entity<gpui_component::menu::PopupMenu>>,
    /// The address field of the header's Collaborators panel.
    invite: Entity<InputState>,
    /// Whether the header's Collaborators panel is open.
    collaborators_open: bool,
    /// Whether the header's Publish panel is open.
    publish_open: bool,
    _subscriptions: Vec<Subscription>,
}

/// The subscriptions behind the Collaborators panel's invite field: a new
/// address clears the last refusal, Enter invites, an invitation that went
/// through empties the field, and the field and the Invite button follow
/// each other.
///
/// # Arguments
/// * `model` - The Task's model, which invites and keeps the refusal.
/// * `invite` - The address field.
/// * `window` - The window the view opens in.
/// * `cx` - The view's context.
///
/// # Returns
/// The subscriptions, to keep alive as long as the view.
fn invite_subscriptions(
    model: &Entity<TaskModel>,
    invite: &Entity<InputState>,
    window: &mut Window,
    cx: &mut Context<'_, TaskView>,
) -> Vec<Subscription> {
    vec![
        cx.subscribe_in(invite, window, {
            let model = model.clone();
            move |_, field, event: &InputEvent, _, cx| match event {
                InputEvent::Change => model.update(cx, TaskModel::clear_sharing_error),
                InputEvent::PressEnter { .. } => {
                    let email = field.read(cx).value().to_string();
                    model.update(cx, |model, cx| model.invite(&email, cx));
                }
                InputEvent::Focus | InputEvent::Blur => {}
            }
        }),
        cx.subscribe_in(model, window, |this, _, _: &Invited, window, cx| {
            this.invite
                .update(cx, |field, cx| field.set_value("", window, cx));
        }),
        cx.observe(invite, |_, _, cx| cx.notify()),
    ]
}

impl TaskView {
    /// Creates the history view for `model` in `window`, subscribing through `cx`.
    pub(crate) fn new(
        model: Entity<TaskModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let (app, task) = (model.read(cx).app().clone(), model.read(cx).id());
        let connectors = cx.new(|cx| {
            ConnectorsModel::new(
                app.clone(),
                Target::Scope(ConnectorScope::Task { task }),
                cx,
            )
        });
        let composer = cx.new(|cx| Composer::new(model.clone(), connectors.clone(), window, cx));
        let typing = composer.downgrade();
        // New Questions take the keyboard unless the user is writing a message.
        let questions = crate::ui::question::card(
            &model,
            CardPlace::Window,
            move |cx| typing.upgrade().is_none_or(|c| c.read(cx).is_empty(cx)),
            window,
            cx,
        );
        let rows = cx.new(|cx| MessageScrollerState::new(0, cx));
        let rail = rail::new(&rows, cx);
        let previews = cx.new(Previews::new);
        let presence = cx.new(Presence::new);
        let (read_pictures, column) = history_parts(&model, cx);
        let connector_list = cx.new(|cx| ConnectorList::new(connectors.clone(), Place::Task, cx));
        let connector_others =
            cx.new(|cx| ConnectorList::others(connectors.clone(), Place::Task, cx));
        let invite = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || INVITE_PLACEHOLDER)
        });
        let mut subscriptions = invite_subscriptions(&model, &invite, window, cx);
        subscriptions.extend([
            ensemblr_ui::language::observe_in(window, cx, |this, _, cx| {
                this.follow(cx);
            }),
            cx.observe(&connectors, |_, _, cx| cx.notify()),
            // A Computer use session starting or ending greys out or brings
            // back what widens this Task.
            cx.observe(&app, |_, _, cx| cx.notify()),
            cx.observe(&model, |this, _, cx| {
                this.follow(cx);
            }),
            // The user's message goes to the end of the history, and the
            // history follows it there from wherever it was scrolled to.
            cx.subscribe(&model, |this, _, _: &Sent, cx| {
                this.rows.update(cx, MessageScrollerState::scroll_to_end);
            }),
            cx.observe(&read_pictures, |this, _, cx| {
                this.measure(|row| matches!(row, Row::Tool { open: true, .. }), cx);
                cx.notify();
            }),
            cx.observe(&previews, |this, _, cx| {
                this.measure(|row| matches!(row, Row::Outputs { .. }), cx);
                cx.notify();
            }),
            follow_presence(&presence, cx),
        ]);
        let mut view = Self {
            history: History::default(),
            model,
            composer,
            questions,
            rows,
            rail,
            open_details: HashSet::new(),
            column,
            cards: column::cards(cx.weak_entity()),
            fold: OutputsFold::default(),
            previews,
            read_pictures,
            presence,
            outputs: OutputList::default(),
            panel_rows: Vec::new(),
            panel_scroll: UniformListScrollHandle::new(),
            work_files_open: false,
            ticking: None,
            messages: Messages::default(),
            pointed: Rc::default(),
            copied: None,
            clearing: None,
            connectors,
            connector_list,
            connector_others,
            connectors_open: false,
            connectors_lift: ensemblr_ui::model_picker::Lift::default(),
            folder_menu: None,
            invite,
            collaborators_open: false,
            publish_open: false,
            _subscriptions: subscriptions,
        };
        view.model.update(cx, TaskModel::refresh_publishing);
        view.follow(cx);
        view
    }

    /// The Task this view shows.
    pub(crate) const fn model(&self) -> &Entity<TaskModel> {
        &self.model
    }

    /// The composer under the history.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn composer(&self) -> &Entity<Composer> {
        &self.composer
    }

    /// The card of Claude's Questions above the composer.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn question_card(&self) -> &Entity<QuestionCard> {
        &self.questions
    }

    /// Puts the cursor in the message box.
    pub(crate) fn focus_composer(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    /// Shows the Task's Outputs panel if it is hidden, and hides it if it
    /// is shown.
    pub(crate) fn toggle_outputs(&mut self, cx: &mut Context<'_, Self>) {
        // A panel the window folded away opens and closes for this view
        // only; the saved layout is for windows it fits.
        if self.fold.folded || self.fold.single {
            self.fold.opened = !self.fold.opened;
            cx.notify();
        } else {
            self.model.update(cx, TaskModel::toggle_outputs);
        }
    }

    /// Shows a permission request's raw input, or hides it again.
    pub(crate) fn toggle_details(&mut self, request: &str, cx: &mut Context<'_, Self>) {
        if !self.open_details.remove(request) {
            self.open_details.insert(request.to_owned());
        }
        cx.notify();
    }

    /// The Connectors the Task gets.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn connectors(&self) -> &Entity<ConnectorsModel> {
        &self.connectors
    }

    /// Why the Task's agent stopped, unless the failed turn above says the same,
    /// with nothing but notices after it, such as of a model the user picked since.
    /// An agent that stopped on its own later says something new.
    fn stopped(&self, cx: &Context<'_, Self>) -> Option<String> {
        let model = self.model.read(cx);
        let Some(TaskStatus::Failed { message }) = model.info().map(|info| &info.status) else {
            return None;
        };
        let latest = model
            .timeline()
            .items()
            .iter()
            .rfind(|item| !matches!(item, Item::Notice { .. }));
        let is_said = matches!(latest, Some(Item::Failure(failed)) if failed.message == *message);
        (!is_said).then(|| {
            tr_with(
                "timeline-agent-stopped",
                &[
                    ("agent", model.harness().agent().into()),
                    ("reason", message.trim_end_matches('.').into()),
                ],
            )
        })
    }

    /// Claude's Questions, the permission requests, what went wrong, the
    /// composer and, under it, the Task's context line.
    ///
    /// The footer gives way before the window does: when it is taller than the
    /// room under the header, Claude's Questions scroll inside their card. A
    /// permission request scrolls inside its own box too, which leaves room for
    /// the card's shadow, so the composer stays on screen and whole, chips that
    /// wrap in a narrow window included.
    fn footer(&self, prompts: &[PermissionPrompt], cx: &Context<'_, Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let error = self
            .stopped(cx)
            .into_iter()
            .chain(model.error().map(str::to_owned));
        no_text_selection(v_flex())
            .min_h_0()
            .w_full()
            .px_6()
            .pb_2()
            .pt_1()
            .gap_3()
            .items_center()
            .children(prompts.iter().map(|prompt| {
                readable(
                    div()
                        .id(SharedString::from(format!(
                            "permission-scroll-{}",
                            prompt.request
                        )))
                        .min_h_0()
                        .overflow_y_scroll()
                        .m(px(-4.))
                        .p_1()
                        .child({
                            let (id, card) = permission_card(
                                prompt,
                                model.harness().agent(),
                                (
                                    model.is_answering(&prompt.request),
                                    model.outside_session(cx),
                                ),
                                self.open_details.contains(&prompt.request),
                            );
                            ensemblr_ui::timeline::approval_card(&self.cards, &id, &card, cx)
                        }),
                )
                .flex()
                .flex_col()
                .min_h_0()
            }))
            .children(error.map(|error| {
                readable(
                    h_flex()
                        .debug_selector(|| "task-error".to_owned())
                        .items_start()
                        .gap_2()
                        .text_body()
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::CircleAlert).small().flex_none())
                        .child(div().flex_1().min_w_0().child(error)),
                )
            }))
            .children(self.sharing_line(cx).map(readable))
            .child(
                readable(
                    v_flex()
                        .gap_1()
                        .child(
                            div()
                                .debug_selector(|| "task-composer".to_owned())
                                .child(self.composer.clone()),
                        )
                        .children(model.info().map(|info| self.context_line(info, cx))),
                )
                .flex_none(),
            )
    }

    /// The line above the composer: that the starter removed this Account
    /// from the Task, which takes no more of its messages, that this
    /// computer lacks the Harness the Task runs on, or who is typing in it.
    fn sharing_line(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let sharing = model.sharing();
        let (id, text, color) = if sharing.removed {
            let owner = sharing.owner.as_deref().unwrap_or(tr("timeline-the-owner"));
            ("task-removed", removed_line(owner), cx.theme().danger)
        } else if model.harness_missing() {
            (
                "task-harness-missing",
                missing_line(model.harness()),
                cx.theme().danger,
            )
        } else {
            let line = typing_line(model.typing())?;
            ("task-typing", line, cx.theme().muted_foreground)
        };
        Some(
            div()
                .id(id)
                .debug_selector(move || id.to_owned())
                .w_full()
                .text_small()
                .text_color(color)
                .child(text)
                .into_any_element(),
        )
    }
}

impl Render for TaskView {
    /// Draws the Task, composer and panels into `window` using `cx`.
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let dialog_up = window.has_active_dialog(cx);
        let model = self.model.read(cx);
        // Not attached and not coming: no header, no composer, no spinner.
        if model.is_deleted() {
            return self.deleted_screen(cx).into_any_element();
        }
        let info = model.info().cloned();
        let agent = model.harness().agent();
        let attached = model.is_attached();
        let empty = self.history.rows().is_empty();
        let prompts = model.timeline().prompts().to_vec();
        let layout = model.app().read(cx).layout();
        let sidebar = if model.app().read(cx).sidebar_shown() {
            SIDEBAR_WIDTH
        } else {
            0.
        };
        let folded = !outputs_fit(f32::from(window.viewport_size().width), sidebar);
        let single = self.outputs.outputs.len() == 1;
        let outputs_hidden = if folded || single {
            !self.fold.opened
        } else {
            layout.outputs_hidden(model.id())
        };
        self.fold.folded = folded;
        self.fold.single = single;
        let toggle = (!self.outputs.is_empty()).then_some(Outputs {
            count: self.outputs.outputs.len(),
            hidden: outputs_hidden,
        });
        h_flex()
            .size_full()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(self.header(info.as_ref(), toggle, dialog_up, cx))
                    .child(div().flex_1().min_h_0().child(if !attached {
                        centered(
                            ensemblr_ui::status_mark::spinner(16., cx.theme().muted_foreground)
                                .into_any_element(),
                        )
                        .into_any_element()
                    } else if empty {
                        centered(
                            v_flex()
                                .max_w_full()
                                .px_6()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Bot).large().text_color(brand(cx)))
                                .child(
                                    div()
                                        .text_body()
                                        .text_center()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(tr_with(
                                            "timeline-say-what-you-need",
                                            &[("agent", agent.into())],
                                        )),
                                )
                                .into_any_element(),
                        )
                        .into_any_element()
                    } else {
                        // A popup from the composer floats over the history,
                        // which keeps its place under it.
                        self.history(cx).into_any_element()
                    }))
                    .child(self.footer(&prompts, cx)),
            )
            .when(!self.outputs.is_empty() && !outputs_hidden, |view| {
                view.child(self.outputs_panel(cx))
            })
            .into_any_element()
    }
}

/// `content`, as wide as the history and centred under it.
fn readable(content: impl IntoElement) -> gpui::Div {
    div().w_full().max_w(px(READING_WIDTH)).child(content)
}

fn centered(content: AnyElement) -> impl IntoElement {
    h_flex()
        .size_full()
        .justify_center()
        .items_center()
        .child(content)
}

/// The pictures the history's opened image reads show, and the history's
/// column, both resolving pictures through the daemon for `model`'s Task.
fn history_parts(
    model: &Entity<TaskModel>,
    cx: &mut Context<'_, TaskView>,
) -> (Entity<ReadPictures>, ensemblr_ui::timeline::Column) {
    let resolver = pictures::resolver(model.read(cx).app(), model.read(cx).id(), cx);
    let read_pictures = cx.new(|cx| ReadPictures::new(resolver.clone(), cx));
    (read_pictures, column::history(cx.weak_entity(), resolver))
}
