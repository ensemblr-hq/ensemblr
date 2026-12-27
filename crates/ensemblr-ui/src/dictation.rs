//! Dictation in a composer, the same in both apps (ADR 0027, 0142): the
//! microphone button, which pulses with the input level while it records,
//! and the status line above the composer's buttons that asks before the
//! speech model downloads, shows its progress, the time recorded, and what
//! went wrong.
//!
//! Each app keeps its own dictation's state and hands it here as a
//! [`Voice`], with what each button does as [`Actions`]; nothing here
//! knows who records or who transcribes.

mod hold;

use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Div, Entity, EntityId, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::progress::Progress;
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::parts::Dense as _;
use ensemblr_base::SpeechModelId;
use ensemblr_lang::Msg;

use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;
use crate::words::{msg, tr, tr_with};

pub use hold::{Hold, Stage};

/// What the composer says while a recording is transcribed.
pub const TRANSCRIBING: Msg = msg("ui-dictation-transcribing");

/// What the composer says while the microphone starts.
pub const STARTING: Msg = msg("ui-dictation-starting");

/// A mebibyte, the unit the download's progress is shown in.
const MIB: u64 = 1024 * 1024;

/// The recording dot's size at silence; it grows with the level.
const DOT: f32 = 8.;

/// How much the dot grows at full level.
const DOT_GROWTH: f32 = 6.;

/// The least a status line's words keep before the buttons beside them
/// drop to the next line.
const WORDS_ROOM: f32 = 120.;

/// Where a dictation is, as the composer shows it.
#[derive(Debug, Clone, PartialEq)]
pub enum Voice {
    /// Nothing going on.
    Idle,
    /// Asking before the model downloads.
    Confirming {
        /// The model's size in bytes.
        size: u64,
    },
    /// The model is downloading; `ours` is false while a download this
    /// composer didn't start runs.
    Downloading {
        /// Bytes on disk.
        downloaded: u64,
        /// The model's size, 0 while unknown.
        total: u64,
        /// Whether this dictation started it.
        ours: bool,
    },
    /// Waiting for the microphone.
    Starting,
    /// Recording.
    Recording {
        /// The input level, 0 to 1.
        level: f32,
        /// The time recorded.
        elapsed: Duration,
    },
    /// Turning the recording into words.
    Transcribing,
    /// It failed.
    Failed {
        /// What happened, and what to do about it.
        message: SharedString,
        /// Nothing went wrong as such ("Didn't hear anything"): said
        /// gently, in the muted colour, with an info mark.
        notice: bool,
        /// The label of the button that tries again, if one does.
        retry: Option<&'static str>,
    },
}

/// What a press does, on the window and app that saw it.
pub type Action = Rc<dyn Fn(&mut Window, &mut App)>;

/// What each of the status line's buttons does.
#[derive(Clone)]
pub struct Actions {
    /// *Not now* on the download question.
    pub not_now: Action,
    /// *Download* on the question.
    pub download: Action,
    /// *Cancel* beside the download's progress.
    pub cancel_download: Action,
    /// The failure's retry button.
    pub retry: Action,
    /// The failure's close button.
    pub dismiss: Action,
}

impl std::fmt::Debug for Actions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Actions").finish_non_exhaustive()
    }
}

/// Who a composer's microphone button answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    /// The button acts: this composer started what is going on, nothing
    /// is, or the composer that started it is gone.
    pub answers: bool,
    /// This composer started what is going on.
    pub owns: bool,
}

/// The microphone button for `voice`, which runs `toggle` when pressed.
pub fn microphone(voice: &Voice, owner: Owner, toggle: Action, cx: &App) -> AnyElement {
    let level = match voice {
        Voice::Recording { level, .. } if owner.answers => Some(*level),
        _ => None,
    };
    // A loading button takes no clicks, and the click is how a composer
    // takes over a download whose composer closed.
    let busy = owner.owns && matches!(voice, Voice::Downloading { .. } | Voice::Transcribing);
    let tooltip = if !owner.answers {
        tr("ui-dictation-tip-in-use")
    } else if level.is_some() {
        tr("ui-dictation-tip-finish")
    } else if matches!(voice, Voice::Starting) {
        tr("ui-dictation-tip-stop")
    } else {
        tr("ui-dictation-tip-dictate")
    };
    let button = Button::new("dictate")
        .icon(IconName::Mic)
        .tip(crate::tooltip::Tip::new(tooltip))
        .disabled(!owner.answers)
        .loading(busy)
        .map(|button| {
            if level.is_some() {
                button.danger()
            } else {
                button.ghost()
            }
        })
        .on_click(move |_, window, cx| toggle(window, cx));
    // A ring around the button that brightens as the user speaks.
    div()
        .rounded_full()
        .p(px(2.))
        .when_some(level, |ring, level| {
            ring.bg(cx
                .theme()
                .danger
                .opacity(ring_opacity(level, cx.reduce_motion())))
        })
        .child(button)
        .into_any_element()
}

/// An app's dictation model, as a composer reads it: both apps keep their
/// own model and draw it through [`microphone_of`] and [`status_of`].
pub trait Source: Sized + 'static {
    /// Dictation can't run here, so no microphone shows.
    fn hidden(&self) -> bool;
    /// `owner`'s microphone answers: it started the dictation, or none runs.
    fn answers_to(&self, owner: EntityId) -> bool;
    /// `owner` started the dictation that runs.
    fn owned_by(&self, owner: EntityId) -> bool;
    /// Its state as the shared parts draw it.
    fn voice(&self) -> Voice;
    /// The microphone was pressed in `owner`.
    fn toggle_for(&mut self, owner: EntityId, cx: &mut Context<'_, Self>);
    /// What the status line's buttons do for `owner`.
    fn actions(model: &Entity<Self>, owner: EntityId) -> Actions;
}

/// `owner`'s microphone button for `model`; `None` where dictation can't
/// run.
pub fn microphone_of<S: Source>(
    model: &Entity<S>,
    owner: EntityId,
    cx: &App,
) -> Option<AnyElement> {
    let read = model.read(cx);
    if read.hidden() {
        return None;
    }
    let who = Owner {
        answers: read.answers_to(owner),
        owns: read.owned_by(owner),
    };
    let voice = read.voice();
    let model = model.clone();
    let toggle: Action = Rc::new(move |_, cx| {
        model.update(cx, |model, cx| model.toggle_for(owner, cx));
    });
    Some(microphone(&voice, who, toggle, cx))
}

/// The status line for the dictation `owner` started in `model`; `None`
/// when there is nothing to say.
pub fn status_of<S: Source>(model: &Entity<S>, owner: EntityId, cx: &App) -> Option<AnyElement> {
    let read = model.read(cx);
    if !read.owned_by(owner) {
        return None;
    }
    status(&read.voice(), &S::actions(model, owner), cx)
}

/// The status line for `voice`; `None` when there is nothing to say.
pub fn status(voice: &Voice, actions: &Actions, cx: &App) -> Option<AnyElement> {
    let line = h_flex()
        .flex_wrap()
        .gap_x_2()
        .gap_y_1()
        .px_2()
        .min_h(px(28.))
        .text_body();
    let element = match voice {
        Voice::Idle => return None,
        Voice::Confirming { size } => line
            .child(
                Icon::new(IconName::Mic)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(words(download_question(*size)))
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(action(
                        "dictation-not-now",
                        tr("ui-dictation-not-now"),
                        false,
                        &actions.not_now,
                    ))
                    .child(action(
                        "dictation-download",
                        tr("ui-dictation-download"),
                        true,
                        &actions.download,
                    )),
            )
            .into_any_element(),
        Voice::Downloading {
            downloaded,
            total,
            ours,
        } => downloading(line, *downloaded, *total, *ours, actions),
        Voice::Starting => busy_line(line, STARTING, cx),
        Voice::Recording { level, elapsed } => listening(line, *level, *elapsed, cx),
        Voice::Transcribing => busy_line(line, TRANSCRIBING, cx),
        Voice::Failed {
            message,
            notice,
            retry,
        } => failure(message, *notice, *retry, actions, cx),
    };
    Some(element)
}

/// What the composer asks before downloading a model of `size` bytes.
#[must_use]
pub fn download_question(size: u64) -> String {
    let args = [("size", size_label(size).into())];
    tr_with("ui-dictation-download-question", &args)
}

/// What Settings calls the speech model `id` names.
#[must_use]
pub const fn model_name(id: SpeechModelId) -> Msg {
    match id {
        SpeechModelId::CohereTranscribe2Nano => msg("ui-dictation-model-cohere"),
        SpeechModelId::WhisperBaseEn => msg("ui-dictation-model-whisper"),
    }
}

/// The one line that says which languages the model `id` names hears.
#[must_use]
pub const fn model_description(id: SpeechModelId) -> Msg {
    match id {
        SpeechModelId::CohereTranscribe2Nano => msg("ui-dictation-model-cohere-about"),
        SpeechModelId::WhisperBaseEn => msg("ui-dictation-model-whisper-about"),
    }
}

/// The time recorded, as `m:ss`.
#[must_use]
pub fn elapsed_label(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The download's progress, as "12 of 78 MB".
#[must_use]
pub fn progress_label(downloaded: u64, total: u64) -> String {
    let rounded = |bytes: u64| (bytes + MIB / 2) / MIB;
    let args = [
        ("downloaded", rounded(downloaded).into()),
        ("total", rounded(total).into()),
    ];
    tr_with("ui-dictation-progress", &args)
}

/// A size, as "78 MB".
#[must_use]
pub fn size_label(bytes: u64) -> String {
    let args = [("megabytes", ((bytes + MIB / 2) / MIB).into())];
    tr_with("ui-dictation-size", &args)
}

/// The download's progress from 0 to 1.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "a fraction for a progress bar needs no more than f32 holds"
)]
pub fn progress_fraction(downloaded: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.;
    }
    (downloaded.min(total) as f32) / (total as f32)
}

/// `words` as they go in at `cursor`, with a space on each side where the
/// text beside it isn't already whitespace.
#[must_use]
pub fn spaced_insert(text: &str, cursor: usize, words: &str) -> String {
    let before = text.get(..cursor).and_then(|text| text.chars().next_back());
    let after = text.get(cursor..).and_then(|text| text.chars().next());
    let needs = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    let mut out = String::with_capacity(words.len() + 2);
    if needs(before) {
        out.push(' ');
    }
    out.push_str(words);
    if needs(after) {
        out.push(' ');
    }
    out
}

/// A line with a spinner: the microphone starting, or the words coming.
fn busy_line(line: Div, text: Msg, cx: &App) -> AnyElement {
    line.text_color(cx.theme().muted_foreground)
        .child(crate::status_mark::spinner(
            12.,
            cx.theme().muted_foreground,
        ))
        .child(text)
        .into_any_element()
}

/// The download's progress, with a button that stops it.
fn downloading(
    line: Div,
    downloaded: u64,
    total: u64,
    ours: bool,
    actions: &Actions,
) -> AnyElement {
    let progress = progress_label(downloaded, total);
    let label = match (ours, total == 0) {
        (true, true) => tr("ui-dictation-downloading").to_owned(),
        (true, false) => {
            let args = [("progress", progress.into())];
            tr_with("ui-dictation-downloading-progress", &args)
        }
        (false, true) => tr("ui-dictation-downloading-elsewhere").to_owned(),
        (false, false) => {
            let args = [("progress", progress.into())];
            tr_with("ui-dictation-downloading-elsewhere-progress", &args)
        }
    };
    v_flex()
        .gap_1()
        .child(
            line.child(words(label))
                .child(h_flex().flex_none().child(action(
                    "dictation-cancel-download",
                    tr("ui-dictation-cancel"),
                    false,
                    &actions.cancel_download,
                ))),
        )
        .child(
            div().px_2().pb_1().child(
                Progress::new("dictation-download")
                    .value(progress_fraction(downloaded, total) * 100.)
                    .loading(total == 0),
            ),
        )
        .into_any_element()
}

/// The microphone ring's opacity: it follows the input `level`, or holds
/// one visible value under Reduce motion.
fn ring_opacity(level: f32, reduce_motion: bool) -> f32 {
    if reduce_motion {
        0.37
    } else {
        0.12 + 0.5 * level
    }
}

/// The recording dot's size: it grows with the input `level`, or stays at
/// [`DOT`] under Reduce motion.
fn dot_size(level: f32, reduce_motion: bool) -> f32 {
    if reduce_motion {
        DOT
    } else {
        DOT + DOT_GROWTH * level
    }
}

/// A recording: a dot that grows with the input `level`, and the time.
fn listening(line: Div, level: f32, elapsed: Duration, cx: &App) -> AnyElement {
    let dot = dot_size(level, cx.reduce_motion());
    line.child(
        div()
            .flex_none()
            .size(px(DOT + DOT_GROWTH))
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(dot)).rounded_full().bg(cx.theme().danger)),
    )
    .child(tr("ui-dictation-listening"))
    .child(
        div()
            .font_family(cx.theme().mono_font_family.clone())
            .text_color(cx.theme().muted_foreground)
            .child(elapsed_label(elapsed)),
    )
    .child(
        words(tr("ui-dictation-listening-keys"))
            .text_small()
            .text_color(cx.theme().muted_foreground),
    )
    .into_any_element()
}

/// What went wrong, with what the user can do about it and a button that
/// closes it.
fn failure(
    message: &SharedString,
    notice: bool,
    retry: Option<&'static str>,
    actions: &Actions,
    cx: &App,
) -> AnyElement {
    let (icon, colour) = if notice {
        (IconName::Info, cx.theme().muted_foreground)
    } else {
        (IconName::CircleAlert, cx.theme().danger)
    };
    let dismiss = Rc::clone(&actions.dismiss);
    h_flex()
        .flex_wrap()
        .items_start()
        .gap_x_2()
        .gap_y_1()
        .px_2()
        .py_1()
        .text_body()
        .child(Icon::new(icon).small().flex_none().text_color(colour))
        .child(words(message.clone()).text_color(colour))
        .child(
            h_flex()
                .flex_none()
                .gap_2()
                .children(
                    retry.map(|label| action("dictation-retry", label, false, &actions.retry)),
                )
                .child(
                    Button::new("dictation-dismiss")
                        .ghost()
                        .dense()
                        .icon(IconName::Close)
                        .tip(tr("ui-dictation-close"))
                        .on_click(move |_, window, cx| dismiss(window, cx)),
                ),
        )
        .into_any_element()
}

/// A status line's words: they take what the buttons beside them leave, and
/// when that is under `WORDS_ROOM` the buttons drop to the next line.
fn words(text: impl Into<SharedString>) -> Div {
    div().flex_grow_1().min_w(px(WORDS_ROOM)).child(text.into())
}

/// A small button in the status line that runs `run`.
fn action(id: &'static str, label: &'static str, primary: bool, run: &Action) -> impl IntoElement {
    let run = Rc::clone(run);
    Button::new(id)
        .dense()
        .label(label)
        .map(|button| {
            if primary {
                button.primary()
            } else {
                button.outline()
            }
        })
        .on_click(move |_, window, cx| run(window, cx))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{
        DOT, dot_size, download_question, elapsed_label, progress_fraction, progress_label,
        ring_opacity, size_label, spaced_insert,
    };

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn elapsed_time_reads_as_minutes_and_seconds() {
        assert_eq!(elapsed_label(Duration::ZERO), "0:00");
        assert_eq!(elapsed_label(Duration::from_millis(7_900)), "0:07");
        assert_eq!(elapsed_label(Duration::from_secs(300)), "5:00");
    }

    #[test]
    fn progress_reads_in_whole_megabytes() {
        assert_eq!(progress_label(0, 81_781_811), "0 of 78 MB");
        assert_eq!(progress_label(12 * MIB + 1, 81_781_811), "12 of 78 MB");
        assert_eq!(size_label(81_781_811), "78 MB");
        assert!((progress_fraction(50, 100) - 0.5).abs() < f32::EPSILON);
        assert!((progress_fraction(200, 100) - 1.).abs() < f32::EPSILON);
        assert!(progress_fraction(1, 0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_download_question_names_the_size_of_the_model_it_would_fetch() {
        assert_eq!(
            download_question(527_797_280),
            "Download the 503 MB speech model? It stays on this machine."
        );
    }

    #[test]
    fn dictated_words_are_spaced_from_the_text_around_them() {
        assert_eq!(spaced_insert("", 0, "hello"), "hello");
        assert_eq!(spaced_insert("Say", 3, "hello"), " hello");
        assert_eq!(spaced_insert("Say ", 4, "hello"), "hello");
        assert_eq!(spaced_insert("Say there", 3, "hello"), " hello");
        assert_eq!(spaced_insert("Saythere", 3, "hello"), " hello ");
        assert_eq!(spaced_insert("Grüße", "Grü".len(), "x"), " x ");
    }

    #[test]
    fn reduce_motion_stops_the_ring_and_dot_following_the_input_level() {
        assert!((ring_opacity(0., true) - ring_opacity(1., true)).abs() < f32::EPSILON);
        assert!((dot_size(0., true) - dot_size(1., true)).abs() < f32::EPSILON);
        assert!((dot_size(1., true) - DOT).abs() < f32::EPSILON);
        assert!(ring_opacity(1., false) > ring_opacity(0., false));
        assert!(dot_size(1., false) > dot_size(0., false));
    }
}
