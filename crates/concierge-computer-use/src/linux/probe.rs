//! Whether this desktop can run Computer use: its portal frontend has to
//! offer `RemoteDesktop` with a keyboard and a pointer, `ScreenCast` of a
//! whole monitor, and `GlobalShortcuts` for the kill switch.
//!
//! The probe reads properties only, so it never shows a dialog. The
//! answer is kept for [`FRESH_FOR`], which keeps `CheckGrants` cheap.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tokio::time::timeout;
use zbus::fdo::{self, PropertiesProxy};
use zbus::names::InterfaceName;
use zbus::zvariant::OwnedValue;

/// How long an answer stays good.
pub(crate) const FRESH_FOR: Duration = Duration::from_secs(30);

/// How long the portal has to answer. Starting it on demand can take a
/// moment; a portal that takes longer is as good as missing.
const PATIENCE: Duration = Duration::from_secs(5);

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const REMOTE_DESKTOP: &str = "org.freedesktop.portal.RemoteDesktop";
const SCREEN_CAST: &str = "org.freedesktop.portal.ScreenCast";
const GLOBAL_SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";

/// `AvailableDeviceTypes` bits.
const KEYBOARD: u32 = 1;
const POINTER: u32 = 2;
/// The `AvailableSourceTypes` bit for a whole monitor.
const MONITOR: u32 = 1;

pub(crate) const NO_PORTAL: &str = "No desktop portal is running.";
pub(crate) const NO_REMOTE_DESKTOP: &str = "Your desktop's portal doesn't offer Remote Desktop.";
pub(crate) const NO_INPUT: &str = "Your desktop's portal can't control the keyboard and pointer, so Claude couldn't click or type.";
pub(crate) const NO_SCREEN_CAST: &str =
    "Your desktop's portal doesn't offer Screen Cast, so Claude couldn't see the screen.";
pub(crate) const NO_MONITOR: &str =
    "Your desktop's portal can't share a whole screen, so Claude couldn't see it.";
pub(crate) const NO_GLOBAL_SHORTCUTS: &str =
    "Your desktop's portal doesn't offer Global Shortcuts, so the kill switch can't be bound.";

/// What the portal frontend answered for one property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    /// It has the interface; this is the property's value.
    Offered(u32),
    /// The frontend runs but lacks the interface.
    Missing,
    /// No frontend runs, or none can start.
    NoPortal,
    /// Something else went wrong; the message says what.
    Failed(String),
}

/// What reading a property returned, as an [`Answer`].
pub(crate) fn answer(result: Result<OwnedValue, fdo::Error>) -> Answer {
    match result {
        Ok(value) => u32::try_from(value).map_or_else(
            |error| Answer::Failed(format!("the portal answered with something else ({error})")),
            Answer::Offered,
        ),
        Err(
            fdo::Error::ServiceUnknown(_)
            | fdo::Error::NameHasNoOwner(_)
            | fdo::Error::SpawnFailed(_)
            | fdo::Error::SpawnExecFailed(_)
            | fdo::Error::SpawnChildExited(_)
            | fdo::Error::SpawnServiceNotFound(_)
            | fdo::Error::SpawnServiceNotValid(_)
            | fdo::Error::NoReply(_)
            | fdo::Error::Timeout(_),
        ) => Answer::NoPortal,
        Err(
            fdo::Error::InvalidArgs(_)
            | fdo::Error::UnknownInterface(_)
            | fdo::Error::UnknownProperty(_)
            | fdo::Error::UnknownMethod(_)
            | fdo::Error::UnknownObject(_),
        ) => Answer::Missing,
        Err(error) => Answer::Failed(error.to_string()),
    }
}

/// Whether the three answers add up to Computer use, or why not, most
/// basic gap first. `devices` is `RemoteDesktop`'s `AvailableDeviceTypes`,
/// `sources` is `ScreenCast`'s `AvailableSourceTypes`, `shortcuts` is
/// `GlobalShortcuts`' `version`.
pub(crate) fn verdict(
    devices: &Answer,
    sources: &Answer,
    shortcuts: &Answer,
) -> Result<(), String> {
    let answers = [devices, sources, shortcuts];
    if answers.contains(&&Answer::NoPortal) {
        return Err(NO_PORTAL.to_owned());
    }
    if let Some(Answer::Failed(error)) = answers
        .iter()
        .find(|answer| matches!(answer, Answer::Failed(_)))
    {
        return Err(format!(
            "Couldn't ask the desktop portal what it offers: {error}."
        ));
    }
    match devices {
        Answer::Offered(bits) if bits & (KEYBOARD | POINTER) == KEYBOARD | POINTER => {}
        Answer::Offered(_) => return Err(NO_INPUT.to_owned()),
        _ => return Err(NO_REMOTE_DESKTOP.to_owned()),
    }
    match sources {
        Answer::Offered(bits) if bits & MONITOR != 0 => {}
        Answer::Offered(_) => return Err(NO_MONITOR.to_owned()),
        _ => return Err(NO_SCREEN_CAST.to_owned()),
    }
    match shortcuts {
        Answer::Offered(_) => Ok(()),
        _ => Err(NO_GLOBAL_SHORTCUTS.to_owned()),
    }
}

/// Asks the portal frontend on the session bus.
pub(crate) async fn probe() -> Result<(), String> {
    let asked = async {
        let connection = zbus::Connection::session().await.map_err(|error| {
            format!("Concierge can't reach the session bus, so it can't find a desktop portal ({error}).")
        })?;
        let properties = PropertiesProxy::builder(&connection)
            .destination(PORTAL)
            .and_then(|builder| builder.path(PORTAL_PATH))
            .map_err(|error| error.to_string())?
            .build()
            .await
            .map_err(|error| error.to_string())?;
        let devices = read(&properties, REMOTE_DESKTOP, "AvailableDeviceTypes").await;
        if devices == Answer::NoPortal {
            return verdict(&devices, &devices, &devices);
        }
        let sources = read(&properties, SCREEN_CAST, "AvailableSourceTypes").await;
        let shortcuts = read(&properties, GLOBAL_SHORTCUTS, "version").await;
        verdict(&devices, &sources, &shortcuts)
    };
    timeout(PATIENCE, asked)
        .await
        .unwrap_or_else(|_| Err(format!("{NO_PORTAL} The desktop's portal didn't answer.")))
}

async fn read(properties: &PropertiesProxy<'_>, interface: &'static str, property: &str) -> Answer {
    answer(
        properties
            .get(
                InterfaceName::from_static_str_unchecked(interface),
                property,
            )
            .await,
    )
}

/// The last answer, and when it was given.
#[derive(Debug, Default)]
pub(crate) struct Cache {
    last: Mutex<Option<(Instant, Result<(), String>)>>,
}

impl Cache {
    /// An empty cache.
    pub(crate) const fn new() -> Self {
        Self {
            last: Mutex::new(None),
        }
    }

    /// The answer given less than [`FRESH_FOR`] before `now`, if any.
    pub(crate) fn fresh(&self, now: Instant) -> Option<Result<(), String>> {
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        last.as_ref()
            .filter(|(at, _)| now.saturating_duration_since(*at) < FRESH_FOR)
            .map(|(_, answer)| answer.clone())
    }

    /// Keeps `answer`, given at `now`.
    pub(crate) fn keep(&self, now: Instant, answer: Result<(), String>) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some((now, answer));
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use zbus::fdo;
    use zbus::zvariant::{OwnedValue, Value};

    use super::{
        Answer, Cache, FRESH_FOR, NO_GLOBAL_SHORTCUTS, NO_INPUT, NO_MONITOR, NO_PORTAL,
        NO_REMOTE_DESKTOP, NO_SCREEN_CAST, answer, verdict,
    };

    const ALL_DEVICES: Answer = Answer::Offered(7);
    const ALL_SOURCES: Answer = Answer::Offered(7);
    const SHORTCUTS: Answer = Answer::Offered(2);

    #[test]
    fn a_property_value_is_offered() {
        let value = OwnedValue::try_from(Value::U32(3)).unwrap();
        assert_eq!(answer(Ok(value)), Answer::Offered(3));

        let text = OwnedValue::try_from(Value::from("three")).unwrap();
        assert!(matches!(answer(Ok(text)), Answer::Failed(_)));
    }

    #[test]
    fn errors_say_whether_the_portal_or_only_the_interface_is_missing() {
        let unknown = fdo::Error::ServiceUnknown("org.freedesktop.portal.Desktop".to_owned());
        assert_eq!(answer(Err(unknown)), Answer::NoPortal);

        let no_interface = fdo::Error::InvalidArgs("No such interface".to_owned());
        assert_eq!(answer(Err(no_interface)), Answer::Missing);

        let unknown_property = fdo::Error::UnknownProperty("version".to_owned());
        assert_eq!(answer(Err(unknown_property)), Answer::Missing);

        let denied = fdo::Error::AccessDenied("no".to_owned());
        assert!(matches!(answer(Err(denied)), Answer::Failed(_)));
    }

    #[test]
    fn a_desktop_with_every_portal_can_run_computer_use() {
        assert_eq!(verdict(&ALL_DEVICES, &ALL_SOURCES, &SHORTCUTS), Ok(()));
    }

    #[test]
    fn each_missing_piece_has_its_own_reason() {
        let cases = [
            ((Answer::NoPortal, ALL_SOURCES, SHORTCUTS), NO_PORTAL),
            ((Answer::Missing, ALL_SOURCES, SHORTCUTS), NO_REMOTE_DESKTOP),
            ((Answer::Offered(1), ALL_SOURCES, SHORTCUTS), NO_INPUT),
            ((ALL_DEVICES, Answer::Missing, SHORTCUTS), NO_SCREEN_CAST),
            ((ALL_DEVICES, Answer::Offered(2), SHORTCUTS), NO_MONITOR),
            (
                (ALL_DEVICES, ALL_SOURCES, Answer::Missing),
                NO_GLOBAL_SHORTCUTS,
            ),
        ];
        for ((devices, sources, shortcuts), reason) in cases {
            assert_eq!(
                verdict(&devices, &sources, &shortcuts),
                Err(reason.to_owned()),
                "{devices:?} {sources:?} {shortcuts:?}"
            );
        }
    }

    #[test]
    fn no_portal_wins_over_a_missing_interface() {
        assert_eq!(
            verdict(&Answer::Missing, &Answer::NoPortal, &Answer::Missing),
            Err(NO_PORTAL.to_owned())
        );
    }

    #[test]
    fn an_unexpected_error_is_passed_on() {
        let failed = Answer::Failed("boom".to_owned());
        let reason = verdict(&ALL_DEVICES, &failed, &SHORTCUTS).unwrap_err();
        assert!(reason.contains("boom"), "{reason}");
    }

    #[test]
    fn an_answer_is_reused_until_it_goes_stale() {
        let cache = Cache::new();
        let then = Instant::now();
        assert_eq!(cache.fresh(then), None);

        cache.keep(then, Err(NO_PORTAL.to_owned()));

        assert_eq!(
            cache.fresh(then + Duration::from_secs(1)),
            Some(Err(NO_PORTAL.to_owned()))
        );
        assert_eq!(cache.fresh(then + FRESH_FOR), None);
    }
}
