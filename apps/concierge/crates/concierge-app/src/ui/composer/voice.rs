//! Dictation in the composer: hands the app's [`DictationModel`] to
//! `ensemblr_ui::dictation`, which draws the microphone button and the
//! status line the same in both apps (ADR 0027, 0142).

use std::rc::Rc;

use ensemblr_ui::dictation::{self as voice, Actions, Voice};
use gpui::{AnyElement, App, Entity, EntityId};

use crate::model::dictation::Recovery;
use crate::state::dictation::{DictationModel, Phase};
use crate::words::tr;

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
        voice_of(self.phase())
    }

    fn toggle_for(&mut self, owner: EntityId, cx: &mut gpui::Context<'_, Self>) {
        self.toggle(owner, cx);
    }

    fn actions(model: &Entity<Self>, owner: EntityId) -> Actions {
        actions(model, owner)
    }
}

/// The microphone button; `None` where dictation can't run.
pub(super) fn microphone(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    voice::microphone_of(dictation, owner, cx)
}

/// The status line for the dictation `owner` started; `None` when there is
/// nothing to say.
pub(super) fn status(
    dictation: &Entity<DictationModel>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    voice::status_of(dictation, owner, cx)
}

/// `phase` as the shared part draws it.
fn voice_of(phase: &Phase) -> Voice {
    match phase {
        Phase::Idle => Voice::Idle,
        Phase::Confirming => Voice::Confirming,
        Phase::Downloading { progress, ours } => {
            let (downloaded, total) = progress.get();
            Voice::Downloading {
                downloaded,
                total,
                ours: *ours,
            }
        }
        Phase::Starting => Voice::Starting,
        Phase::Recording(recording) => Voice::Recording {
            level: recording.level(),
            elapsed: recording.elapsed(),
        },
        Phase::Transcribing => Voice::Transcribing,
        Phase::Failed {
            message, recovery, ..
        } => Voice::Failed {
            message: message.clone().into(),
            notice: *recovery == Recovery::Notice,
            retry: match recovery {
                Recovery::Retry => Some(tr("composer-voice-retry")),
                Recovery::Redownload => Some(tr("composer-voice-redownload")),
                Recovery::Download
                | Recovery::Notice
                | Recovery::Wait
                | Recovery::Quiet
                | Recovery::Hide => None,
            },
        },
    }
}

/// What the status line's buttons do to `dictation`.
fn actions(dictation: &Entity<DictationModel>, owner: EntityId) -> Actions {
    let on = |run: fn(&mut DictationModel, EntityId, &mut gpui::Context<'_, DictationModel>)| {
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
