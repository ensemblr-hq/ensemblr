//! `SMAppService` itself, through `objc2`.

use std::path::Path;

use objc2::rc::Retained;
use objc2_foundation::{NSBundle, NSError, NSString};
use objc2_service_management::{
    SMAppService, SMAppServiceErrorDomain, SMAppServiceStatus, kSMErrorAlreadyRegistered,
};

use super::{Registration, Status, agent_refusal};
use crate::app::APP_ID;

/// Whether this process is the app started from its bundle, not a binary
/// cargo built, which has no bundle id.
pub(crate) fn from_bundle() -> bool {
    NSBundle::mainBundle()
        .bundleIdentifier()
        .is_some_and(|id| id.to_string() == APP_ID)
}

/// What a registration is for.
#[derive(Debug, Clone, Copy)]
enum Kind {
    /// The app itself, as a login item.
    MainApp,
    /// A launchd agent, and whether the app carries its plist.
    Agent { carried: bool },
}

/// One of the app's registrations.
#[derive(Debug)]
pub(crate) struct SystemService {
    service: Retained<SMAppService>,
    kind: Kind,
}

impl SystemService {
    /// The app itself, as a login item.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub(crate) fn main_app() -> Self {
        // SAFETY: a class method that takes nothing and returns a retained
        // object; it reads no memory of ours.
        let service = unsafe { SMAppService::mainAppService() };
        Self {
            service,
            kind: Kind::MainApp,
        }
    }

    /// The agent the app carries in `Contents/Library/LaunchAgents`, by the
    /// name of its plist.
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    pub(crate) fn agent(plist: &str) -> Self {
        // macOS can't say whether an agent it doesn't find is missing or
        // only never registered; the bundle can (`Status::of_agent`).
        let bundle = NSBundle::mainBundle().bundlePath().to_string();
        let carried = Path::new(&bundle)
            .join("Contents/Library/LaunchAgents")
            .join(plist)
            .is_file();
        let plist = NSString::from_str(plist);
        // SAFETY: a class method that copies the string it is given and
        // returns a retained object.
        let service = unsafe { SMAppService::agentServiceWithPlistName(&plist) };
        Self {
            service,
            kind: Kind::Agent { carried },
        }
    }
}

impl Registration for SystemService {
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn status(&self) -> Status {
        // SAFETY: `self.service` is a live SMAppService; the call takes
        // nothing.
        let status = match unsafe { self.service.status() } {
            SMAppServiceStatus::Enabled => Status::Enabled,
            SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
            SMAppServiceStatus::NotFound => Status::NotFound,
            _ => Status::NotRegistered,
        };
        match self.kind {
            Kind::MainApp => status,
            Kind::Agent { carried } => status.of_agent(carried),
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn register(&self) -> Result<(), String> {
        // SAFETY: `self.service` is a live SMAppService; the call takes
        // nothing.
        match unsafe { self.service.registerAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => Ok(()),
            Err(error) => Err(self.describe(&error)),
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn unregister(&self) -> Result<(), String> {
        // SAFETY: `self.service` is a live SMAppService; the call takes
        // nothing.
        unsafe { self.service.unregisterAndReturnError() }.map_err(|error| self.describe(&error))
    }
}

impl SystemService {
    /// What `error` says, as the user reads it: for the daemon's agent, the
    /// cause behind the system's bare words.
    #[expect(
        unsafe_code,
        reason = "objc2 reads SMAppService's error domain from an extern static"
    )]
    fn describe(&self, error: &NSError) -> String {
        let said = error.localizedDescription().to_string();
        match self.kind {
            Kind::MainApp => said,
            Kind::Agent { .. } => {
                // SAFETY: the framework defines the constant, which never
                // changes once the process has loaded it.
                let domain = unsafe { SMAppServiceErrorDomain };
                let ours = error.domain().to_string() == domain.to_string();
                agent_refusal(ours.then(|| error.code()), &said)
            }
        }
    }
}
