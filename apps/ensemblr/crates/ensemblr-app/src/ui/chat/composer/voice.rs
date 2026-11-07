//! Dictation in the composer (ADR 0142): hands the app's
//! [`DictationModel`] to `ensemblr_ui::dictation`, which draws the
//! microphone button and the status line the same as Concierge's.

use std::rc::Rc;

use ensemblr_ui::dictation::{self as voice, Actions, Owner, Voice};
use gpui::{AnyElement, App, Context, Entity, EntityId, Window};

use super::ComposerView;
use crate::model::dictation::retry_label;
use crate::state::dictation::{Dictated, DictationModel, Phase};

/// The microphone button; `None` where dictation can't run.
pub(super) fn microphone(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    let model = dictation.read(cx);
    if model.is_hidden() {
        return None;
    }
    let who = Owner {
        answers: model.answers_to(owner),
        owns: model.is_owned_by(owner),
    };
    let dictation = dictation.clone();
    let toggle: voice::Action = Rc::new(move |_, cx| {
        dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
    });
    Some(voice::microphone(&voice_of(model), who, toggle, cx))
}

/// The status line for the dictation `owner` started; `None` when there is
/// nothing to say.
pub(super) fn status(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    let model = dictation.read(cx);
    if !model.is_owned_by(owner) {
        return None;
    }
    voice::status(&voice_of(model), &actions(dictation, owner), cx)
}

/// The model's phase as the shared part draws it.
fn voice_of(model: &DictationModel) -> Voice {
    match model.phase() {
        Phase::Idle => Voice::Idle,
        Phase::Confirming => Voice::Confirming,
        Phase::Downloading => {
            let (downloaded, total) = model.progress();
            Voice::Downloading {
                downloaded,
                total,
                ours: true,
            }
        }
        Phase::Starting => Voice::Starting,
        Phase::Recording(take) => Voice::Recording {
            level: take.level(),
            elapsed: take.elapsed(),
        },
        Phase::Transcribing => Voice::Transcribing,
        Phase::Failed {
            trouble, recovery, ..
        } => Voice::Failed {
            message: crate::strings::dictation::trouble(*trouble).into(),
            notice: *recovery == crate::model::dictation::Recovery::Notice,
            retry: retry_label(*recovery),
        },
    }
}

/// What the status line's buttons do to `dictation`.
fn actions(dictation: &Entity<DictationModel>, owner: EntityId) -> Actions {
    let on = |run: fn(&mut DictationModel, EntityId, &mut Context<'_, DictationModel>)| {
        let dictation = dictation.clone();
        let action: voice::Action = Rc::new(move |_, cx| {
            dictation.update(cx, |dictation, cx| run(dictation, owner, cx));
        });
        action
    };
    Actions {
        not_now: on(|d, owner, cx| d.cancel(owner, cx)),
        download: on(|d, _, cx| d.download(cx)),
        cancel_download: on(|d, _, cx| d.cancel_download(cx)),
        retry: on(|d, _, cx| d.retry(cx)),
        dismiss: on(|d, owner, cx| d.cancel(owner, cx)),
    }
}

impl ComposerView {
    /// Follows the app's dictation: what this composer started stops when
    /// it closes, and its words land at the caret.
    pub(super) fn follow_dictation(
        dictation: &Entity<DictationModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<gpui::Subscription> {
        let owner = cx.entity_id();
        let released = dictation.clone();
        vec![
            cx.on_release(move |_, cx| {
                released.update(cx, |dictation, cx| dictation.release(owner, cx));
            }),
            cx.observe(dictation, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                dictation,
                window,
                |this, _, dictated: &Dictated, window, cx| this.dictated(dictated, window, cx),
            ),
        ]
    }

    /// Words a dictation this composer started, at the caret.
    fn dictated(&mut self, dictated: &Dictated, window: &mut Window, cx: &mut Context<'_, Self>) {
        if dictated.owner != cx.entity_id() {
            return;
        }
        let input = self.input.read(cx);
        let words = voice::spaced_insert(&input.value(), input.cursor(), &dictated.text);
        self.input.update(cx, |input, cx| {
            input.insert(words, window, cx);
            input.focus(window, cx);
        });
        self.sync(true, cx);
    }

    /// Enter finishes this composer's recording.
    pub(super) fn finish_dictation(&self, cx: &mut Context<'_, Self>) -> bool {
        let owner = cx.entity_id();
        let Some(dictation) = self
            .dictation
            .as_ref()
            .filter(|dictation| dictation.read(cx).is_recording_for(owner))
        else {
            return false;
        };
        dictation.update(cx, |dictation, cx| dictation.toggle(owner, cx));
        true
    }

    /// Escape throws this composer's recording away or stops its
    /// microphone starting.
    pub(super) fn cancel_dictation(&self, cx: &mut Context<'_, Self>) -> bool {
        let owner = cx.entity_id();
        let Some(dictation) = self
            .dictation
            .as_ref()
            .filter(|dictation| dictation.read(cx).is_listening_for(owner))
        else {
            return false;
        };
        dictation.update(cx, |dictation, cx| dictation.cancel(owner, cx));
        true
    }

    /// The microphone, where the settings show it and it can run.
    pub(super) fn microphone(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if !self.facts.dictation {
            return None;
        }
        microphone(self.dictation.as_ref()?, cx.entity_id(), cx)
    }

    /// This composer's dictation status line.
    pub(super) fn dictation_status(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        status(self.dictation.as_ref()?, cx.entity_id(), cx)
    }
}
