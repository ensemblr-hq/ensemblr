//! The composer under a Task's history: the Attachments, the text field
//! with its "/" and "@" popup, dictation's status, and the row of buttons
//! under them (attach, model, context window meter, microphone, Stop,
//! Send). How to send, and what "/" and "@" do, is the empty field's
//! second line.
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
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::tooltip::Tipped as _;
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
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use ensemblr_ui::grow::GrowCap;

use crate::model::composer::{Edit, placeholder, position_of};
use crate::model::draft::appended;
use crate::model::grants::HELD_BACK;
use crate::state::app::{DraftReturned, DraftWaiting};
use crate::state::composer::{ComposerState, Popup};
use crate::state::dictation::{self, Dictated, DictationModel};
use crate::state::shortcuts::{self, send_key};
use crate::state::task::{Sent, TaskModel};
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::paste::PasteCatcher;

pub(crate) mod account_menu;
mod account_reach;
pub(crate) mod context_window_meter;
pub(crate) mod harness_menu;
pub(crate) mod model_menu;
mod popup;
mod strip;
mod unmapped;
mod voice;

/// The lines the text field starts with, before render measures the window.
const START_ROWS: usize = 8;

/// The least the note in the button row keeps, cut short, before the
/// buttons after it drop to a line of their own.
const NOTE_ROOM: f32 = 96.;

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
    /// The most lines the text field grows to, from the window's height.
    max_rows: GrowCap,
    /// The model picker, while open (ADR 0144).
    picker: Option<Entity<ensemblr_ui::model_picker::ModelPicker>>,
    /// Where the picker opens: above the composer, clear of its field.
    lift: ensemblr_ui::model_picker::Lift,
    /// The same for the context window meter's panel.
    meter_lift: ensemblr_ui::model_picker::Lift,
    /// The meter's panel is open.
    meter_open: bool,
    /// How far the open popup last rose above the composer's top edge.
    overlay: f32,
    /// What it last told the Task's view.
    reported: f32,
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
        let empty_text = placeholder(harness);
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(empty_text)
                .submit_on_enter(false)
                .auto_grow(1, START_ROWS)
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
        // Send's tooltip follows the send key the moment it changes.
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
        let lift = ensemblr_ui::model_picker::Lift::default();
        let this = Self {
            task,
            state,
            input,
            paste,
            dictation,
            harness,
            popup_scroll: ScrollHandle::new(),
            max_rows: GrowCap::new(START_ROWS),
            picker: None,
            lift: lift.clone(),
            meter_lift: lift.sibling(),
            meter_open: false,
            overlay: 0.,
            reported: 0.,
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
            self.refresh_placeholder(window, cx);
        }
    }

    /// Puts the placeholder for the Task's Harness in the field.
    fn refresh_placeholder(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let text = placeholder(self.harness);
        self.input
            .update(cx, |input, cx| input.set_placeholder(text, window, cx));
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

    /// Lets the text field grow to two fifths of this window, then scroll
    /// inside; it shrinks back with its text.
    fn fit_rows(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.max_rows
            .fit(&self.input, f32::from(window.line_height()), window, cx);
    }

    /// Whether nothing is typed in the message box.
    pub(crate) fn is_empty(&self, cx: &App) -> bool {
        self.state.read(cx).text().trim().is_empty()
    }

    /// Types `text` into the field, with the cursor at its end, for the
    /// snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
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

    #[cfg(any(test, feature = "ui-snapshots"))]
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
        let words =
            ensemblr_ui::dictation::spaced_insert(&input.value(), input.cursor(), &dictated.text);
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
        if self.picker.is_none() {
            self.move_selection(-1, cx);
        }
    }

    fn on_down(&mut self, _: &MoveDown, _: &mut Window, cx: &mut Context<'_, Self>) {
        if self.picker.is_none() {
            self.move_selection(1, cx);
        }
    }

    /// A plain Enter finishes this composer's recording, or picks from the
    /// popup, whatever the send key. Otherwise the send key decides: the
    /// Enter it names sends, and any other falls through to the field,
    /// which adds a new line. Ctrl+Enter (⌘Enter on macOS) sends even with
    /// the popup open.
    fn on_enter(&mut self, enter: &Enter, window: &mut Window, cx: &mut Context<'_, Self>) {
        // The model picker's keys are its own: Enter picks there.
        if self.picker.is_some() {
            return;
        }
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
        if self.picker.is_some() || !self.popup_has_items(cx) {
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
        if self.picker.is_some() {
            return;
        }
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
        ensemblr_ui::composer_frame::frame(cx)
            .id("composer")
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                this.state
                    .update(cx, |state, cx| state.add_attachments(paths, cx));
            }))
            .when(!chips.is_empty(), |field| {
                field.child(h_flex().flex_wrap().gap_2().p_1().children(chips))
            })
            .child(Textarea::new(&self.input).appearance(false))
            .children(problem.map(|problem| {
                h_flex()
                    .gap_2()
                    .px_2()
                    .text_body()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(div().flex_1().child(problem))
            }))
            .children(voice)
            .child(self.buttons(cx))
            .child(ensemblr_ui::composer_frame::drop_cue::<ExternalPaths>(
                false, cx,
            ))
    }
}

// The row of controls under the box, apart from the box's own behaviour.
impl Composer {
    /// Attach, the Harness, the Account and the model, why some choices wait while
    /// Claude uses the computer, the context window meter, the microphone,
    /// Stop and Send.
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
        let key = send_key(cx);
        let account_picker = account_menu::account_picker(&self.task, &self.state, cx);
        // Beside the Account picker the Harness shows only its mark, so the
        // Account's name has the room.
        let harness_picker =
            harness_menu::harness_picker(&self.task, &self.state, account_picker.is_none(), cx);
        // The Harness picker shows its mark; the model control shows it
        // once the Harness is settled.
        let model_picker = self.model_control(harness_picker.is_none(), cx);
        // Wraps: in a narrow composer the right-hand group drops under the
        // left one rather than run past the edge.
        h_flex()
            .flex_wrap()
            .gap_x_1()
            .gap_y_1()
            // Before the first message the Harness and Account chips join the
            // row; in a narrow composer they wrap rather than run past the edge.
            .child(
                h_flex()
                    .min_w_0()
                    .flex_wrap()
                    .gap_x_1()
                    .gap_y_1()
                    .child(
                        Button::new("attach-files")
                            .ghost()
                            .icon(gpui::assets::IconName::Paperclip)
                            .tip("Attach files")
                            .on_click(move |_, _, cx| {
                                state.update(cx, ComposerState::choose_attachments);
                            }),
                    )
                    .children(harness_picker)
                    .children(account_picker)
                    .child(model_picker),
            )
            .when(held_back, |row| {
                row.child(
                    div()
                        .flex_grow_1()
                        .flex_basis(px(NOTE_ROOM))
                        .min_w_0()
                        .truncate()
                        .pl_1()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(HELD_BACK),
                )
            })
            .child(
                h_flex()
                    .flex_none()
                    .ml_auto()
                    .gap_1()
                    .children(task.context_window().map(|usage| self.meter(usage, task.harness(), cx)))
                    .children(
                        self.dictation
                            .as_ref()
                            .and_then(|dictation| voice::microphone(dictation, cx.entity_id(), cx)),
                    )
                    .when(working, |row| {
                        row.child(
                            Button::new("stop")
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
                            .primary_action(can_send || sending, cx)
                            .icon(IconName::ArrowUp)
                            .label("Send")
                            .tip({
                                let style = shortcuts::key_style(cx);
                                format!("{}. {}", key.hint_in(style), key.detail_in(style))
                            })
                            .loading(sending)
                            .on_click(move |_, _, cx| {
                                // The view is gone only when its window closed.
                                let _gone = view.update(cx, |this, cx| this.send(cx));
                            }),
                    ),
            )
    }
}

/// How far the popup open over the history rises above the composer's
/// top edge, while one is open: the history keeps that room, so its last
/// line ends above the popup, and fades its bottom edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ComposerOverlay(pub(crate) f32);

impl gpui::EventEmitter<ComposerOverlay> for Composer {}

impl Composer {
    /// A lift for a popup opened from under the composer, such as the
    /// context line's Connectors: it rises above the composer as the
    /// composer's own popups do.
    pub(crate) fn sibling_lift(&self) -> ensemblr_ui::model_picker::Lift {
        self.lift.sibling()
    }

    /// Whether a popup is open over the history: the "/" "@" list, the
    /// model picker or the meter's panel.
    fn overlay_open(&self, cx: &App) -> bool {
        self.state.read(cx).popup().is_some() || self.picker.is_some() || self.meter_open
    }

    /// The context window meter, its panel opening above the composer.
    fn meter(
        &self,
        usage: concierge_client::ContextWindowUsage,
        harness: Harness,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let meter = context_window_meter::meter(usage, harness, cx)
            .offset(self.meter_lift.offset())
            .open(self.meter_open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.meter_open = *open;
                cx.notify();
            }))
            .child(Self::overlay_probe(true, cx));
        div()
            .relative()
            .child(meter)
            .child(self.meter_lift.trigger())
    }

    /// Tells the Task's view the room the open popup takes, when that
    /// changed.
    fn report(&mut self, cx: &mut Context<'_, Self>) {
        let room = if self.overlay_open(cx) {
            self.overlay
        } else {
            0.
        };
        if (room - self.reported).abs() > 0.5 {
            self.reported = room;
            cx.emit(ComposerOverlay(room));
        }
    }

    /// A probe for a popup's box that keeps how far it rises: a
    /// Popover's frame sits its gap and ring above the composer, the "/"
    /// "@" list its gap.
    fn overlay_probe(popover: bool, cx: &Context<'_, Self>) -> impl IntoElement + use<> {
        let view = cx.entity().downgrade();
        ensemblr_ui::model_picker::height_probe(move |height, cx| {
            let rise = if popover {
                ensemblr_ui::model_picker::rise(height)
            } else {
                f32::from(height) + popup::GAP
            };
            let _gone = view.update(cx, |this, cx| {
                if (this.overlay - rise).abs() > 0.5 {
                    this.overlay = rise;
                    this.report(cx);
                }
            });
        })
    }
}

impl Render for Composer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.fit_rows(window, cx);
        let view = cx.entity().downgrade();
        let popup = self.state.read(cx).popup().map(|popup| {
            let probe = Self::overlay_probe(false, cx).into_any_element();
            popup::popup(
                popup,
                &self.popup_scroll,
                probe,
                cx,
                move |index, window, cx| {
                    let _gone = view.update(cx, |this, cx| this.pick(index, window, cx));
                },
            )
        });
        self.report(cx);
        let paste = self.paste.clone();
        let warning = unmapped::strip(&self.task, &cx.entity().downgrade(), cx);
        let reach = account_reach::strip(&self.state, cx);
        v_flex()
            .relative()
            .w_full()
            .capture_action(cx.listener(move |this, _: &Paste, window, cx| {
                // A paste into the model picker's search stays there.
                if this.picker.is_none() {
                    paste.catch(window, cx);
                }
            }))
            .capture_action(cx.listener(Self::on_up))
            .capture_action(cx.listener(Self::on_down))
            .capture_action(cx.listener(Self::on_enter))
            .capture_action(cx.listener(Self::on_tab))
            .capture_action(cx.listener(Self::on_escape))
            .children(popup)
            .children(warning)
            .children(reach)
            .child(self.field_box(cx))
            .child(self.lift.field())
    }
}

#[cfg(test)]
mod draft_tests;
#[cfg(test)]
mod tests;
