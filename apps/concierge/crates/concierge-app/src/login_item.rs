//! What the Mac app starts at login (ADR 0067), the counterpart of the
//! AppImage's `install` on Linux.
//!
//! - The daemon's launchd agent, which the app carries, is registered on
//!   every start until the system has it. A user who turned it off in
//!   System Settings keeps it off: the system reports that as needing
//!   approval, not as unregistered.
//! - The app itself is registered as a login item on its first start only.
//!   A user who removes it from System Settings' list leaves it unregistered,
//!   which a later start can't tell from never registered, so a file in the
//!   app's state folder says it was done once.
//! - Settings' General pane turns the login item on and off later
//!   (ADR 0081), and writes the same file, so a start never registers it
//!   over that choice.
//! - A start at login opens no window, as `--hidden` does on Linux. A login
//!   item starts with no arguments, so the app reads the launch's Apple
//!   event instead.
//!
//! The rules build on Linux too, for their tests.

use crate::app_service::{Registration, Status, agent_refusal};
use crate::model::open_at_login::{DecidedBy, OpenAtLogin};
use crate::saved_file::SavedFile;

/// The file that says the app registered itself as a login item once,
/// under the XDG state directory.
#[cfg(target_os = "macos")]
const FILE: &str = "concierge/login-item";

/// The file this process's environment names: under `XDG_STATE_HOME` when
/// it holds an absolute path, otherwise under `~/.local/state`, beside the
/// Main window's layout.
#[cfg(target_os = "macos")]
pub(crate) fn registered_file() -> Option<SavedFile> {
    SavedFile::under_xdg(
        std::env::var_os("HOME"),
        std::env::var_os("XDG_STATE_HOME"),
        ".local/state",
        FILE,
    )
}

/// Registers what starts at login, on a thread of its own, when the app
/// runs from its bundle.
#[cfg(target_os = "macos")]
pub(crate) fn start() {
    use ensemblr_desktop::launchd::SystemRegistration;
    use ensemblr_desktop::login::main_app::MainApp;

    use crate::app_service::{DAEMON_AGENT, from_bundle};

    if !from_bundle() {
        return;
    }
    let Some(registered) = registered_file() else {
        tracing::warn!(
            "neither XDG_STATE_HOME nor HOME is set; Concierge won't register itself as a login item"
        );
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("concierge-login-item".to_owned())
        .spawn(move || {
            register(
                &SystemRegistration::new(DAEMON_AGENT),
                &MainApp::new(),
                &registered,
            );
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "couldn't register what starts at login");
    }
}

/// Registers what starts at login: the daemon's `agent` and, the first time,
/// the `app`, which `registered` then remembers. Run it once a start, on a
/// blocking thread; it logs what it did.
pub(crate) fn register(agent: &dyn Registration, app: &dyn Registration, registered: &SavedFile) {
    match agent.status() {
        Status::Enabled => {}
        Status::NotRegistered => match agent.register() {
            Ok(()) => tracing::info!("registered the daemon's launchd agent; it starts at login"),
            Err(refusal) => {
                let error = agent_refusal(refusal.code, &refusal.said);
                tracing::warn!(%error, "couldn't register the daemon's launchd agent");
            }
        },
        Status::RequiresApproval => tracing::info!(
            "the daemon's launchd agent is turned off in System Settings; it won't start at login"
        ),
        Status::NotFound => tracing::error!("the app doesn't carry the daemon's launchd agent"),
    }
    match registered.read() {
        Ok(Some(_)) => {}
        Ok(None) => register_app(app, registered),
        Err(error) => tracing::warn!(
            %error,
            path = %registered.path().display(),
            "couldn't read whether the app registered itself as a login item"
        ),
    }
}

/// Registers the app as a login item, unless it is already, and remembers
/// that it did.
fn register_app(app: &dyn Registration, registered: &SavedFile) {
    let status = app.status();
    if status == Status::NotRegistered {
        if let Err(refusal) = app.register() {
            let error = agent_refusal(refusal.code, &refusal.said);
            tracing::warn!(%error, "couldn't register Concierge as a login item");
            return;
        }
        tracing::info!("registered Concierge as a login item");
    } else {
        tracing::info!(?status, "Concierge is a login item already");
    }
    remember(registered);
}

/// Writes down that the login item is registered, or that the user chose
/// otherwise, so a start leaves it as it is.
fn remember(registered: &SavedFile) {
    if let Err(error) = registered.write(1, "registered\n") {
        tracing::warn!(
            %error,
            path = %registered.path().display(),
            "couldn't remember that Concierge's login item is settled; the next start registers \
             it again"
        );
    }
}

/// Whether the app opens at login, from what the system says about its
/// login item, `app`.
pub(crate) fn open_at_login(app: &dyn Registration) -> OpenAtLogin {
    match app.status() {
        Status::Enabled => OpenAtLogin::ON,
        Status::NotRegistered => OpenAtLogin::OFF,
        Status::RequiresApproval => OpenAtLogin {
            on: false,
            decided_by: DecidedBy::SystemSettings,
        },
        Status::NotFound => OpenAtLogin {
            on: false,
            decided_by: DecidedBy::Nothing,
        },
    }
}

/// Registers the app's login item, `app`, or unregisters it, as the user
/// chose in Settings, and says where that left it. `registered` then
/// remembers the choice is made, so no start registers over it. A login
/// item the user turned off in System Settings stays as it is: only System
/// Settings turns it back on.
pub(crate) fn set_open_at_login(
    app: &dyn Registration,
    registered: Option<&SavedFile>,
    on: bool,
) -> Result<OpenAtLogin, String> {
    match (app.status(), on) {
        (Status::NotRegistered, true) => app.register(),
        (Status::Enabled, false) => app.unregister(),
        _ => Ok(()),
    }
    .map_err(|refusal| agent_refusal(refusal.code, &refusal.said))?;
    if let Some(registered) = registered {
        remember(registered);
    }
    let now = open_at_login(app);
    tracing::info!(
        on = now.on,
        "the user chose whether Concierge opens at login"
    );
    Ok(now)
}

/// Whether macOS started the app as a login item. Only true while the app
/// handles the launch's Apple event, so call it before the run loop moves
/// on: in GPUI's finish-launching callback.
#[cfg(target_os = "macos")]
pub(crate) fn launched_at_login() -> bool {
    use objc2_foundation::NSAppleEventManager;

    /// The Apple event that opens an app, `kAEOpenApplication`.
    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    /// Its property data, `keyAEPropData`.
    const PROPERTY_DATA: u32 = u32::from_be_bytes(*b"prdt");
    /// The value that says a login item started it,
    /// `keyAELaunchedAsLogInItem`.
    const LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

    NSAppleEventManager::sharedAppleEventManager()
        .currentAppleEvent()
        .is_some_and(|event| {
            event.eventID() == OPEN_APPLICATION
                && event
                    .paramDescriptorForKeyword(PROPERTY_DATA)
                    .is_some_and(|data| data.enumCodeValue() == LAUNCHED_AS_LOGIN_ITEM)
        })
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::{register, set_open_at_login};
    use ensemblr_desktop::launchd::Refusal;

    use crate::app_service::{Registration, Status};
    use crate::model::open_at_login::{DecidedBy, OpenAtLogin};
    use crate::saved_file::SavedFile;

    /// No calls at all.
    const NONE: [&str; 0] = [];

    /// A registration that answers `status` until it is registered.
    #[derive(Debug)]
    struct Fake {
        status: Cell<Status>,
        refuse: bool,
        calls: RefCell<Vec<&'static str>>,
    }

    impl Fake {
        /// A registration with `status` that does what it is asked.
        fn new(status: Status) -> Self {
            Self {
                status: Cell::new(status),
                refuse: false,
                calls: RefCell::new(Vec::new()),
            }
        }

        /// A registration with `status` that the system refuses to change.
        fn refusing(status: Status) -> Self {
            Self {
                refuse: true,
                ..Self::new(status)
            }
        }

        /// What was asked of it, in order.
        fn calls(&self) -> Vec<&'static str> {
            self.calls.borrow().clone()
        }

        /// Records `call` and, unless refusing, takes `status`.
        fn change(&self, call: &'static str, status: Status) -> Result<(), Refusal> {
            self.calls.borrow_mut().push(call);
            if self.refuse {
                return Err(Refusal {
                    code: None,
                    said: "Operation not permitted".to_owned(),
                });
            }
            self.status.set(status);
            Ok(())
        }
    }

    impl Registration for Fake {
        /// Its status now.
        fn status(&self) -> Status {
            self.status.get()
        }

        /// Records a registration, which enables it.
        fn register(&self) -> Result<(), Refusal> {
            self.change("register", Status::Enabled)
        }

        /// Records an unregistration.
        fn unregister(&self) -> Result<(), Refusal> {
            self.change("unregister", Status::NotRegistered)
        }
    }

    /// A temporary folder and the login item's file in it.
    fn state() -> (tempfile::TempDir, SavedFile) {
        let directory = tempfile::tempdir().unwrap();
        let file = SavedFile::at(directory.path().join("concierge/login-item"));
        (directory, file)
    }

    #[test]
    fn the_first_start_registers_the_daemon_and_the_app() {
        let (_directory, registered) = state();
        let agent = Fake::new(Status::NotRegistered);
        let app = Fake::new(Status::NotRegistered);

        register(&agent, &app, &registered);

        assert_eq!(agent.calls(), ["register"]);
        assert_eq!(app.calls(), ["register"]);
        assert!(registered.read().unwrap().is_some());
    }

    #[test]
    fn a_later_start_leaves_an_app_the_user_removed_from_login_items_alone() {
        let (_directory, registered) = state();
        register(
            &Fake::new(Status::NotRegistered),
            &Fake::new(Status::NotRegistered),
            &registered,
        );
        let agent = Fake::new(Status::Enabled);
        let app = Fake::new(Status::NotRegistered);

        register(&agent, &app, &registered);

        assert_eq!(agent.calls(), NONE);
        assert_eq!(app.calls(), NONE);
    }

    #[test]
    fn a_daemon_the_user_turned_off_stays_off() {
        let (_directory, registered) = state();
        let agent = Fake::new(Status::RequiresApproval);

        register(&agent, &Fake::new(Status::Enabled), &registered);

        assert_eq!(agent.calls(), NONE);
    }

    #[test]
    fn a_daemon_that_isnt_registered_is_registered_on_every_start() {
        let (_directory, registered) = state();
        register(
            &Fake::new(Status::NotRegistered),
            &Fake::new(Status::NotRegistered),
            &registered,
        );
        let agent = Fake::new(Status::NotRegistered);

        register(&agent, &Fake::new(Status::Enabled), &registered);

        assert_eq!(agent.calls(), ["register"]);
    }

    #[test]
    fn an_app_the_system_refused_is_registered_again_next_time() {
        let (_directory, registered) = state();

        register(
            &Fake::new(Status::Enabled),
            &Fake::refusing(Status::NotRegistered),
            &registered,
        );

        assert!(registered.read().unwrap().is_none());
        let app = Fake::new(Status::NotRegistered);
        register(&Fake::new(Status::Enabled), &app, &registered);
        assert_eq!(app.calls(), ["register"]);
    }

    #[test]
    fn an_app_registered_already_is_only_remembered() {
        let (_directory, registered) = state();
        let app = Fake::new(Status::Enabled);

        register(&Fake::new(Status::Enabled), &app, &registered);

        assert_eq!(app.calls(), NONE);
        assert!(registered.read().unwrap().is_some());
    }

    #[test]
    fn turning_it_off_in_settings_keeps_a_later_start_from_registering_it() {
        let (_directory, registered) = state();
        let app = Fake::new(Status::Enabled);

        let off = set_open_at_login(&app, Some(&registered), false).unwrap();

        assert_eq!(off, OpenAtLogin::OFF);
        assert_eq!(app.calls(), ["unregister"]);
        register(&Fake::new(Status::Enabled), &app, &registered);
        assert_eq!(app.calls(), ["unregister"]);
    }

    #[test]
    fn turning_it_on_in_settings_registers_it() {
        let (_directory, registered) = state();
        let app = Fake::new(Status::NotRegistered);

        let on = set_open_at_login(&app, Some(&registered), true).unwrap();

        assert_eq!(on, OpenAtLogin::ON);
        assert_eq!(app.calls(), ["register"]);
        assert!(registered.read().unwrap().is_some());
    }

    #[test]
    fn settings_leaves_a_login_item_turned_off_in_system_settings_alone() {
        let app = Fake::new(Status::RequiresApproval);

        let state = set_open_at_login(&app, None, true).unwrap();

        assert_eq!(app.calls(), NONE);
        assert_eq!(state.decided_by, DecidedBy::SystemSettings);
        assert!(!state.on);
    }

    #[test]
    fn a_change_the_system_refused_is_an_error() {
        let app = Fake::refusing(Status::NotRegistered);

        let refused = set_open_at_login(&app, None, true);

        assert_eq!(refused, Err("Operation not permitted".to_owned()));
    }
}
