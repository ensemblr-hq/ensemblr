//! The composer under a Task's history: the Attachments, the text field
//! with its "/" and "@" popup, dictation's status, and the row of buttons
//! under them (attach, model, context window meter, microphone, Stop,
//! Send).
//!
//! What the composer decides lives in `state::composer` and
//! `state::dictation`; this view renders them, hands them the text field's
//! text and cursor, and puts what they return back in the field. The keys
//! the popup and a recording take are caught before the text field sees
//! them, and so is Enter, which sends or adds a new line as the user's send
//! key says (`state::shortcuts`), and a paste, which attaches the files and
//! pictures on the clipboard (`ui::paste`).

use concierge_client::TaskStatus;
use concierge_core::Harness;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, ExternalPaths, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, Styled as _, Subscription, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{
    Enter, Escape, IndentInline, MoveDown, MoveUp, Paste, Position, Textarea, TextareaState,
};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::composer::{Edit, picker_label, position_of, spaced_insert};
use crate::model::draft::appended;
use crate::model::grants::HELD_BACK;
use crate::model::harness::ask_anything;
use crate::state::app::{DraftReturned, DraftWaiting};
use crate::state::composer::{ComposerState, Popup};
use crate::state::dictation::{self, Dictated, DictationModel};
use crate::state::shortcuts::{self, send_key};
use crate::state::task::{Sent, TaskModel};
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::parts::brand;
use crate::ui::paste::PasteCatcher;

pub(crate) mod context_window_meter;
pub(crate) mod harness_menu;
pub(crate) mod model_menu;
mod popup;
mod unmapped;
mod voice;

/// The muted hint in the button row, after the send key.
const HINT: &str = "/ for commands · @ for files";

/// The text field's height.
const FIELD_HEIGHT: f32 = 56.;

/// The least the hint under the field keeps, cut short, before the buttons
/// after it drop to a line of their own.
const HINT_ROOM: f32 = 96.;

/// The composer of one Task.
pub(crate) struct Composer {
    task: Entity<TaskModel>,
    state: Entity<ComposerState>,
    input: Entity<TextareaState>,
    /// Turns files and pictures pasted into the text field into
    /// Attachments.
    paste: PasteCatcher,
    dictation: Option<Entity<DictationModel>>,
    /// The Harness the placeholder names: the Task's, once it is known.
    harness: Harness,
    /// Keeps the popup's selected item in view.
    popup_scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl Composer {
    pub(crate) fn new(
        task: Entity<TaskModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        // Every Enter the composer doesn't take adds a new line: which one
        // sends is the user's choice, decided in `on_enter`.
        let harness = task.read(cx).harness();
        let placeholder = ask_anything(harness);
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(placeholder)
                .submit_on_enter(false)
        });
        let state = cx.new(|cx| ComposerState::new(task.clone(), cx));
        let dictation = dictation::dictation(cx);
        let mut subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe_in(&task, window, |this, task, window, cx| {
                this.follow_harness(task.read(cx).harness(), window, cx);
                cx.notify();
            }),
            // Every change to the text or the cursor, for the popup.
            cx.observe(&input, |this, _, cx| this.sync(cx)),
            // The box clears the moment the message shows in the history,
            // which keeps one the daemon refused to send again (ADR 0052).
            cx.subscribe_in(&task, window, |this, _, _: &Sent, window, cx| {
                this.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
            }),
        ];
        // The hint follows the send key the moment it changes.
        if let Some(shortcuts) = shortcuts::shortcuts(cx) {
            subscriptions.push(cx.observe(&shortcuts, |_, _, cx| cx.notify()));
        }
        if let Some(dictation) = &dictation {
            // A recording outlives no composer: switching Task closes this
            // one, and what it started stops with it.
            let owner = cx.entity_id();
            let released = dictation.clone();
            subscriptions.push(cx.on_release(move |_, cx| {
                released.update(cx, |dictation, cx| dictation.release(owner, cx));
            }));
            subscriptions.push(cx.observe(dictation, |_, _, cx| cx.notify()));
            subscriptions.push(cx.subscribe_in(
                dictation,
                window,
                |this, _, dictated: &Dictated, window, cx| this.dictated(dictated, window, cx),
            ));
        }
        // What another app shares with this Task waits in the app until
        // its Composer is open (ADR 0039). This one takes what is waiting
        // now, and what comes while it is open.
        let app = task.read(cx).app().clone();
        // A message the Task couldn't send comes back through its draft.
        subscriptions.push(cx.subscribe_in(
            &app,
            window,
            |this, _, returned: &DraftReturned, window, cx| {
                if returned.0 == this.task.read(cx).id() {
                    this.reload(window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &app,
            window,
            |this, _, waiting: &DraftWaiting, window, cx| {
                if waiting.0 == this.task.read(cx).id() {
                    this.take_draft(window, cx);
                }
            },
        ));
        let pasted_into = state.clone();
        let paste = PasteCatcher::new(input.clone(), move |pasted, cx| {
            pasted_into.update(cx, |state, cx| state.take_in(pasted, cx));
        });
        let this = Self {
            task,
            state,
            input,
            paste,
            dictation,
            harness,
            popup_scroll: ScrollHandle::new(),
            _subscriptions: subscriptions,
        };
        this.restore(window, cx);
        this.take_draft(window, cx);
        this
    }

    /// Words the placeholder for `harness` when the Task turns out to run
    /// on another than the one it was opened with.
    fn follow_harness(
        &mut self,
        harness: Harness,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.harness != harness {
            self.harness = harness;
            self.input.update(cx, |input, cx| {
                input.set_placeholder(ask_anything(harness), window, cx);
            });
        }
    }

    /// Puts the draft the composer left when last open back in the field,
    /// with its cursor; the state already holds its Attachments.
    fn restore(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let state = self.state.read(cx);
        if state.text().is_empty() {
            return;
        }
        let edit = Edit {
            text: state.text().to_owned(),
            cursor: state.cursor(),
        };
        self.apply(edit, window, cx);
    }

    /// Puts what another app shared with this Task in the Composer: its
    /// text after what the field holds, a blank line between them, and its
    /// files as Attachments. It stays a draft until the user sends it.
    fn take_draft(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (id, app) = {
            let task = self.task.read(cx);
            (task.id(), task.app().clone())
        };
        let Some(draft) = app.update(cx, |app, _| app.take_draft(id)) else {
            return;
        };
        let text = draft.draft_text();
        if !text.is_empty() {
            let current = self.input.read(cx).value().to_string();
            self.apply(appended(&current, &text), window, cx);
        }
        if !draft.files().is_empty() {
            let files = draft.files().to_vec();
            self.state
                .update(cx, |state, cx| state.add_attachments(files, cx));
        }
        self.focus(window, cx);
    }

    /// Takes up the Task's draft again after a message the daemon refused
    /// went back into it, after what this Composer held, so the user can
    /// change it and send it again.
    fn reload(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let edit = self.state.update(cx, ComposerState::reload);
        self.apply(edit, window, cx);
        self.focus(window, cx);
    }

    /// Puts the cursor in the text field.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// Whether nothing is typed in the message box.
    pub(crate) fn is_empty(&self, cx: &App) -> bool {
        self.state.read(cx).text().trim().is_empty()
    }

    /// Types `text` into the field, with the cursor at its end, for the
    /// snapshots.
    #[cfg(test)]
    pub(crate) fn type_text(&self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.apply(
            Edit {
                text: text.to_owned(),
                cursor: text.len(),
            },
            window,
            cx,
        );
    }

    #[cfg(test)]
    pub(crate) const fn state(&self) -> &Entity<ComposerState> {
        &self.state
    }

    /// Tells the state what the text and cursor are now.
    fn sync(&self, cx: &mut Context<'_, Self>) {
        let input = self.input.read(cx);
        let (text, cursor) = (input.value(), input.cursor());
        self.state
            .update(cx, |state, cx| state.edited(&text, cursor, cx));
    }

    fn send(&self, cx: &mut Context<'_, Self>) {
        let text = self.input.read(cx).value().to_string();
        self.state.update(cx, |state, cx| state.send(text, cx));
    }

    /// Sends the message although the Task has Folders this Machine hasn't
    /// mapped.
    fn send_without_unmapped(&self, cx: &mut Context<'_, Self>) {
        let text = self.input.read(cx).value().to_string();
        self.state
            .update(cx, |state, cx| state.send_without_unmapped(text, cx));
    }

    /// Puts a pick's text in the field, with the cursor after it.
    fn apply(&self, edit: Edit, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (line, character) = position_of(&edit.text, edit.cursor);
        self.input.update(cx, |input, cx| {
            input.replace_all(edit.text, window, cx);
            input.set_cursor_position(Position::new(line, character), window, cx);
        });
    }

    fn pick(&self, index: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(edit) = self.state.update(cx, |state, cx| state.pick(index, cx)) {
            self.apply(edit, window, cx);
        }
    }

    /// Words a dictation this composer started, at the cursor.
    fn dictated(&self, dictated: &Dictated, window: &mut Window, cx: &mut Context<'_, Self>) {
        if dictated.owner != cx.entity_id() {
            return;
        }
        let input = self.input.read(cx);
        let words = spaced_insert(&input.value(), input.cursor(), &dictated.text);
        self.input.update(cx, |input, cx| {
            input.insert(words, window, cx);
            input.focus(window, cx);
        });
    }

    fn popup_has_items(&self, cx: &App) -> bool {
        self.state.read(cx).popup().is_some_and(Popup::has_items)
    }

    fn move_selection(&self, delta: isize, cx: &mut Context<'_, Self>) {
        if !self.popup_has_items(cx) {
            return;
        }
        self.state
            .update(cx, |state, cx| state.move_selection(delta, cx));
        if let Some(popup) = self.state.read(cx).popup() {
            self.popup_scroll.scroll_to_item(popup.selected());
        }
        cx.stop_propagation();
    }

    fn on_up(&mut self, _: &MoveUp, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.move_selection(-1, cx);
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        self.move_selection(1, cx);
    }

    /// A plain Enter finishes this composer's recording, or picks from the
    /// popup, whatever the send key. Otherwise the send key decides: the
    /// Enter it names sends, and any other falls through to the field,
    /// which adds a new line. Ctrl+Enter (⌘Enter on macOS) sends even with
    /// the popup open.
    fn on_enter(&mut self, enter: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !enter.shift && !enter.secondary {
            let owner = cx.entity_id();
            if let Some(dictation) = self
                .dictation
                .as_ref()
                .filter(|dictation| dictation.read(cx).is_recording_for(owner))
            {
                dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
                cx.stop_propagation();
                return;
            }
            if self.popup_has_items(cx) {
                self.on_tab(&IndentInline, window, cx);
                return;
            }
        }
        if send_key(cx).sends(enter.shift, enter.secondary) {
            self.send(cx);
            cx.stop_propagation();
        }
    }

    fn on_tab(&mut self, _: &IndentInline, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.popup_has_items(cx) {
            return;
        }
        if let Some(edit) = self.state.update(cx, ComposerState::pick_selected) {
            self.apply(edit, window, cx);
        }
        cx.stop_propagation();
    }

    /// Escape throws this composer's recording away or stops its
    /// microphone starting, or closes the popup.
    fn on_escape(&mut self, _: &Escape, _: &mut Window, cx: &mut Context<'_, Self>) {
        let owner = cx.entity_id();
        if let Some(dictation) = self
            .dictation
            .as_ref()
            .filter(|dictation| dictation.read(cx).is_listening_for(owner))
        {
            dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
            cx.stop_propagation();
        } else if self.state.update(cx, ComposerState::dismiss) {
            cx.stop_propagation();
        }
    }

    /// The box: Attachments, the text field, a problem or dictation's
    /// status, and the buttons.
    fn field_box(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = cx.entity().downgrade();
        let chips: Vec<AnyElement> = state
            .attachments()
            .iter()
            .enumerate()
            .map(|(index, path)| {
                let view = view.clone();
                let remove = ChipAction::Remove(Box::new(move |_, _, cx| {
                    let _gone = view.update(cx, |this, cx| {
                        this.state
                            .update(cx, |state, cx| state.remove_attachment(index, cx));
                    });
                }));
                attachment_chip(("attachment", index), path, remove, cx)
            })
            .collect();
        let problem = state.problem().map(str::to_owned);
        let owner = cx.entity_id();
        let voice = self
            .dictation
            .as_ref()
            .and_then(|dictation| voice::status(dictation, owner, cx));
        v_flex()
            .id("composer")
            .rounded_xl()
            .border_1()
            .border_color(cx.theme().input)
            .bg(cx.theme().background)
            .shadow_sm()
            .p_1p5()
            .gap_1()
            .drag_over::<ExternalPaths>(|style, _, _, _| style.border_color(brand()))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                this.state
                    .update(cx, |state, cx| state.add_attachments(paths, cx));
            }))
            .when(!chips.is_empty(), |field| {
                field.child(h_flex().flex_wrap().gap_1p5().p_0p5().children(chips))
            })
            .child(
                Textarea::new(&self.input)
                    .appearance(false)
                    .h(px(FIELD_HEIGHT)),
            )
            .children(problem.map(|problem| {
                h_flex()
                    .gap_2()
                    .px_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(div().flex_1().child(problem))
            }))
            .children(voice)
            .child(self.buttons(cx))
    }

    /// Attach, the model, the hint, the context window meter, the
    /// microphone, Stop and Send.
    fn buttons(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let task = self.task.read(cx);
        let working = task
            .info()
            .is_some_and(|info| info.status == TaskStatus::Working);
        let sending = task.is_sending();
        let held_back = task.outside_session(cx);
        let can_send = self.state.read(cx).can_send(cx);
        let state = self.state.clone();
        let stopping = self.task.clone();
        let view = cx.entity().downgrade();
        // Wraps: in a narrow composer the right-hand group drops under the
        // hint rather than run past the edge.
        h_flex()
            .flex_wrap()
            .gap_x_1()
            .gap_y_0p5()
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .child(
                        Button::new("attach-files")
                            .small()
                            .ghost()
                            .icon(gpui::assets::IconName::Paperclip)
                            .tooltip("Attach files")
                            .on_click(move |_, _, cx| {
                                state.update(cx, ComposerState::choose_attachments);
                            }),
                    )
                    .children(harness_menu::harness_picker(&self.task, &self.state, cx))
                    .child(self.model_picker(cx)),
            )
            .child(
                div()
                    .flex_grow_1()
                    .flex_basis(px(HINT_ROOM))
                    .min_w_0()
                    .truncate()
                    .pl_1()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground.opacity(0.8))
                    .child(if held_back {
                        HELD_BACK.to_owned()
                    } else {
                        format!("{} · {HINT}", send_key(cx).hint())
                    }),
            )
            .child(
                h_flex()
                    .flex_none()
                    .ml_auto()
                    .gap_1()
                    .children(
                        task.context_window()
                            .map(|usage| context_window_meter::meter(usage, task.harness(), cx)),
                    )
                    .children(
                        self.dictation
                            .as_ref()
                            .and_then(|dictation| voice::microphone(dictation, cx.entity_id(), cx)),
                    )
                    .when(working, |row| {
                        row.child(
                            Button::new("stop")
                                .small()
                                .outline()
                                .icon(IconName::Square)
                                .label("Stop")
                                .on_click(move |_, _, cx| {
                                    stopping.update(cx, TaskModel::interrupt);
                                }),
                        )
                    })
                    .child(
                        Button::new("send")
                            .small()
                            .primary()
                            .icon(IconName::ArrowUp)
                            .label("Send")
                            .loading(sending)
                            .disabled(!can_send && !sending)
                            .on_click(move |_, _, cx| {
                                // The view is gone only when its window closed.
                                let _gone = view.update(cx, |this, cx| this.send(cx));
                            }),
                    ),
            )
    }

    /// The model and thinking level the Task runs on, and the menu that
    /// changes them.
    fn model_picker(&self, cx: &App) -> impl IntoElement {
        let task = self.task.read(cx);
        let models = &task.options().models;
        let current = task.info().and_then(|info| info.model.as_deref());
        let level = task.info().and_then(|info| info.thinking_level);
        let empty = models.is_empty();
        let state = self.state.clone();
        Button::new("model")
            .small()
            .ghost()
            .label(picker_label(models, current, level))
            .dropdown_caret(true)
            .loading(task.is_changing_model())
            .disabled(empty)
            .tooltip(if empty {
                format!(
                    "The models show up once {} has started",
                    task.harness().agent()
                )
            } else {
                "The model and thinking level this Task runs on, from its next message".to_owned()
            })
            .dropdown_menu(move |menu, window, cx| model_menu::model_menu(menu, &state, window, cx))
    }
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let popup = self.state.read(cx).popup().map(|popup| {
            popup::popup(popup, &self.popup_scroll, cx, move |index, window, cx| {
                let _gone = view.update(cx, |this, cx| this.pick(index, window, cx));
            })
        });
        let paste = self.paste.clone();
        let warning = unmapped::strip(&self.task, &cx.entity().downgrade(), cx);
        v_flex()
            .relative()
            .w_full()
            .capture_action(move |_: &Paste, window, cx| paste.catch(window, cx))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .capture_action(cx.listener(Self::on_tab))
            .capture_action(cx.listener(Self::on_escape))
            .children(popup)
            .children(warning)
            .child(self.field_box(cx))
    }
}

#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod tests;
