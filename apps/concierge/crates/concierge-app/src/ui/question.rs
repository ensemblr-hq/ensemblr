//! Claude's Questions in the Main window's Task view and in the Quick panel:
//! the card both apps share (`ensemblr_ui::question`), over one Task's model.

use concierge_client::{QuestionAnswer, QuestionReply};
use ensemblr_ui::question::{Answer, Asked, Choice, Place, Question, QuestionCard, Reply};
use gpui::{App, AppContext as _, Context, Entity, Focusable as _, Window};

use crate::model::permission;
use crate::state::task::TaskModel;

/// A card in `place` for the oldest Questions `model` waits on. New ones take
/// the keyboard when `may_claim` says so: not while the user is writing
/// something elsewhere.
pub(crate) fn card(
    model: &Entity<TaskModel>,
    place: Place,
    may_claim: impl Fn(&App) -> bool + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<QuestionCard> {
    cx.new(|cx| {
        let answering = model.clone();
        let mut card = QuestionCard::new(
            place,
            move |request, answer, cx| {
                answering.update(cx, |model, cx| {
                    model.answer_questions(request, wire(answer), cx)
                })
            },
            window,
            cx,
        );
        follow(&mut card, model, &may_claim, window, cx);
        cx.observe_in(model, window, move |card, model, window, cx| {
            follow(card, &model, &may_claim, window, cx);
        })
        .detach();
        card
    })
}

/// Shows `card` the oldest Questions `model` waits on, and gives it the
/// keyboard when they are new and `may_claim` agrees.
fn follow(
    card: &mut QuestionCard,
    model: &Entity<TaskModel>,
    may_claim: &impl Fn(&App) -> bool,
    window: &mut Window,
    cx: &mut Context<'_, QuestionCard>,
) {
    let came = card.follow(
        |cx| {
            let prompt = model.read(cx).timeline().questions().first();
            prompt.map(|prompt| prompt.request.as_str())
        },
        |cx| asked(model.read(cx)),
        window,
        cx,
    );
    if came && may_claim(cx) {
        window.focus(&card.focus_handle(cx), cx);
    }
}

/// The oldest Questions `model` waits on, as the card shows them.
fn asked(model: &TaskModel) -> Asked {
    let prompt = model.timeline().questions().first();
    let questions = prompt.map_or(&[][..], |prompt| &prompt.questions);
    Asked {
        agent: prompt
            .and_then(|prompt| prompt.agent.as_ref())
            .map_or(model.harness(), |agent| agent.harness)
            .agent()
            .into(),
        asker: prompt
            .and_then(|prompt| prompt.agent.as_ref())
            .map(|agent| permission::asker(agent).into()),
        questions: questions
            .iter()
            .map(|question| Question {
                header: question.header.clone(),
                question: question.question.clone(),
                multi_select: question.multi_select,
                options: question
                    .options
                    .iter()
                    .map(|option| Choice {
                        label: option.label.clone(),
                        description: option.description.clone(),
                        preview: option.preview.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// `answer` as the daemon takes it.
fn wire(answer: Answer) -> QuestionAnswer {
    match answer {
        Answer::Replies(replies) => QuestionAnswer::Answered {
            replies: replies.into_iter().map(reply).collect(),
        },
        Answer::Decline => QuestionAnswer::Declined,
    }
}

/// `reply` as the daemon takes it.
fn reply(reply: Reply) -> QuestionReply {
    let Reply {
        picked,
        other,
        notes,
    } = reply;
    QuestionReply {
        picked,
        other,
        notes,
    }
}
