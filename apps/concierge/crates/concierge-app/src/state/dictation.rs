//! [`DictationModel`]: the composer's dictation, one for the whole app
//! (ADR 0027).
//!
//! It owns the speech model the user picked, which stays loaded once used,
//! and walks one dictation at a time through asking to download the model, downloading
//! it, recording and transcribing. Every blocking call runs on GPUI's
//! background executor. The composer that started a dictation gets its
//! words through [`Dictated`], and only it can finish or cancel it; when it
//! goes, [`DictationModel::release`] stops what it started. A model picked
//! while a dictation runs is used from the next one on.

mod choice;

use std::fs::File;
use std::io;
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ensemblr_base::SpeechModelId;
use ensemblr_dictation::{Dictation, DictationError, ModelState, Recording, partial_path};
#[cfg(any(test, feature = "ui-snapshots"))]
use ensemblr_ui::dictation::Voice;
use ensemblr_ui::dictation::{Hold, Stage};
use gpui::{App, AppContext as _, Context, Entity, EntityId, EventEmitter, Global};

use crate::model::dictation::{Recovery, recovery};
use choice::ChoiceFile;

/// How often a recording's level and time, or a download's progress, are
/// read again.
const TICK: Duration = Duration::from_millis(50);

/// The app's one dictation, when this machine can dictate.
struct DictationGlobal(Entity<DictationModel>);

impl Global for DictationGlobal {}

/// Sets dictation up for the app with the model the user picked, unless this
/// machine can't dictate, in which case the composer shows no microphone.
/// `cx` holds it.
pub(crate) fn start(cx: &mut App) {
    // On macOS Concierge leaves dictation to the system's own, in every
    // text field (ADR 0063), though the crate records there for Ensemblr.
    if cfg!(target_os = "macos") {
        return;
    }
    let file = ChoiceFile::from_env();
    if file.is_none() {
        tracing::warn!("neither XDG_CONFIG_HOME nor HOME is set; the speech model won't be kept");
    }
    let chosen = file.as_ref().map(ChoiceFile::load).unwrap_or_default();
    let dictation = Dictation::check_support().and_then(|()| Dictation::from_env(chosen));
    match dictation {
        Ok(dictation) => {
            let model = cx.new(|_| DictationModel::new(dictation, file));
            cx.set_global(DictationGlobal(model));
        }
        Err(error) => tracing::info!(%error, "dictation is off"),
    }
}

/// Sets up dictation with the default model in `directory` and a choice that
/// isn't saved, for the tests and snapshots. `cx` holds it; returns it.
#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) fn install(directory: &Path, cx: &mut App) -> Entity<DictationModel> {
    let dictation = Dictation::new(directory, SpeechModelId::default());
    let model = cx.new(|_| DictationModel::new(dictation, None));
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
    /// The model the dictation under way, or the last one, uses.
    dictation: Arc<Dictation>,
    /// The model the user picked, which the next dictation uses.
    chosen: SpeechModelId,
    /// Where the pick is kept, and how many picks were made.
    file: Option<ChoiceFile>,
    changes: u64,
    /// Where it is, the composer the words go to, and its timer.
    hold: Hold<Phase>,
    /// Dictation turned out not to work here; the microphone hides.
    hidden: bool,
    /// Counts the times the microphone was asked to start, so a start
    /// cancelled or released before the microphone answered is dropped.
    starts: u64,
    /// What the snapshots draw in place of the phase.
    #[cfg(any(test, feature = "ui-snapshots"))]
    previewed: Option<Voice>,
}

impl EventEmitter<Dictated> for DictationModel {}

impl DictationModel {
    /// Returns the whole size in bytes of the model in use.
    pub(crate) fn size(&self) -> u64 {
        self.dictation.model().size
    }

    /// Returns idle dictation with `dictation`'s model picked, keeping later
    /// picks in `file`.
    fn new(dictation: Dictation, file: Option<ChoiceFile>) -> Self {
        Self {
            chosen: dictation.model().id,
            dictation: Arc::new(dictation),
            file,
            changes: 0,
            hold: Hold::default(),
            hidden: false,
            starts: 0,
            #[cfg(any(test, feature = "ui-snapshots"))]
            previewed: None,
        }
    }

    /// Returns the model the user picked.
    pub(crate) const fn choice(&self) -> SpeechModelId {
        self.chosen
    }

    /// Picks `model` and saves the pick. A recording, download or
    /// transcription under way finishes on its own model; a question or
    /// failure about the old model closes. `cx` redraws the views.
    pub(crate) fn pick(&mut self, model: SpeechModelId, cx: &mut Context<'_, Self>) {
        if self.chosen == model {
            return;
        }
        self.chosen = model;
        self.changes += 1;
        if let Some(file) = &self.file
            && let Err(error) = file.save(self.changes, model)
        {
            tracing::warn!(%error, "can't keep the speech model choice");
        }
        if matches!(self.hold.phase, Phase::Confirming | Phase::Failed { .. }) {
            self.hold.go_idle();
        }
        self.adopt();
        cx.notify();
    }

    /// Changes to the picked model while idle, which drops the old one and
    /// with it the memory it holds.
    fn adopt(&mut self) {
        if !matches!(self.hold.phase, Phase::Idle) || self.dictation.model().id == self.chosen {
            return;
        }
        if let Some(directory) = self.dictation.model_path().parent() {
            self.dictation = Arc::new(Dictation::new(directory, self.chosen));
        }
    }

    /// Asks before the picked model downloads. `cx` redraws the views.
    fn confirm(&mut self, cx: &mut Context<'_, Self>) {
        self.hold.phase = Phase::Idle;
        self.adopt();
        self.hold.phase = Phase::Confirming;
        cx.notify();
    }

    /// Puts dictation at `phase` for `owner`, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn stage(&mut self, phase: Phase, owner: EntityId, cx: &mut Context<'_, Self>) {
        self.hold.phase = phase;
        self.hold.owner = Some(owner);
        cx.notify();
    }

    /// Draws the composer that owns the dictation as `voice`, for the
    /// snapshots: a recording needs a microphone. `cx` redraws.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn preview(&mut self, voice: Voice, cx: &mut Context<'_, Self>) {
        self.previewed = Some(voice);
        cx.notify();
    }

    /// The voice the snapshots set, if any.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn previewed(&self) -> Option<&Voice> {
        self.previewed.as_ref()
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
            self.adopt();
            cx.notify();
        }
    }

    /// Starts a dictation on the picked model: records once it is on disk,
    /// and asks to download it first. `cx` runs the work.
    fn begin(&mut self, cx: &mut Context<'_, Self>) {
        self.hold.phase = Phase::Idle;
        self.adopt();
        match self.dictation.model_state() {
            ModelState::Ready => self.start_recording(cx),
            ModelState::Missing | ModelState::Partial { .. } => self.confirm(cx),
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
    ///
    /// The cancel flag is read here again: after the last chunk nothing asks
    /// for it while the file is hashed and loaded, so a cancel in that time
    /// still ends in `Ok`.
    fn downloaded(&mut self, downloaded: Result<(), DictationError>, cx: &mut Context<'_, Self>) {
        if let Phase::Downloading { progress, .. } = &self.hold.phase
            && progress.cancelled.load(Ordering::Relaxed)
        {
            self.go_idle(cx);
            return;
        }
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

    /// Does again what failed: downloads again, or records again. An
    /// unreadable model is replaced even after another one was picked; every
    /// other retry then starts over on the picked one. A replacement shows its
    /// download at once, so a second press finds no failure to retry while
    /// the old model is removed. `cx` runs the work.
    pub(crate) fn retry(&mut self, cx: &mut Context<'_, Self>) {
        let Phase::Failed { recovery, step, .. } = self.hold.phase else {
            return;
        };
        if recovery != Recovery::Redownload && self.chosen != self.dictation.model().id {
            self.begin(cx);
            return;
        }
        match (recovery, step) {
            (Recovery::Redownload, _) => {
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

    /// Ends `step` with `error`, as [`recovery`] says. `cx` redraws the
    /// views.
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
            Recovery::Download => self.confirm(cx),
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
        self.adopt();
        cx.notify();
    }

    /// Ends what was going on and takes the picked model. `cx` redraws the
    /// views.
    fn go_idle(&mut self, cx: &mut Context<'_, Self>) {
        self.hold.go_idle();
        self.adopt();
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
                        self.confirm(cx);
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
