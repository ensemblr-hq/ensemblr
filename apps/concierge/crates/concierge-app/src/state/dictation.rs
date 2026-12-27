//! [`DictationModel`]: the composer's dictation, one for the whole app
//! (ADR 0027).
//!
//! It owns the speech model, which stays loaded once used, and walks one
//! dictation at a time through asking to download the model, downloading
//! it, recording and transcribing. Every blocking call runs on GPUI's
//! background executor. The composer that started a dictation gets its
//! words through [`Dictated`], and only it can finish or cancel it; when it
//! goes, [`DictationModel::release`] stops what it started.

use std::fs::File;
use std::io;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ensemblr_dictation::{Dictation, DictationError, ModelState, Recording, partial_path};
use ensemblr_ui::dictation::{Hold, Stage};
use gpui::{App, AppContext as _, Context, Entity, EntityId, EventEmitter, Global};

use crate::model::dictation::{Recovery, recovery};

/// How often a recording's level and time, or a download's progress, are
/// read again.
const TICK: Duration = Duration::from_millis(50);

/// The app's one dictation, when this machine can dictate.
struct DictationGlobal(Entity<DictationModel>);

impl Global for DictationGlobal {}

/// Sets dictation up for the app, unless this machine can't dictate, in
/// which case the composer shows no microphone.
pub(crate) fn start(cx: &mut App) {
    // On macOS Concierge leaves dictation to the system's own, in every
    // text field (ADR 0063), though the crate records there for Ensemblr.
    if cfg!(target_os = "macos") {
        return;
    }
    let dictation = Dictation::check_support().and_then(|()| Dictation::from_env());
    match dictation {
        Ok(dictation) => {
            let model = cx.new(|_| DictationModel::new(dictation));
            cx.set_global(DictationGlobal(model));
        }
        Err(error) => tracing::info!(%error, "dictation is off"),
    }
}

/// Sets up dictation with its model in `directory`, for the snapshots.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn install(directory: &Path, cx: &mut App) -> Entity<DictationModel> {
    let model = cx.new(|_| DictationModel::new(Dictation::new(directory)));
    cx.set_global(DictationGlobal(model.clone()));
    model
}

/// The app's dictation, if this machine can dictate.
pub(crate) fn dictation(cx: &App) -> Option<Entity<DictationModel>> {
    cx.try_global::<DictationGlobal>()
        .map(|global| global.0.clone())
}

/// A download's progress, shared with the thread doing it.
#[derive(Debug, Default)]
pub(crate) struct Progress {
    downloaded: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    /// The bytes on disk, and the model's whole size.
    pub(crate) fn get(&self) -> (u64, u64) {
        (
            self.downloaded.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }

    pub(crate) fn set(&self, downloaded: u64, total: u64) {
        self.downloaded.store(downloaded, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
    }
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
    /// The model is downloading. `ours` is false while another download,
    /// in this app or another, is at it.
    Downloading {
        progress: Arc<Progress>,
        ours: bool,
    },
    /// Waiting for the microphone.
    Starting,
    Recording(Recording),
    Transcribing,
    /// It failed: the message to show and what the user can do about it.
    Failed {
        message: String,
        recovery: Recovery,
        step: Step,
    },
}

impl Stage for Phase {
    const IDLE: Self = Self::Idle;

    fn stops_without_owner(&self) -> bool {
        matches!(
            self,
            Self::Recording(_)
                | Self::Starting
                | Self::Confirming
                | Self::Failed { .. }
                | Self::Downloading { ours: false, .. }
        )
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
    dictation: Arc<Dictation>,
    /// Where it is, the composer the words go to, and its timer.
    hold: Hold<Phase>,
    /// Dictation turned out not to work here; the microphone hides.
    hidden: bool,
    /// Counts the times the microphone was asked to start, so a start
    /// cancelled or released before the microphone answered is dropped.
    starts: u64,
}

impl EventEmitter<Dictated> for DictationModel {}

impl DictationModel {
    fn new(dictation: Dictation) -> Self {
        Self {
            dictation: Arc::new(dictation),
            hold: Hold::default(),
            hidden: false,
            starts: 0,
        }
    }

    /// Puts dictation at `phase` for `owner`, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn stage(&mut self, phase: Phase, owner: EntityId, cx: &mut Context<'_, Self>) {
        self.hold.phase = phase;
        self.hold.owner = Some(owner);
        cx.notify();
    }

    pub(crate) const fn phase(&self) -> &Phase {
        &self.hold.phase
    }

    pub(crate) const fn is_hidden(&self) -> bool {
        self.hidden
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

    /// `owner`'s microphone button: starts a dictation, finishes the
    /// recording under way, or stops the microphone starting. A download
    /// or transcription whose composer closed becomes `owner`'s: its
    /// progress shows there, and the words or the recording go to it. Does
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
            Phase::Downloading { .. } | Phase::Transcribing => {
                if self.hold.owner.is_none() {
                    self.hold.owner = Some(owner);
                    cx.notify();
                }
            }
        }
    }

    /// `owner` is gone: its composer closed, say because the user switched
    /// Task. What it started stops; a download of ours goes on, but the
    /// microphone doesn't start when it ends unless another composer
    /// takes the download over.
    pub(crate) fn release(&mut self, owner: EntityId, cx: &mut Context<'_, Self>) {
        if self.hold.release(owner) {
            cx.notify();
        }
    }

    /// Records, once the model is on disk; asks to download it first.
    fn begin(&mut self, cx: &mut Context<'_, Self>) {
        match self.dictation.model_state() {
            ModelState::Ready => self.start_recording(cx),
            ModelState::Missing | ModelState::Partial { .. } => {
                self.hold.phase = Phase::Confirming;
                cx.notify();
            }
        }
    }

    /// The user agreed to download the model.
    pub(crate) fn download(&mut self, cx: &mut Context<'_, Self>) {
        let progress = self.downloading(cx);
        self.fetch(progress, cx);
    }

    /// Shows a download of ours starting, from what an earlier one left.
    fn downloading(&mut self, cx: &mut Context<'_, Self>) -> Arc<Progress> {
        let progress = Arc::new(Progress::default());
        if let ModelState::Partial { downloaded, total } = self.dictation.model_state() {
            progress.set(downloaded, total);
        }
        self.hold.phase = Phase::Downloading {
            progress: Arc::clone(&progress),
            ours: true,
        };
        self.tick(cx);
        cx.notify();
        progress
    }

    /// Downloads the model and loads it, unless the user cancelled the
    /// download before it began.
    fn fetch(&mut self, progress: Arc<Progress>, cx: &mut Context<'_, Self>) {
        if progress.cancelled.load(Ordering::Relaxed) {
            self.go_idle(cx);
            return;
        }
        let dictation = Arc::clone(&self.dictation);
        let downloaded = cx.background_spawn(async move {
            dictation.download_model(|downloaded, total| {
                progress.set(downloaded, total);
                if progress.cancelled.load(Ordering::Relaxed) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })?;
            dictation.load_model()
        });
        cx.spawn(async move |this, cx| {
            let downloaded = downloaded.await;
            let _gone = this.update(cx, |this, cx| this.downloaded(downloaded, cx));
        })
        .detach();
    }

    /// The model is in place, or the download failed. The microphone
    /// starts only while the composer that asked for it is still there.
    fn downloaded(&mut self, downloaded: Result<(), DictationError>, cx: &mut Context<'_, Self>) {
        match downloaded {
            Ok(()) if self.hold.owner.is_some() => self.start_recording(cx),
            Ok(()) => self.go_idle(cx),
            Err(error) => self.fail(&error, Step::Download, cx),
        }
    }

    /// Stops the download; what arrived is kept for the next one.
    pub(crate) fn cancel_download(&mut self, cx: &mut Context<'_, Self>) {
        if let Phase::Downloading { progress, ours } = &self.hold.phase {
            progress.cancelled.store(true, Ordering::Relaxed);
            if !*ours {
                self.go_idle(cx);
            }
        }
    }

    /// Starts a new recording, named `Concierge`: enters the starting phase,
    /// redraws through `cx` and opens the microphone off the UI thread.
    /// `started` takes what it answers.
    fn start_recording(&mut self, cx: &mut Context<'_, Self>) {
        self.starts += 1;
        let start = self.starts;
        self.hold.phase = Phase::Starting;
        cx.notify();
        let dictation = Arc::clone(&self.dictation);
        let started = cx.background_spawn(async move { dictation.start("Concierge") });
        cx.spawn(async move |this, cx| {
            let started = started.await;
            let _gone = this.update(cx, |this, cx| this.started(start, started, cx));
        })
        .detach();
    }

    /// The microphone answered start `start`. A start cancelled or
    /// released since drops its recording, which stops the microphone.
    fn started(
        &mut self,
        start: u64,
        started: Result<Recording, DictationError>,
        cx: &mut Context<'_, Self>,
    ) {
        if start != self.starts || !matches!(self.hold.phase, Phase::Starting) {
            return;
        }
        match started {
            Ok(recording) => {
                self.hold.phase = Phase::Recording(recording);
                self.warm_up(cx);
                self.tick(cx);
                cx.notify();
            }
            Err(error) => self.fail(&error, Step::Record, cx),
        }
    }

    /// Loads the model while the user speaks, so transcribing starts at
    /// once. A failure shows when the recording is transcribed.
    fn warm_up(&self, cx: &Context<'_, Self>) {
        let dictation = Arc::clone(&self.dictation);
        cx.background_spawn(async move {
            if let Err(error) = dictation.load_model() {
                tracing::debug!(%error, "couldn't load the speech model ahead");
            }
        })
        .detach();
    }

    /// Stops recording and transcribes what was said.
    fn finish(&mut self, cx: &mut Context<'_, Self>) {
        if !matches!(self.hold.phase, Phase::Recording(_)) {
            return;
        }
        let Phase::Recording(recording) =
            std::mem::replace(&mut self.hold.phase, Phase::Transcribing)
        else {
            return;
        };
        self.hold.ticking = None;
        cx.notify();
        let transcribed = cx.background_spawn(async move { recording.finish() });
        cx.spawn(async move |this, cx| {
            let transcribed = transcribed.await;
            let _gone = this.update(cx, |this, cx| this.transcribed(transcribed, cx));
        })
        .detach();
    }

    /// The words are ready: they go to the composer that asked for them,
    /// if it is still there.
    fn transcribed(
        &mut self,
        transcribed: Result<String, DictationError>,
        cx: &mut Context<'_, Self>,
    ) {
        match transcribed {
            Ok(text) => {
                if let Some(owner) = self.hold.owner {
                    cx.emit(Dictated { owner, text });
                }
                self.go_idle(cx);
            }
            Err(error) => self.fail(&error, Step::Record, cx),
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
    /// model, or records again.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        let Phase::Failed { recovery, step, .. } = self.hold.phase else {
            return;
        };
        match (recovery, step) {
            (Recovery::Redownload, _) => {
                // The download shows at once, so a second press finds no
                // failure to retry while the old model is removed.
                let progress = self.downloading(cx);
                let model = self.dictation.model_path().to_path_buf();
                let removed = cx.background_spawn(async move { std::fs::remove_file(model) });
                cx.spawn(async move |this, cx| {
                    if let Err(error) = removed.await {
                        tracing::warn!(%error, "couldn't remove the unreadable speech model");
                    }
                    let _gone = this.update(cx, |this, cx| this.fetch(progress, cx));
                })
                .detach();
            }
            (_, Step::Download) => self.download(cx),
            (_, Step::Record) => self.begin(cx),
        }
    }

    fn fail(&mut self, error: &DictationError, step: Step, cx: &mut Context<'_, Self>) {
        self.hold.ticking = None;
        let recovery = recovery(error);
        match recovery {
            Recovery::Hide => {
                tracing::info!(%error, "dictation is off");
                self.hidden = true;
                self.hold.phase = Phase::Idle;
            }
            Recovery::Quiet => self.hold.phase = Phase::Idle,
            Recovery::Download => self.hold.phase = Phase::Confirming,
            Recovery::Wait => {
                self.hold.phase = Phase::Downloading {
                    progress: Arc::new(Progress::default()),
                    ours: false,
                };
                self.tick(cx);
            }
            Recovery::Redownload | Recovery::Retry | Recovery::Notice => {
                self.hold.phase = Phase::Failed {
                    message: error.to_string(),
                    recovery,
                    step,
                };
            }
        }
        // With the composer that asked gone, there is no one to ask or to
        // wait for.
        if self.hold.owner.is_none()
            && matches!(
                self.hold.phase,
                Phase::Confirming | Phase::Downloading { ours: false, .. }
            )
        {
            self.hold.phase = Phase::Idle;
            self.hold.ticking = None;
        }
        cx.notify();
    }

    fn go_idle(&mut self, cx: &mut Context<'_, Self>) {
        self.hold.go_idle();
        cx.notify();
    }

    /// Reads the recording or the download again every [`TICK`] while one
    /// runs, so the view follows them.
    fn tick(&mut self, cx: &Context<'_, Self>) {
        self.hold.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, Self::on_tick);
                if !matches!(going, Ok(true)) {
                    break;
                }
            }
        }));
    }

    /// One tick: finishes a recording that reached its limit, and starts
    /// recording once another download put the model in place.
    ///
    /// Whether that download was given up is asked before the model is
    /// looked at: one that finishes in between renames its partial file away,
    /// and the model then reads as there.
    fn on_tick(&mut self, cx: &mut Context<'_, Self>) -> bool {
        match &self.hold.phase {
            Phase::Recording(recording) if recording.reached_limit() => {
                self.finish(cx);
                false
            }
            Phase::Downloading {
                progress,
                ours: false,
            } => {
                let abandoned = download_abandoned(self.dictation.model_path());
                match self.dictation.model_state() {
                    ModelState::Ready => {
                        self.downloaded(Ok(()), cx);
                        false
                    }
                    left if abandoned => {
                        tracing::info!(?left, "another download ended without the model");
                        self.hold.phase = Phase::Confirming;
                        cx.notify();
                        false
                    }
                    ModelState::Partial { downloaded, total } => {
                        progress.set(downloaded, total);
                        cx.notify();
                        true
                    }
                    ModelState::Missing => true,
                }
            }
            Phase::Recording(_) | Phase::Downloading { .. } => {
                cx.notify();
                true
            }
            Phase::Idle
            | Phase::Confirming
            | Phase::Starting
            | Phase::Transcribing
            | Phase::Failed { .. } => false,
        }
    }
}

/// Returns whether no download is writing the model at `model` any more: its
/// partial file is gone or nothing holds its lock.
fn download_abandoned(model: &Path) -> bool {
    match File::open(partial_path(model)) {
        Ok(partial) => partial.try_lock_shared().is_ok(),
        Err(error) => error.kind() == io::ErrorKind::NotFound,
    }
}

#[cfg(test)]
mod tests;
