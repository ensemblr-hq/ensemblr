//! The agent's Questions in a chat: the card both apps share
//! (`ensemblr_ui::question`), over one Session's timeline.

use ensemblr_client::{QuestionAnswer, QuestionReply};
use ensemblr_core::HarnessId;
use ensemblr_ui::question::{Answer, Asked, Choice, Place, Question, QuestionCard, Reply};
use gpui::{App, AppContext as _, Context, Entity, Task, Window};

use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::timeline::agent_name;

#[cfg(test)]
mod tests;

/// The card for the oldest Questions `timeline`'s Session waits on, answering
/// through `app`'s client. New ones leave the keyboard where it is.
pub(crate) fn card(
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<QuestionCard> {
    cx.new(|cx| {
        let (answering_app, answering) = (app.clone(), timeline.clone());
        let mut card = QuestionCard::new(
            Place::Window,
            move |request, answer, cx| send(&answering_app, &answering, request, answer, cx),
            window,
            cx,
        );
        follow(&mut card, app, timeline, window, cx);
        let app = app.clone();
        cx.observe_in(timeline, window, move |card, timeline, window, cx| {
            follow(card, &app, &timeline, window, cx);
        })
        .detach();
        card
    })
}

/// The Harness of `timeline`'s Session, once known.
pub(crate) fn harness(
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    cx: &App,
) -> Option<HarnessId> {
    let timeline = timeline.read(cx);
    timeline
        .summary()
        .map(|summary| summary.harness)
        .or_else(|| {
            app.read(cx)
                .store()
                .sessions
                .get(&timeline.session())
                .map(|summary| summary.harness)
        })
}

/// Shows `card` the oldest Questions `timeline`'s Session waits on.
fn follow(
    card: &mut QuestionCard,
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut Context<'_, QuestionCard>,
) {
    card.follow(
        |cx| {
            let waiting = timeline.read(cx).detail()?.questions.first();
            waiting.map(|waiting| waiting.request.as_str())
        },
        |cx| asked(app, timeline, cx),
        window,
        cx,
    );
}

/// The oldest Questions that wait, as the card shows them.
fn asked(app: &Entity<AppState>, timeline: &Entity<SessionTimeline>, cx: &App) -> Asked {
    let waiting = timeline
        .read(cx)
        .detail()
        .and_then(|detail| detail.questions.first());
    let questions = waiting.map_or(&[][..], |waiting| &waiting.questions);
    Asked {
        agent: agent_name(harness(app, timeline, cx)).into(),
        asker: None,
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

/// Takes `answer` to the Questions of `request` to the daemon that holds
/// `timeline`'s Session; resolves to whether it arrived.
fn send(
    app: &Entity<AppState>,
    timeline: &Entity<SessionTimeline>,
    request: String,
    answer: Answer,
    cx: &mut App,
) -> Task<bool> {
    let session = timeline.read(cx).session();
    let app = app.read(cx);
    let (Some(client), Some(io)) = (app.client_of_session(session).cloned(), app.io()) else {
        return Task::ready(false);
    };
    let answer = wire(answer);
    let running = io.run(async move { client.answer_question(session, request, answer).await });
    cx.spawn(async move |_| match running.await {
        Some(Ok(())) => true,
        Some(Err(error)) => {
            tracing::warn!(%error, "the daemon refused the answer");
            false
        }
        // The runtime is shutting down with the app.
        None => false,
    })
}

/// `answer` as the daemon takes it.
fn wire(answer: Answer) -> QuestionAnswer {
    match answer {
        Answer::Replies(replies) => QuestionAnswer::Replies {
            replies: replies.into_iter().map(reply).collect(),
        },
        Answer::Decline => QuestionAnswer::Decline,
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
