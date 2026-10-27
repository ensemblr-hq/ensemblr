//! macOS: the main app's login item, `SMAppService.mainApp` (Concierge ADR
//! 0067). Only an app started from its bundle has one; a binary cargo
//! built has no bundle id, and opens at login through nothing.

use objc2::rc::Retained;
use objc2_foundation::NSBundle;
use objc2_service_management::{SMAppService, SMAppServiceStatus, kSMErrorAlreadyRegistered};

use super::{DecidedBy, LoginItems, OpenAtLogin};

/// Whether this process is the app `app_id` started from its bundle.
#[must_use]
pub fn from_bundle(app_id: &str) -> bool {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|id| id.to_string() == app_id)
}

/// Whether macOS started this process as a main-app login item. The launch
/// event exists only during the application's finish-launching callback, so
/// callers read it before the GPUI run loop advances.
#[must_use]
pub fn launched_at_login() -> bool {
    use objc2_foundation::NSAppleEventManager;

    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    const PROPERTY_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

    let Some(event) = NSAppleEventManager::sharedAppleEventManager().currentAppleEvent() else {
        return false;
    };
    event.eventID() == OPEN_APPLICATION
        && event
            .paramDescriptorForKeyword(PROPERTY_DATA)
            .is_some_and(|property| property.enumCodeValue() == LOGIN_ITEM)
}

/// What the system says about the login item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It isn't registered, so the app doesn't open at login.
    NotRegistered,
    /// It is registered and opens the app at login.
    Enabled,
    /// It is registered, but the user turned it off in System Settings.
    RequiresApproval,
    /// The system doesn't know it.
    NotFound,
}

/// The main app's login item. Each call asks the system and may block for
/// a moment, so none runs on the main thread.
#[derive(Debug)]
pub struct MainApp(Retained<SMAppService>);

impl MainApp {
    /// This app's login item.
    #[must_use]
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub fn new() -> Self {
        // SAFETY: a class method that takes nothing and returns a retained
        // object; it reads no memory of ours.
        Self(unsafe { SMAppService::mainAppService() })
    }

    /// What the system says about it now.
    #[must_use]
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub fn status(&self) -> Status {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        match unsafe { self.0.status() } {
            SMAppServiceStatus::Enabled => Status::Enabled,
            SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
            SMAppServiceStatus::NotFound => Status::NotFound,
            _ => Status::NotRegistered,
        }
    }

    /// Registers it. Registering what is registered already succeeds.
    ///
    /// # Errors
    ///
    /// What the system refused, in its words.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub fn register(&self) -> Result<(), String> {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        match unsafe { self.0.registerAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => Ok(()),
            Err(error) => Err(error.localizedDescription().to_string()),
        }
    }

    /// Unregisters it.
    ///
    /// # Errors
    ///
    /// What the system refused, in its words.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub fn unregister(&self) -> Result<(), String> {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        unsafe { self.0.unregisterAndReturnError() }
            .map_err(|error| error.localizedDescription().to_string())
    }
}

impl Default for MainApp {
    fn default() -> Self {
        Self::new()
    }
}

/// An app whose own switch is its login item: off and unswitchable outside
/// its bundle, and decided in System Settings once the user turned it off
/// there.
#[derive(Debug, Clone, Copy)]
pub struct MainAppItem {
    app_id: &'static str,
}

impl MainAppItem {
    /// The login item of the app whose bundle id is `app_id`.
    #[must_use]
    pub const fn new(app_id: &'static str) -> Self {
        Self { app_id }
    }
}

impl LoginItems for MainAppItem {
    fn read(&self) -> Result<OpenAtLogin, String> {
        if !from_bundle(self.app_id) {
            return Ok(OpenAtLogin::NOTHING);
        }
        Ok(match MainApp::new().status() {
            Status::Enabled => OpenAtLogin {
                on: true,
                decided_by: DecidedBy::App,
            },
            Status::RequiresApproval => OpenAtLogin {
                on: false,
                decided_by: DecidedBy::SystemSettings,
            },
            Status::NotRegistered | Status::NotFound => OpenAtLogin {
                on: false,
                decided_by: DecidedBy::App,
            },
        })
    }

    fn set(&self, on: bool) -> Result<OpenAtLogin, String> {
        let now = self.read()?;
        if !now.switchable() || now.on == on {
            return Ok(now);
        }
        let item = MainApp::new();
        if on {
            item.register()
        } else {
            item.unregister()
        }?;
        self.read()
    }
}
