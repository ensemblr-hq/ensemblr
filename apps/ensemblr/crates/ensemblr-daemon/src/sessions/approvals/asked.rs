//! `ask_user_question`'s Questions (phase 12, Builder C; the plan's
//! §3.10): the control layer's questionnaire takes a Session's question
//! slot as a Harness's own Questions do, so the app's card shows it in
//! place of the composer. One questionnaire waits at a time; the turn's
//! end withdraws it, and so does its caller going away ([`Questionnaire`]
//! dropped). The answer is checked as a Harness's is, then handed to the
//! asker rather than the Harness.

use ensemblr_core::SessionId;
use ensemblr_core::timeline::{EntryKind, QuestionItem};
use ensemblr_harness::QuestionRequest;
use ensemblr_protocol::{Failure, PendingQuestion, QuestionAnswer, QuestionReply};
use tokio::sync::{mpsc, oneshot};

use super::{Pending, item, problem, reply, without_previews};
use crate::sessions::actor::{Actor, Command};
use crate::shared::Shared;

/// What became of a control-layer questionnaire handed to a Session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// It is in front of the user.
    Held,
    /// Other Questions are, and one questionnaire waits at a time.
    Busy,
    /// AFK is on: nobody is there to answer.
    Afk,
}

/// The user's answer to a control-layer questionnaire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answered {
    /// Their replies, checked against the Questions, and what each comes
    /// to as text (`None` for one left unanswered).
    Replies {
        /// As the app sent them.
        replies: Vec<QuestionReply>,
        /// Each Question's answer, in order.
        answers: Vec<Option<String>>,
    },
    /// They dismissed the Questions.
    Declined,
}

/// A questionnaire in a Session's question slot, as its asker holds it:
/// dropped before the answer comes (the caller hung up), it is withdrawn.
#[derive(Debug)]
pub(crate) struct Questionnaire {
    answer: oneshot::Receiver<Answered>,
    /// Where to withdraw it, and its id, until it is answered.
    withdraw: Option<(mpsc::Sender<Command>, String)>,
}

impl Questionnaire {
    /// The user's answer; `None` when it was withdrawn first: the turn
    /// ended, or the Session stopped.
    pub(crate) async fn answered(mut self) -> Option<Answered> {
        let answered = (&mut self.answer).await.ok();
        self.withdraw = None;
        answered
    }
}

impl Drop for Questionnaire {
    fn drop(&mut self) {
        let Some((commands, request)) = self.withdraw.take() else {
            return;
        };
        if commands.try_send(Command::Unask { request }).is_err() {
            tracing::warn!(
                "couldn't withdraw a questionnaire nobody waits on; the turn's end will"
            );
        }
    }
}

/// Asks `session`'s actor to show again whether it waits for the user: a
/// control confirmation for one of its calls came or went (phase 12), so
/// its Needs you mark follows the confirmation's card.
pub(crate) fn confirming(shared: &Shared, session: SessionId) {
    let Some(commands) = shared.sessions.commands(session) else {
        return;
    };
    if let Err(mpsc::error::TrySendError::Full(command)) = commands.try_send(Command::Confirming) {
        tokio::spawn(async move {
            let _gone = commands.send(command).await;
        });
    }
}

/// Puts `request`'s Questions in `session`'s question slot for the
/// control layer: the questionnaire to await, or why it isn't asked.
///
/// # Errors
///
/// `session_not_running` when its Harness doesn't run.
pub(crate) async fn ask(
    shared: &Shared,
    session: SessionId,
    request: QuestionRequest,
) -> Result<Result<Questionnaire, Asked>, Failure> {
    let commands = shared
        .sessions
        .commands(session)
        .ok_or(Failure::SessionNotRunning { session })?;
    let id = request.id.as_str().to_owned();
    let (reply, answer) = oneshot::channel();
    let (done, asked) = oneshot::channel();
    let gone = Failure::SessionNotRunning { session };
    commands
        .send(Command::Ask {
            request,
            reply,
            done,
        })
        .await
        .map_err(|_| gone.clone())?;
    match asked.await.map_err(|_| gone)? {
        Asked::Held => Ok(Ok(Questionnaire {
            answer,
            withdraw: Some((commands, id)),
        })),
        refused => Ok(Err(refused)),
    }
}

impl Actor {
    /// `ask_user_question`'s Questions (phase 12): held like a Harness's
    /// own, one questionnaire at a time, refused while AFK is on.
    pub(in crate::sessions) async fn ask(
        &mut self,
        request: QuestionRequest,
        reply: oneshot::Sender<Answered>,
    ) -> Asked {
        if self.gate.afk() {
            return Asked::Afk;
        }
        let busy = self
            .gate
            .pending
            .iter()
            .any(|pending| matches!(pending, Pending::Question { .. } | Pending::Asked { .. }));
        if busy {
            return Asked::Busy;
        }
        let questions: Vec<QuestionItem> = request.questions.iter().map(item).collect();
        let shown = PendingQuestion {
            request: request.id.as_str().to_owned(),
            questions,
            parent_call: None,
        };
        let kind = EntryKind::QuestionAsked {
            request: shown.request.clone(),
            questions: without_previews(&shown.questions),
        };
        self.out.record(kind, None).await;
        self.gate.pending.push(Pending::Asked {
            request,
            shown,
            reply,
        });
        self.publish_gate();
        Asked::Held
    }

    /// `AnswerQuestion` for a control-layer questionnaire: checked as a
    /// Harness's Questions are, then handed to its asker.
    pub(in crate::sessions) async fn answer_asked(
        &mut self,
        index: usize,
        request: &str,
        answer: QuestionAnswer,
    ) -> Result<(), Failure> {
        let Some(Pending::Asked { request: asked, .. }) = self.gate.pending.get(index) else {
            return Err(Failure::UnknownPrompt {
                request: request.to_owned(),
            });
        };
        let (answered, answers, declined) = match answer {
            QuestionAnswer::Replies { replies } => {
                let checked: Vec<ensemblr_harness::Reply> =
                    replies.iter().cloned().map(reply).collect();
                let answers = asked
                    .answer(&checked)
                    .map_err(|error| problem(&error))?
                    .answers;
                let answered = Answered::Replies {
                    replies,
                    answers: answers.clone(),
                };
                (answered, answers, false)
            }
            QuestionAnswer::Decline => (Answered::Declined, Vec::new(), true),
        };
        if let Pending::Asked { reply, .. } = self.gate.pending.remove(index) {
            let _gone = reply.send(answered);
        }
        let kind = EntryKind::QuestionAnswered {
            request: request.to_owned(),
            answers,
            declined,
        };
        self.out.record(kind, None).await;
        self.publish_gate();
        Ok(())
    }
}
