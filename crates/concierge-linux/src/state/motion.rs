//! Whether the desktop asks for reduced motion, read from the settings
//! portal and kept current while it runs. Views ask [`reduced`]; where
//! nothing started the watcher, or the desktop publishes nothing, motion
//! stays on.

use std::pin::pin;

use ashpd::desktop::settings::Settings;
use futures_util::StreamExt as _;
use gpui::{App, Global};
use tokio::sync::mpsc::UnboundedSender;

use crate::model::motion::MotionSettings;
use crate::runtime::Io;

const APPEARANCE: &str = "org.freedesktop.appearance";
const REDUCED_MOTION: &str = "reduced-motion";
const GNOME_INTERFACE: &str = "org.gnome.desktop.interface";
const GNOME_ANIMATIONS: &str = "enable-animations";
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const KDE_ANIMATION_FACTOR: &str = "AnimationDurationFactor";

/// The desktop's current answer.
#[derive(Debug, Clone, Copy)]
struct ReducedMotion(bool);

impl Global for ReducedMotion {}

/// Whether the desktop asks for less motion.
pub(crate) fn reduced(cx: &App) -> bool {
    cx.try_global::<ReducedMotion>()
        .is_some_and(|motion| motion.0)
}

/// Starts following the desktop's setting.
pub(crate) fn start(io: &Io, cx: &mut App) {
    let mut changes = io.forward(follow);
    cx.spawn(async move |cx| {
        while let Some(reduced) = changes.recv().await {
            cx.update(|cx| {
                cx.set_global(ReducedMotion(reduced));
                cx.refresh_windows();
            });
        }
    })
    .detach();
}

/// Reports the answer now and after each change, for as long as the portal
/// answers. Call it on the tokio runtime.
async fn follow(answers: UnboundedSender<bool>) {
    if let Err(error) = watch(&answers).await {
        tracing::debug!(%error, "can't follow the desktop's reduced-motion setting");
    }
}

async fn watch(answers: &UnboundedSender<bool>) -> Result<(), ashpd::Error> {
    // A connection of its own, on tokio, as the tray's.
    let connection = zbus::Connection::session().await?;
    let settings = Settings::with_connection(connection).await?;
    // Subscribed before reading, so a change in between isn't missed.
    let portal = settings
        .receive_setting_changed_with_args::<u32>(APPEARANCE, REDUCED_MOTION)
        .await?
        .map(|_| ());
    let gnome = settings
        .receive_setting_changed_with_args::<bool>(GNOME_INTERFACE, GNOME_ANIMATIONS)
        .await?
        .map(|_| ());
    let kde = settings
        .receive_setting_changed_with_args::<f64>(KDE_GLOBALS, KDE_ANIMATION_FACTOR)
        .await?
        .map(|_| ());
    let mut changes = pin!(futures_util::stream::select(
        futures_util::stream::select(portal, gnome),
        kde
    ));
    loop {
        let reduced = read(&settings).await.reduced();
        if answers.send(reduced).is_err() || changes.next().await.is_none() {
            return Ok(());
        }
    }
}

/// Each key the desktop has. The others stay `None`: GNOME has no KDE key
/// and the reverse.
async fn read(settings: &Settings) -> MotionSettings {
    MotionSettings {
        portal: settings.read::<u32>(APPEARANCE, REDUCED_MOTION).await.ok(),
        gnome_animations: settings
            .read::<bool>(GNOME_INTERFACE, GNOME_ANIMATIONS)
            .await
            .ok(),
        kde_duration_factor: settings
            .read::<f64>(KDE_GLOBALS, KDE_ANIMATION_FACTOR)
            .await
            .ok(),
    }
}

/// Tests set the answer directly.
#[cfg(test)]
pub(crate) fn set_for_test(reduced: bool, cx: &mut App) {
    cx.set_global(ReducedMotion(reduced));
}
