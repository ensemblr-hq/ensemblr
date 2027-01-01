//! What the Quick panel shows of a chat, in the shared timeline's words
//! (ADR 0131): the question as a prompt, the working row while the agent
//! thinks or works, its answer with Copy, how much work it took, a notice,
//! a permission request as a card that sends the user to the Main window,
//! what went wrong, and the agent's Questions in their own card.

use std::rc::Rc;

use concierge_core::Harness;
use ensemblr_ui::timeline::{
    Actions, Answer, Approval, ApprovalCard, Choice, ChoiceStyle, Column, Entry, Failure, Id, Line,
    Notice, Preset, Prompt, ToolKind, Why, WhyTone, WorkLine, Working,
};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::TextView;
use gpui_component::v_flex;

use super::{Part, PopOut, QuickPanel};
use crate::model::failure::{self, Around, SignIn, Way};
use crate::model::quick::Phase;
use crate::state::pictures;
use crate::state::quick::QuickPanelState;
use crate::ui::task_view::follow_in_app;
use crate::ui::{file_menu, markdown};
use crate::words::{tr, tr_with};

/// The keys of the panel's lines.
const QUESTION: &str = "quick-question";
const WORK: &str = "quick-work";
const ANSWER: &str = "quick-answer";
const NOTICE: &str = "quick-notice";
const PERMISSION: &str = "quick-permission";
const FAILED: &str = "quick-failed";
const PROBLEM: &str = "quick-problem";
const ASKING: &str = "quick-asking";

/// The permission card's one answer: look at it in the Main window.
const REVIEW: &str = "quick-pop-out-permission";

impl QuickPanel {
    /// The chat's answer, scrolling inside the panel when the panel can't
    /// grow enough to show it whole.
    pub(super) fn answer(&self, cx: &Context<'_, Self>) -> AnyElement {
        let column = Self::column(cx);
        let lines = self.lines(cx);
        let content = v_flex()
            .relative()
            .gap_3()
            .child(Self::measure(Part::Answer, cx))
            .children(lines.iter().map(|line| {
                // Drawn as the panel lays itself out: a line's text needs
                // `App`, which the panel's render lends only as its context.
                LineElement {
                    column: column.clone(),
                    line: line.clone(),
                }
            }));
        v_flex()
            .id("quick-answer")
            .flex_1()
            .min_h_0()
            .px_1()
            .overflow_y_scrollbar()
            .child(content)
            .into_any_element()
    }

    /// The lines of the chat as the panel shows it.
    ///
    /// Returns them from `cx`. The chat is made on the daemon's default
    /// Harness, so it names its agent once it exists; before that, the Harness
    /// the panel will ask.
    fn lines(&self, cx: &App) -> Vec<Line> {
        let state = self.state.read(cx);
        let answer = state.answer();
        let thinking = state.phase() == Phase::Asking && state.error(cx).is_none();
        let agent = state
            .harness(cx)
            .map_or(tr("composer-quick-agent-generic"), Harness::agent);
        let line = |key: &'static str, entry| Line::new(Id::new(key, 0), entry);
        let working = thinking || answer.streaming;
        let work = match (working, answer.tools) {
            (true, 0) if answer.text.is_empty() => Some(Entry::Working(Working {
                label: tr_with("composer-quick-thinking", &[("agent", agent.into())]).into(),
                ..Working::default()
            })),
            (true, tools) if tools > 0 => Some(Entry::Working(Working {
                label: ensemblr_ui::timeline::words::tool_calls(tools).into(),
                ..Working::default()
            })),
            (false, tools) if tools > 0 => Some(Entry::Work(WorkLine {
                calls: tools,
                ..WorkLine::default()
            })),
            _ => None,
        };
        let question = state.question().map(|question| {
            line(
                QUESTION,
                Entry::Prompt(Prompt {
                    text: question.to_owned().into(),
                    ..Prompt::default()
                }),
            )
        });
        let text = (!answer.text.is_empty()).then(|| {
            line(
                ANSWER,
                Entry::Answer(Answer {
                    markdown: answer.text.clone().into(),
                    streaming: answer.streaming,
                    last: !answer.streaming,
                    latest: true,
                    copied: self.copied,
                    ..Answer::default()
                }),
            )
        });
        let notice = answer.notice.as_ref().map(|notice| {
            line(
                NOTICE,
                Entry::Notice(Notice {
                    text: notice.text().into_owned().into(),
                    ..Notice::default()
                }),
            )
        });
        let failed = self
            .failed(cx)
            .map(|failed| line(FAILED, Entry::Failure(failed)));
        let permission = answer.needs_permission.then(|| {
            line(
                PERMISSION,
                Entry::Approval(Approval::Pending(permission(agent))),
            )
        });
        let problem = state.error(cx).map(|error| {
            line(
                PROBLEM,
                Entry::Failure(Failure {
                    title: error.to_owned().into(),
                    ..Failure::default()
                }),
            )
        });
        let asking = self.asking(cx).map(|_| line(ASKING, Entry::Slot));
        question
            .into_iter()
            .chain(text)
            .chain(work.map(|work| line(WORK, work)))
            .chain(notice)
            .chain(failed)
            .chain(permission)
            .chain(problem)
            .chain(asking)
            .collect()
    }

    /// Why the turn failed, when it did, with the ways on that work from here.
    /// The Main window shows a sign-in under way, and has the composer.
    fn failed(&self, cx: &App) -> Option<Failure> {
        let state = self.state.read(cx);
        let (failed, at) = state.answer().failure.as_ref()?;
        let harness = state.harness(cx)?;
        let chat = state.chat()?.read(cx);
        let app = chat.app().read(cx);
        let sign_in = match app.sign_in_after(harness, *at) {
            SignIn::Shown => SignIn::Needed,
            stands => stands,
        };
        let row = failure::turn(
            failed,
            Around {
                harness,
                sign_in,
                details: self.details_open,
                picked_up: false,
                writes: chat.can_write(),
            },
        );
        Some(Failure {
            recoveries: row
                .recoveries
                .into_iter()
                .filter(|way| !matches!(Way::of_id(&way.id), Some(Way::NewChat | Way::SwitchModel)))
                .collect(),
            ..row
        })
    }

    /// Takes `way` on from the failure: Continue in the panel, the status page
    /// in the browser, and the sign-in and Diagnostics in the Main window, which
    /// shows how they go.
    fn follow_way(&mut self, way: Way, cx: &mut Context<'_, Self>) {
        if way == Way::Continue {
            self.details_open = false;
            self.state.update(cx, QuickPanelState::continue_chat);
            return;
        }
        let state = self.state.read(cx);
        let (Some(harness), Some(chat)) = (state.harness(cx), state.chat()) else {
            return;
        };
        let app = chat.read(cx).app().clone();
        follow_in_app(way, harness, &app, cx);
        match way {
            Way::SignIn => self.pop_out(cx),
            Way::Diagnostics => cx.emit(PopOut),
            _ => {}
        }
    }

    /// How the panel's lines draw and what their presses do: the work line
    /// and the permission card pop the chat out into the Main window, where
    /// both are answered; a failure's Details open here; Copy copies the
    /// answer. Its text shows the Chat's pictures, which the daemon resolves,
    /// and opens its links' files as the Task's are.
    fn column(cx: &Context<'_, Self>) -> Column {
        let pop = |cx: &Context<'_, Self>| {
            let panel = cx.entity().downgrade();
            move |cx: &mut App| {
                let _gone = panel.update(cx, QuickPanel::pop_out);
            }
        };
        let (work, answer) = (pop(cx), pop(cx));
        let details = cx.entity().downgrade();
        let ways = cx.entity().downgrade();
        let paused = cx.entity().downgrade();
        let copy = cx.entity().downgrade();
        let slot = cx.entity().downgrade();
        let drawn = cx.entity().downgrade();
        let actions = Actions {
            toggle: Some(Rc::new(move |id: &Id, _: &mut Window, cx: &mut App| {
                if id.key.as_ref() == FAILED {
                    let _gone = details.update(cx, QuickPanel::toggle_details);
                } else {
                    work(cx);
                }
            })),
            recover: Some(Rc::new(
                move |_, choice: &SharedString, _: &mut Window, cx: &mut App| {
                    if let Some(way) = Way::of_id(choice) {
                        let _gone = ways.update(cx, |panel, cx| panel.follow_way(way, cx));
                    }
                },
            )),
            recovery_paused: Some(Rc::new(move |_, choice, cx| {
                choice.and_then(Way::of_id) == Some(Way::Continue)
                    && paused.upgrade().is_some_and(|panel| {
                        panel.read(cx).state.read(cx).update_restart_pending(cx)
                    })
            })),
            answer: Some(Rc::new(move |_, _, _: &mut Window, cx: &mut App| {
                answer(cx);
            })),
            copy: Some(Rc::new(move |_, _: &mut Window, cx: &mut App| {
                let _gone = copy.update(cx, QuickPanel::copy_answer);
            })),
            text: Some(Rc::new(move |_, _, text: &SharedString, cx: &mut App| {
                let (media, app) = drawn
                    .upgrade()
                    .and_then(|panel| {
                        let chat = panel.read(cx).state.read(cx).chat()?;
                        let chat = chat.read(cx);
                        Some((
                            pictures::resolver(chat.app(), chat.id(), cx),
                            chat.app().downgrade(),
                        ))
                    })
                    .unzip();
                TextView::markdown("quick-answer-text", text.clone())
                    .plugin(markdown::Answers::answer(Preset::concierge().shown()).media(media))
                    .on_link_click(file_menu::on_link(app))
                    .into_any_element()
            })),
            slot: Some(Rc::new(move |_, cx: &mut App| {
                slot.upgrade()
                    .and_then(|panel| panel.read(cx).asking(cx))
                    .map_or_else(|| div().into_any_element(), IntoElement::into_any_element)
            })),
            ..Actions::default()
        };
        Column::new(Preset::concierge(), actions)
    }

    /// Opens or folds what the Harness said of the answer's failure.
    pub(crate) fn toggle_details(&mut self, cx: &mut Context<'_, Self>) {
        self.details_open = !self.details_open;
        cx.notify();
    }

    /// Puts the answer on the clipboard, and says so on its button.
    fn copy_answer(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.state.read(cx).answer().text.clone();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied = true;
        cx.notify();
    }
}

/// The card that says the chat waits for a permission the panel can't
/// answer, and opens it in the Main window.
fn permission(agent: &str) -> ApprovalCard {
    ApprovalCard {
        request: PERMISSION.into(),
        asker: None,
        kind: ToolKind::Other,
        title: tr_with(
            "composer-quick-permission-title",
            &[("agent", agent.into())],
        )
        .into(),
        subtitle: None,
        position: None,
        why: Some(Why {
            sentence: tr("composer-quick-permission-why").into(),
            tone: WhyTone::Plain,
        }),
        trigger: None,
        reason: None,
        held: None,
        input: SharedString::default(),
        details_open: false,
        choices: vec![Choice {
            id: REVIEW.into(),
            label: tr("composer-quick-permission-review").into(),
            tooltip: None,
            style: ChoiceStyle::Primary,
            disabled: false,
            loading: false,
        }],
    }
}

/// One of the panel's lines, drawn when the panel lays itself out.
#[derive(IntoElement)]
struct LineElement {
    column: Column,
    line: Line,
}

impl gpui::RenderOnce for LineElement {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .w_full()
            .when(matches!(self.line.entry, Entry::Answer(_)), |answer| {
                ensemblr_ui::type_ramp::TypeRamp::text_reading(answer)
            })
            .child(self.column.entry(&self.line, cx))
    }
}
