//! The settings portal's answers on Linux: its own `reduced-motion` and
//! `contrast` keys, GNOME's `enable-animations` and KDE's animation
//! factor, whichever the desktop has.

use std::pin::pin;

use ashpd::desktop::settings::Settings;
use futures_util::StreamExt as _;
use tokio::sync::mpsc::UnboundedSender;

use super::Desktop;

const APPEARANCE: &str = "org.freedesktop.appearance";
const REDUCED_MOTION: &str = "reduced-motion";
const CONTRAST: &str = "contrast";
const GNOME_INTERFACE: &str = "org.gnome.desktop.interface";
const GNOME_ANIMATIONS: &str = "enable-animations";
const KDE_GLOBALS: &str = "org.kde.kdeglobals.KDE";
const KDE_ANIMATION_FACTOR: &str = "AnimationDurationFactor";

/// Nothing: the portal answers only asynchronously.
pub(super) fn read() -> Desktop {
    Desktop::default()
}

/// What the portal publishes; a key the desktop doesn't have stays `None`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Published {
    /// `reduced-motion`: 1 asks for less, 0 and 2 mean no preference.
    reduced_motion: Option<u32>,
    /// `contrast`: 1 asks for more, 0 means no preference.
    contrast: Option<u32>,
    /// GNOME's `enable-animations`.
    gnome_animations: Option<bool>,
    /// KDE's `AnimationDurationFactor`: 0 switches animations off.
    kde_duration_factor: Option<f64>,
}

impl Published {
    /// What it asks for. Motion is said when any of its three keys exists,
    /// contrast when the portal's key does.
    fn desktop(self) -> Desktop {
        let motion_said = self.reduced_motion.is_some()
            || self.gnome_animations.is_some()
            || self.kde_duration_factor.is_some();
        let reduced = self.reduced_motion == Some(1)
            || self.gnome_animations == Some(false)
            || self.kde_duration_factor.is_some_and(|factor| factor <= 0.);
        Desktop {
            reduce_motion: motion_said.then_some(reduced),
            increase_contrast: self.contrast.map(|contrast| contrast == 1),
        }
    }
}

/// Sends the answer now and after each change, while the portal answers.
pub(super) async fn follow(changes: UnboundedSender<Desktop>) {
    if let Err(error) = watch(&changes).await {
        tracing::debug!(%error, "can't follow the desktop's motion and contrast settings");
    }
}

/// Sends the answer into `changes` now and after each change. A desktop that
/// can't be subscribed for contrast still has its motion followed.
///
/// The change signals are subscribed before the first read, so a change in
/// between isn't missed.
///
/// # Errors
///
/// When the portal can't be reached or subscribed for motion.
pub async fn watch(changes: &UnboundedSender<Desktop>) -> Result<(), ashpd::Error> {
    let connection = zbus::Connection::session().await?;
    let settings = Settings::with_connection(connection).await?;
    let motion = settings
        .receive_setting_changed_with_args::<u32>(APPEARANCE, REDUCED_MOTION)
        .await?
        .map(|_| ());
    let contrast = settings
        .receive_setting_changed_with_args::<u32>(APPEARANCE, CONTRAST)
        .await
        .inspect_err(|error| {
            tracing::debug!(%error, "can't follow the desktop's contrast setting");
        })
        .ok()
        .map(|signals| signals.map(|_| ()));
    let gnome = settings
        .receive_setting_changed_with_args::<bool>(GNOME_INTERFACE, GNOME_ANIMATIONS)
        .await?
        .map(|_| ());
    let kde = settings
        .receive_setting_changed_with_args::<f64>(KDE_GLOBALS, KDE_ANIMATION_FACTOR)
        .await?
        .map(|_| ());
    let mut signals = pin!(futures_util::stream::select(
        futures_util::stream::select(motion, futures_util::stream::iter(contrast).flatten()),
        futures_util::stream::select(gnome, kde),
    ));
    let mut last = None;
    loop {
        let now = published(&settings).await.desktop();
        if last != Some(now) {
            last = Some(now);
            if changes.send(now).is_err() {
                return Ok(());
            }
        }
        if signals.next().await.is_none() {
            return Ok(());
        }
    }
}

/// Each key the desktop has.
async fn published(settings: &Settings) -> Published {
    Published {
        reduced_motion: settings.read::<u32>(APPEARANCE, REDUCED_MOTION).await.ok(),
        contrast: settings.read::<u32>(APPEARANCE, CONTRAST).await.ok(),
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

#[cfg(test)]
mod tests {
    use super::{Desktop, Published};

    #[test]
    fn a_desktop_that_publishes_nothing_says_nothing() {
        assert_eq!(Published::default().desktop(), Desktop::default());
    }

    #[test]
    fn the_portals_keys_ask_for_less_motion_and_more_contrast() {
        let asked = Published {
            reduced_motion: Some(1),
            contrast: Some(1),
            ..Published::default()
        };
        let none = Published {
            reduced_motion: Some(0),
            contrast: Some(0),
            ..Published::default()
        };
        let yes = Desktop {
            reduce_motion: Some(true),
            increase_contrast: Some(true),
        };
        let no = Desktop {
            reduce_motion: Some(false),
            increase_contrast: Some(false),
        };
        assert_eq!(asked.desktop(), yes);
        assert_eq!(none.desktop(), no);
    }

    #[test]
    fn gnome_and_kde_switching_animations_off_reduce_motion() {
        let gnome = Published {
            gnome_animations: Some(false),
            ..Published::default()
        };
        let kde = Published {
            kde_duration_factor: Some(0.),
            ..Published::default()
        };
        let moving = Published {
            gnome_animations: Some(true),
            kde_duration_factor: Some(1.),
            ..Published::default()
        };
        assert_eq!(gnome.desktop().reduce_motion, Some(true));
        assert_eq!(kde.desktop().reduce_motion, Some(true));
        assert_eq!(moving.desktop().reduce_motion, Some(false));
        assert_eq!(moving.desktop().increase_contrast, None);
    }

    #[test]
    fn one_key_asking_is_enough_and_shorter_animations_are_not() {
        let mixed = Published {
            reduced_motion: Some(0),
            gnome_animations: Some(true),
            kde_duration_factor: Some(0.),
            ..Published::default()
        };
        let halved = Published {
            kde_duration_factor: Some(0.5),
            ..Published::default()
        };
        assert_eq!(mixed.desktop().reduce_motion, Some(true));
        assert_eq!(halved.desktop().reduce_motion, Some(false));
    }
}
