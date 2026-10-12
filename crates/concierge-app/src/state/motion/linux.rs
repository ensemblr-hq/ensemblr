//! Whether the desktop asks for reduced motion on Linux, read from the
//! settings portal: its own key, GNOME's and KDE's.

use std::pin::pin;

use ashpd::desktop::settings::Settings;
use futures_util::StreamExt as _;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::model::motion::MotionSettings;
use crate::runtime::Io;

const APPEARANCE: &str = "org.freedesktop.appearance";
const REDUCED_MOTION: &str = "reduced-motion";
const GNOME_INTERFACE: &str = "org.gnome.desktop.interface";
const GNOME_ANIMATIONS: &str = "enable-animations";
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const KDE_ANIMATION_FACTOR: &str = "AnimationDurationFactor";

/// The desktop's answer now and after each change, for as long as the
/// portal answers.
pub(super) fn answers(io: &Io) -> UnboundedReceiver<bool> {
    io.forward(follow)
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
