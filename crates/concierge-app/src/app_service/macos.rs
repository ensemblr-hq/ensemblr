//! `SMAppService` itself, through `objc2`.

use objc2::rc::Retained;
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_service_management::{SMAppService, SMAppServiceStatus, kSMErrorAlreadyRegistered};

use super::{Registration, Status};
use crate::app::APP_ID;

/// Whether this process is the app started from its bundle, not a binary
/// cargo built, which has no bundle id.
pub(crate) fn from_bundle() -> bool {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|id| id.to_string() == APP_ID)
}

/// One of the app's registrations.
#[derive(Debug)]
pub(crate) struct SystemService(Retained<SMAppService>);

impl SystemService {
    /// The app itself, as a login item.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub(crate) fn main_app() -> Self {
        // SAFETY: a class method that takes nothing and returns a retained
        // object; it reads no memory of ours.
        Self(unsafe { SMAppService::mainAppService() })
    }

    /// The agent the app carries in `Contents/Library/LaunchAgents`, by the
    /// name of its plist.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub(crate) fn agent(plist: &str) -> Self {
        let plist = NSString::from_str(plist);
        // SAFETY: a class method that copies the string it is given and
        // returns a retained object.
        Self(unsafe { SMAppService::agentServiceWithPlistName(&plist) })
    }
}

impl Registration for SystemService {
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn status(&self) -> Status {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        match unsafe { self.0.status() } {
            SMAppServiceStatus::Enabled => Status::Enabled,
            SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
            SMAppServiceStatus::NotFound => Status::NotFound,
            _ => Status::NotRegistered,
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn register(&self) -> Result<(), String> {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        match unsafe { self.0.registerAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => Ok(()),
            Err(error) => Err(describe(&error)),
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn unregister(&self) -> Result<(), String> {
        // SAFETY: `self.0` is a live SMAppService; the call takes nothing.
        unsafe { self.0.unregisterAndReturnError() }.map_err(|error| describe(&error))
    }
}

/// What `error` says, as the user reads it.
fn describe(error: &NSError) -> String {
    error.localizedDescription().to_string()
}
