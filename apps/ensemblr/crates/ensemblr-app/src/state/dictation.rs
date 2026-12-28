//! [`DictationModel`]: the composer's dictation, one for the whole app
//! (ADR 0142, 0289).
//!
//! The app records the microphone; the daemon keeps the speech models,
//! downloads them and transcribes. A dictation begins on the model the app's
//! preference names and keeps it until it ends. This model walks
//! one dictation at a time through asking to download the model, downloading
//! it, recording and transcribing, and keeps the daemon's last word on the
//! models for Settings. Recording runs on GPUI's background executor, the daemon's
//! answers on the client's runtime. The composer that started a dictation
//! gets its words through [`Dictated`], and only it can finish or cancel
//! it; when it goes, [`DictationModel::release`] stops what it started.

use std::time::Duration;

use ensemblr_client::{Client, ClientError, DictationStatus, SpeechModel, SpeechModelId};
use ensemblr_dictation::{Capture, Dictation, DictationError};
use ensemblr_ui::dictation::{Hold, Stage};
use gpui::{App, AppContext as _, Context, Entity, EntityId, EventEmitter, Global, Task};
use tokio::sync::oneshot;

use crate::model::dictation::{Recovery, Trouble, recovery};
use crate::runtime::Io;
use crate::state::app::AppState;

/// How often a recording's level and time are read again.
const TICK: Duration = Duration::from_millis(50);

/// How often a running download's progress is asked again.
const POLL: Duration = Duration::from_millis(250);

/// The app's one dictation.
struct DictationGlobal(Entity<DictationModel>);

impl Global for DictationGlobal {}

/// Sets dictation up for the app, following the daemon through `app`'s
/// client on `io`.
pub(crate) fn start(app: &Entity<AppState>, io: &Io, cx: &mut App) {
    let model = cx.new(|cx| DictationModel::new(app.clone(), Some(io.clone()), cx));
    cx.set_global(DictationGlobal(model));
}

/// Sets up dictation that follows nothing, for snapshots and view tests.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn offline(app: &Entity<AppState>, cx: &mut App) -> Entity<DictationModel> {
    let model = cx.new(|cx| DictationModel::new(app.clone(), None, cx));
    cx.set_global(DictationGlobal(model.clone()));
    model
}

/// The app's dictation, where the start made one.
pub(crate) fn dictation(cx: &App) -> Option<Entity<DictationModel>> {
    cx.try_global::<DictationGlobal>()
        .map(|global| global.0.clone())
}

/// What failed, so trying again does the same thing again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Download,
    Record,
}

/// Where a dictation is.
pub(crate) enum Phase {
    Idle,
    /// Asking before the model downloads.
    Confirming,
    /// The model is downloading for this dictation; its progress is the
    /// daemon's status. Until the download the dictation asked for is
    /// `answered`, a status only refreshes that progress.
    Downloading {
        answered: bool,
    },
    /// Waiting for the microphone.
    Starting,
    Recording(Take),
    Transcribing,
    /// It failed: what, what the user can do about it, and what failed.
    Failed {
        trouble: Trouble,
        recovery: Recovery,
        step: Step,
    },
}

impl Stage for Phase {
    const IDLE: Self = Self::Idle;

    fn stops_without_owner(&self) -> bool {
        matches!(
            self,
            Self::Recording(_) | Self::Starting | Self::Confirming | Self::Failed { .. }
        )
    }
}

/// One recording under way.
pub(crate) enum Take {
    /// The microphone, recording.
    Live(Capture),
    /// A recording at a fixed level and time, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    Still { level: f32, elapsed: Duration },
}

impl Take {
    pub(crate) fn level(&self) -> f32 {
        match self {
            Self::Live(capture) => capture.level(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            Self::Still { level, .. } => *level,
        }
    }

    pub(crate) fn elapsed(&self) -> Duration {
        match self {
            Self::Live(capture) => capture.elapsed(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            Self::Still { elapsed, .. } => *elapsed,
        }
    }

    fn reached_limit(&self) -> bool {
        match self {
            Self::Live(capture) => capture.reached_limit(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            Self::Still { .. } => false,
        }
    }

    /// What it heard, mono at 16 kHz.
    fn finish(self) -> Result<Vec<f32>, DictationError> {
        match self {
            Self::Live(capture) => capture.finish(),
            #[cfg(any(test, feature = "ui-snapshots"))]
            Self::Still { .. } => Ok(Vec::new()),
        }
    }
}

/// The words of a finished dictation, for the composer that started it.
#[derive(Debug, Clone)]
pub(crate) struct Dictated {
    pub(crate) owner: EntityId,
    pub(crate) text: String,
}

/// The app's dictation.
pub(crate) struct DictationModel {
    app: Entity<AppState>,
    io: Option<Io>,
    /// The daemon's last word on the speech models.
    status: Option<DictationStatus>,
    /// The model the app's preference names, as last seen.
    speech_model: SpeechModelId,
    /// The model the dictation under way, or the last one, began on.
    model: SpeechModelId,
    /// Where it is, the composer the words go to, and its timer.
    hold: Hold<Phase>,
    /// This machine can't record; the microphone hides.
    unsupported: bool,
    /// Goes up whenever a dictation begins, fails, goes idle or is released.
    /// What waits on a dictation's behalf carries the one it started in, and
    /// does nothing once that is over.
    attempt: u64,
    /// Resolves once the newest request [`DictationModel::ask`] took on is
    /// answered or failed.
    last_request: Option<oneshot::Receiver<()>>,
    polling: Option<Task<()>>,
}

impl EventEmitter<Dictated> for DictationModel {}

impl std::fmt::Debug for DictationModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DictationModel")
            .field("status", &self.status)
            .field("owner", &self.hold.owner)
            .finish_non_exhaustive()
    }
}

impl DictationModel {
    fn new(app: Entity<AppState>, io: Option<Io>, cx: &mut Context<'_, Self>) -> Self {
        cx.observe(&app, |this, app, cx| this.follow_setting(&app, cx))
            .detach();
        let speech_model = app.read(cx).chat().preferences.speech_model;
        let mut model = Self {
            app,
            speech_model,
            model: speech_model,
            attempt: 0,
            last_request: None,
            io,
            status: None,
            hold: Hold::default(),
            unsupported: Dictation::check_support().is_err(),
            polling: None,
        };
        model.refresh(cx);
        model
    }

    /// Follows the app's preferred model: a question or failure about the
    /// old one closes, and the daemon is asked again, which has it unload
    /// that one.
    fn follow_setting(&mut self, app: &Entity<AppState>, cx: &mut Context<'_, Self>) {
        let speech_model = app.read(cx).chat().preferences.speech_model;
        if speech_model == self.speech_model {
            return;
        }
        self.speech_model = speech_model;
        if matches!(self.hold.phase, Phase::Confirming | Phase::Failed { .. }) {
            self.go_idle(cx);
        }
        self.refresh(cx);
        cx.notify();
    }

    /// Puts dictation at `phase` for `owner`, with the daemon's `status`,
    /// for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn stage(
        &mut self,
        phase: Phase,
        owner: Option<EntityId>,
        status: Option<DictationStatus>,
        cx: &mut Context<'_, Self>,
    ) {
        self.hold.phase = phase;
        self.hold.owner = owner;
        self.status = status;
        self.model = self.speech_model;
        self.unsupported = false;
        cx.notify();
    }

    pub(crate) const fn phase(&self) -> &Phase {
        &self.hold.phase
    }

    /// The daemon's last word on the speech models.
    pub(crate) const fn status(&self) -> Option<&DictationStatus> {
        self.status.as_ref()
    }

    /// The model the app's preference names, which a new dictation begins on.
    pub(crate) const fn speech_model(&self) -> SpeechModelId {
        self.speech_model
    }

    /// Whether a dictation is starting, recording or transcribing with
    /// `model`, which must stay on disk until it ends.
    pub(crate) fn is_using(&self, model: SpeechModelId) -> bool {
        self.model == model
            && matches!(
                self.hold.phase,
                Phase::Starting | Phase::Recording(_) | Phase::Transcribing
            )
    }

    /// Whether the microphone hides: this machine can't record, or the
    /// daemon says dictation can't run here.
    pub(crate) fn is_hidden(&self) -> bool {
        self.unsupported
            || self.status.is_some_and(|status| {
                matches!(
                    status.of(self.speech_model).state,
                    SpeechModel::Unavailable { .. }
                )
            })
    }

    /// Whether `owner` started what is going on.
    pub(crate) fn is_owned_by(&self, owner: EntityId) -> bool {
        self.hold.is_owned_by(owner)
    }

    /// Whether `owner`'s microphone button acts: `owner` started what is
    /// going on, nothing is, or the composer that started it is gone.
    pub(crate) fn answers_to(&self, owner: EntityId) -> bool {
        self.hold.owner.is_none()
            || self.is_owned_by(owner)
            || matches!(self.hold.phase, Phase::Idle | Phase::Failed { .. })
    }

    /// Whether `owner` is recording, which Enter finishes.
    pub(crate) fn is_recording_for(&self, owner: EntityId) -> bool {
        self.is_owned_by(owner) && matches!(self.hold.phase, Phase::Recording(_))
    }

    /// Whether `owner` has the microphone starting or recording, which
    /// Escape stops.
    pub(crate) fn is_listening_for(&self, owner: EntityId) -> bool {
        self.is_owned_by(owner) && matches!(self.hold.phase, Phase::Starting | Phase::Recording(_))
    }

    /// Where the dictation's model is, once the daemon has said.
    fn model_state(&self) -> Option<SpeechModel> {
        self.status.map(|status| status.of(self.model).state)
    }

    /// The bytes on disk and the size of the dictation's model, from the
    /// daemon's status.
    pub(crate) fn progress(&self) -> (u64, u64) {
        self.status.map_or((0, 0), |status| {
            let model = status.of(self.model);
            match model.state {
                SpeechModel::Downloading { downloaded }
                | SpeechModel::Partial { downloaded }
                | SpeechModel::Failed { downloaded, .. } => (downloaded, model.size),
                SpeechModel::Ready => (model.size, model.size),
                SpeechModel::Missing | SpeechModel::Unavailable { .. } => (0, model.size),
            }
        })
    }

    /// `owner`'s microphone button: starts a dictation, finishes the
    /// recording under way, or stops the microphone starting. A download
    /// whose composer closed becomes `owner`'s; a transcription whose
    /// composer closed is nobody's, so its words aren't adopted. Does
    /// nothing while another composer's dictation is going on.
    pub(crate) fn toggle(&mut self, owner: EntityId, cx: &mut Context<'_, Self>) {
        if !self.answers_to(owner) {
            return;
        }
        match self.hold.phase {
            Phase::Idle | Phase::Failed { .. } => {
                self.hold.owner = Some(owner);
                self.begin(cx);
            }
            Phase::Recording(_) => self.finish(cx),
            Phase::Confirming | Phase::Starting => self.go_idle(cx),
            Phase::Downloading { .. } => {
                if self.hold.owner.is_none() {
                    self.hold.owner = Some(owner);
                    cx.notify();
                }
            }
            // The words belong to the composer that closed; nobody adopts them.
            Phase::Transcribing => {}
        }
    }

    /// `owner` is gone: its composer closed. What it started stops; a
    /// download or a transcription goes on, and keeps its attempt so its
    /// answer still arrives, but the microphone doesn't start when the
    /// download ends unless another composer takes it over.
    pub(crate) fn release(&mut self, owner: EntityId, cx: &mut Context<'_, Self>) {
        if self.hold.release(owner) {
            self.attempt += u64::from(matches!(self.hold.phase, Phase::Idle));
            cx.notify();
        }
    }

    /// Begins a dictation on the preferred model: records once it is on
    /// disk, and asks to download it first.
    fn begin(&mut self, cx: &mut Context<'_, Self>) {
        self.attempt += 1;
        self.model = self.app.read(cx).chat().preferences.speech_model;
        match self.model_state() {
            Some(SpeechModel::Ready) => self.start_recording(cx),
            Some(SpeechModel::Downloading { .. }) => {
                self.hold.phase = Phase::Downloading { answered: true };
                self.watch(cx);
                cx.notify();
            }
            Some(SpeechModel::Unavailable { why }) => {
                self.fail(Trouble::Daemon(why), Step::Record, cx);
            }
            Some(
                SpeechModel::Missing | SpeechModel::Partial { .. } | SpeechModel::Failed { .. },
            ) => {
                self.hold.phase = Phase::Confirming;
                cx.notify();
            }
            // The daemon hasn't said yet: ask it, then begin.
            None => {
                let attempt = self.attempt;
                self.ask(
                    |client| async move { client.dictation_status().await },
                    move |this, _, cx| match this.status {
                        _ if attempt != this.attempt => {}
                        Some(_) => this.begin(cx),
                        None => this.fail(Trouble::Unreachable, Step::Record, cx),
                    },
                    cx,
                );
            }
        }
    }

    /// The user agreed, in the composer, to download the dictation's model,
    /// which the dictation then waits on.
    pub(crate) fn download(&mut self, cx: &mut Context<'_, Self>) {
        self.await_download(false, cx);
    }

    /// Downloads `model`, from Settings.
    pub(crate) fn download_model(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.download_speech_model(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Has the dictation wait for its model's download, and asks the daemon
    /// for it, deleting the model first when `replace` is set. Once that is
    /// answered a status moves the dictation, the last one first; a failed
    /// request says so, unless the model downloads anyway.
    fn await_download(&mut self, replace: bool, cx: &mut Context<'_, Self>) {
        let (model, attempt) = (self.model, self.attempt);
        self.hold.phase = Phase::Downloading { answered: false };
        cx.notify();
        self.ask(
            move |client| async move {
                if replace {
                    client.remove_speech_model(model).await?;
                }
                client.download_speech_model(model).await
            },
            move |this, ok, cx| {
                if attempt != this.attempt
                    || !matches!(this.hold.phase, Phase::Downloading { answered: false })
                {
                    return;
                }
                this.hold.phase = Phase::Downloading { answered: true };
                let downloads = matches!(this.model_state(), Some(SpeechModel::Downloading { .. }));
                match this.status {
                    Some(status) if ok || downloads => this.received(status, cx),
                    _ => this.fail(Trouble::Unreachable, Step::Download, cx),
                }
            },
            cx,
        );
    }

    /// Stops the download of the dictation's model, from the composer.
    pub(crate) fn cancel_download(&mut self, cx: &mut Context<'_, Self>) {
        if matches!(self.hold.phase, Phase::Downloading { .. }) {
            self.go_idle(cx);
        }
        self.cancel_model(self.model, cx);
    }

    /// Stops `model`'s download; what arrived is kept for the next one.
    pub(crate) fn cancel_model(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.cancel_speech_model_download(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Deletes `model`, from Settings.
    pub(crate) fn remove(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        self.ask(
            move |client| async move { client.remove_speech_model(model).await },
            |_, _, _| {},
            cx,
        );
    }

    /// Asks the daemon where the models are, as Settings opens.
    pub(crate) fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.ask(
            |client| async move { client.dictation_status().await },
            |_, _, _| {},
            cx,
        );
    }

    /// Runs `request` on the daemon once the request before it is answered or
    /// failed, so the daemon sees them, and the app takes the answers, in the
    /// order they were asked. Keeps the status it answers, runs `then` with
    /// whether it succeeded and follows any download; with no daemon to ask,
    /// runs `then` at once.
    fn ask<F>(
        &mut self,
        request: impl FnOnce(Client) -> F + 'static,
        then: impl FnOnce(&mut Self, bool, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) where
        F: Future<Output = Result<DictationStatus, ClientError>> + Send + 'static,
    {
        let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), self.io.clone())
        else {
            then(self, false, cx);
            return;
        };
        let before = self.last_request.take();
        let (turn, next) = oneshot::channel();
        self.last_request = Some(next);
        cx.spawn(async move |this, cx| {
            if let Some(before) = before {
                // A dropped sender is how the one before says it is done.
                let _done = before.await;
            }
            let answered = io.run(request(client)).await;
            let _gone = this.update(cx, |this, cx| {
                let ok = matches!(answered, Some(Ok(_)));
                match answered {
                    Some(Ok(status)) => this.received(status, cx),
                    Some(Err(error)) => tracing::warn!(%error, "dictation's request failed"),
                    None => {}
                }
                then(this, ok, cx);
                this.watch(cx);
            });
            drop(turn);
        })
        .detach();
    }

    /// Takes the daemon's `status`, and moves on a dictation waiting on its
    /// model's download.
    fn received(&mut self, status: DictationStatus, cx: &mut Context<'_, Self>) {
        let changed = self.status != Some(status);
        self.status = Some(status);
        if matches!(self.hold.phase, Phase::Downloading { answered: true }) {
            match status.of(self.model).state {
                SpeechModel::Ready if self.hold.owner.is_some() => self.start_recording(cx),
                SpeechModel::Downloading { .. } => {}
                SpeechModel::Failed { problem, .. } => {
                    self.fail(Trouble::Daemon(problem), Step::Download, cx);
                }
                _ => self.go_idle(cx),
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Asks the daemon again every [`POLL`] while a model downloads, so
    /// the composer and Settings follow it.
    fn watch(&mut self, cx: &mut Context<'_, Self>) {
        let downloading = |status: &DictationStatus| {
            status
                .models
                .iter()
                .any(|model| matches!(model.state, SpeechModel::Downloading { .. }))
        };
        if !self.status.as_ref().is_some_and(downloading) {
            self.polling = None;
            return;
        }
        if self.polling.is_some() {
            return;
        }
        self.polling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(POLL).await;
            let _gone = this.update(cx, |this, cx| {
                this.polling = None;
                this.refresh(cx);
            });
        }));
    }

    /// Starts a new recording, named `Ensemblr`: enters the starting phase,
    /// redraws through `cx` and opens the microphone off the UI thread.
    /// `started` takes what it answers.
    fn start_recording(&mut self, cx: &mut Context<'_, Self>) {
        let attempt = self.attempt;
        self.hold.phase = Phase::Starting;
        cx.notify();
        let started = cx.background_spawn(async move { Capture::start("Ensemblr") });
        cx.spawn(async move |this, cx| {
            let started = started.await;
            let _gone = this.update(cx, |this, cx| this.started(attempt, started, cx));
        })
        .detach();
    }

    /// The microphone answered for the dictation in `attempt`. One over by
    /// now drops its capture, which stops the microphone.
    fn started(
        &mut self,
        attempt: u64,
        started: Result<Capture, DictationError>,
        cx: &mut Context<'_, Self>,
    ) {
        if attempt != self.attempt {
            return;
        }
        match started {
            Ok(capture) => {
                self.hold.phase = Phase::Recording(Take::Live(capture));
                self.prepare(cx);
                self.tick(cx);
                cx.notify();
            }
            Err(error) => self.fail(Trouble::of_capture(&error), Step::Record, cx),
        }
    }

    /// Has the daemon load the dictation's model while the user speaks.
    fn prepare(&self, cx: &Context<'_, Self>) {
        let model = self.model;
        if let (Some(client), Some(io)) = (self.app.read(cx).client().cloned(), &self.io) {
            drop(io.run(async move { client.prepare_dictation(model).await }));
        }
    }

    /// Stops recording and has the daemon transcribe what was said.
    fn finish(&mut self, cx: &mut Context<'_, Self>) {
        if !matches!(self.hold.phase, Phase::Recording(_)) {
            return;
        }
        let Phase::Recording(take) = std::mem::replace(&mut self.hold.phase, Phase::Transcribing)
        else {
            return;
        };
        self.hold.ticking = None;
        cx.notify();
        let client = self.app.read(cx).client().cloned();
        let io = self.io.clone();
        let (model, attempt) = (self.model, self.attempt);
        let recorded = cx.background_spawn(async move { take.finish() });
        cx.spawn(async move |this, cx| {
            let transcribed = match recorded.await {
                Ok(audio) => Ok(match (client, io) {
                    (Some(client), Some(io)) => {
                        io.run(async move { client.transcribe(model, &audio).await })
                            .await
                    }
                    _ => None,
                }),
                Err(error) => Err(Trouble::of_capture(&error)),
            };
            let _gone = this.update(cx, |this, cx| match transcribed {
                _ if attempt != this.attempt => {}
                Ok(transcribed) => this.transcribed(transcribed, cx),
                Err(trouble) => this.fail(trouble, Step::Record, cx),
            });
        })
        .detach();
    }

    /// The words are ready: they go to the composer that asked for them,
    /// if it is still there.
    fn transcribed(
        &mut self,
        transcribed: Option<Result<String, ClientError>>,
        cx: &mut Context<'_, Self>,
    ) {
        match transcribed {
            Some(Ok(text)) => {
                if let Some(owner) = self.hold.owner {
                    cx.emit(Dictated { owner, text });
                }
                self.go_idle(cx);
            }
            Some(Err(error)) => self.fail(Trouble::of_client(&error), Step::Record, cx),
            None => self.fail(Trouble::Unreachable, Step::Record, cx),
        }
    }

    /// Throws `owner`'s recording away, stops its microphone starting, or
    /// closes its question or failure. Does nothing to another composer's.
    pub(crate) fn cancel(&mut self, owner: EntityId, cx: &mut Context<'_, Self>) {
        if !self.is_owned_by(owner) {
            return;
        }
        match self.hold.phase {
            Phase::Recording(_) | Phase::Starting | Phase::Confirming | Phase::Failed { .. } => {
                self.go_idle(cx);
            }
            Phase::Downloading { .. } => self.cancel_download(cx),
            Phase::Idle | Phase::Transcribing => {}
        }
    }

    /// Does again what failed: downloads again, replacing an unreadable
    /// model, or records again. A download is of the model that failed,
    /// whatever is selected since; a new recording is a new dictation.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        let Phase::Failed { recovery, step, .. } = self.hold.phase else {
            return;
        };
        match (recovery, step) {
            (Recovery::Redownload, _) => self.await_download(true, cx),
            (_, Step::Download) => self.download(cx),
            (_, Step::Record) => self.begin(cx),
        }
    }

    /// The dictation failed on `trouble` while doing `step`: shows what the
    /// user can do about it.
    fn fail(&mut self, trouble: Trouble, step: Step, cx: &mut Context<'_, Self>) {
        self.attempt += 1;
        self.hold.ticking = None;
        let recovery = recovery(trouble);
        self.hold.phase = match recovery {
            Recovery::Hide => {
                tracing::info!(?trouble, "dictation is off");
                self.unsupported = true;
                Phase::Idle
            }
            Recovery::Download => Phase::Confirming,
            Recovery::Redownload | Recovery::Retry | Recovery::Notice => Phase::Failed {
                trouble,
                recovery,
                step,
            },
        };
        // With the composer that asked gone, there is no one to ask.
        if self.hold.owner.is_none() && matches!(self.hold.phase, Phase::Confirming) {
            self.hold.phase = Phase::Idle;
        }
        cx.notify();
    }

    /// Ends what is going on.
    fn go_idle(&mut self, cx: &mut Context<'_, Self>) {
        self.attempt += 1;
        self.hold.go_idle();
        cx.notify();
    }

    /// Reads the recording again every [`TICK`] while one runs, so the
    /// view follows it, and finishes one that reached its limit.
    fn tick(&mut self, cx: &Context<'_, Self>) {
        self.hold.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |this, cx| match &this.hold.phase {
                    Phase::Recording(take) if take.reached_limit() => {
                        this.finish(cx);
                        false
                    }
                    Phase::Recording(_) => {
                        cx.notify();
                        true
                    }
                    _ => false,
                });
                if !matches!(going, Ok(true)) {
                    break;
                }
            }
        }));
    }
}

#[cfg(test)]
mod tests;
