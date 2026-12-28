//! Dictation in the composer (ADR 0142): hands the app's
//! [`DictationModel`] to `ensemblr_ui::dictation`, which draws the
//! microphone button and the status line the same as Concierge's.

use std::rc::Rc;

use ensemblr_ui::dictation::{self as voice, Actions, Voice};
use gpui::{AnyElement, Context, Entity, EntityId, Window};

use super::ComposerView;
use crate::model::dictation::retry_label;
use crate::state::chat::composer::ComposerState;
use crate::state::dictation::{Dictated, DictationModel, Phase};

impl voice::Source for DictationModel {
    fn hidden(&self) -> bool {
        self.is_hidden()
    }

    fn answers_to(&self, owner: EntityId) -> bool {
        DictationModel::answers_to(self, owner)
    }

    fn owned_by(&self, owner: EntityId) -> bool {
        self.is_owned_by(owner)
    }

    fn voice(&self) -> Voice {
        voice_of(self)
    }

    fn toggle_for(&mut self, owner: EntityId, cx: &mut Context<'_, Self>) {
        self.toggle(owner, cx);
    }

    fn actions(model: &Entity<Self>, owner: EntityId) -> Actions {
        actions(model, owner)
    }
}

/// The model's phase as the shared part draws it.
fn voice_of(model: &DictationModel) -> Voice {
    match model.phase() {
        Phase::Idle => Voice::Idle,
        Phase::Confirming => Voice::Confirming {
            size: model.progress().1,
        },
        Phase::Downloading { .. } => {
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
        not_now: on(DictationModel::cancel),
        download: on(|d, _, cx| d.download(cx)),
        cancel_download: on(|d, _, cx| d.cancel_download(cx)),
        retry: on(|d, _, cx| d.retry(cx)),
        dismiss: on(DictationModel::cancel),
    }
}

impl ComposerView {
    /// Follows the app's dictation: a tab whose composer starts one is the
    /// user's ([`ComposerState::claim`]), what it started stops when it
    /// closes, and its words land at the caret.
    ///
    /// # Arguments
    ///
    /// * `dictation` - the app's dictation.
    /// * `window` - the composer's window.
    /// * `cx` - the composer's context.
    ///
    /// # Returns
    ///
    /// The subscriptions to keep while the composer lives.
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
            cx.observe(dictation, |this, dictation, cx| {
                if dictation.read(cx).is_owned_by(cx.entity_id()) {
                    this.state.update(cx, ComposerState::claim);
                }
                cx.notify();
            }),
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
        self.dictation_if(cx, DictationModel::is_recording_for, DictationModel::toggle)
    }

    /// Escape throws this composer's recording away or stops its
    /// microphone starting.
    pub(super) fn cancel_dictation(&self, cx: &mut Context<'_, Self>) -> bool {
        self.dictation_if(cx, DictationModel::is_listening_for, DictationModel::cancel)
    }

    /// Does `act` to this composer's dictation when `applies`; true when it
    /// did, so the key goes no further.
    fn dictation_if(
        &self,
        cx: &mut Context<'_, Self>,
        applies: fn(&DictationModel, EntityId) -> bool,
        act: fn(&mut DictationModel, EntityId, &mut Context<'_, DictationModel>),
    ) -> bool {
        let owner = cx.entity_id();
        let Some(dictation) = self
            .dictation
            .as_ref()
            .filter(|dictation| applies(dictation.read(cx), owner))
        else {
            return false;
        };
        dictation.update(cx, |dictation, cx| act(dictation, owner, cx));
        true
    }

    /// The microphone, where the settings show it and it can run; `cx` reads the
    /// dictation.
    pub(super) fn microphone(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if !self.facts.dictation {
            return None;
        }
        voice::microphone_of(self.dictation.as_ref()?, cx.entity_id(), cx)
    }

    /// This composer's dictation status line, read with `cx`; `None` when there
    /// is nothing to say.
    pub(super) fn dictation_status(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        voice::status_of(self.dictation.as_ref()?, cx.entity_id(), cx)
    }
}
