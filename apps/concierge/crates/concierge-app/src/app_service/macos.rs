//! `SMAppService` itself, through `objc2`: the app's login item through
//! `ensemblr-desktop`'s main-app mechanism (Ensemblr ADR 0105), and the
//! daemon's launchd agent here.

use std::path::Path;

use ensemblr_desktop::login::main_app::{self, MainApp};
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
    main_app::from_bundle(APP_ID)
}

/// One of the app's registrations.
#[derive(Debug)]
pub(crate) enum SystemService {
    /// The app itself, as a login item.
    MainApp(MainApp),
    /// A launchd agent, and whether the app carries its plist.
    Agent {
        service: Retained<SMAppService>,
        carried: bool,
    },
}

impl SystemService {
    /// The app itself, as a login item.
    pub(crate) fn main_app() -> Self {
        Self::MainApp(MainApp::new())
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
        Self::Agent { service, carried }
    }
}

impl Registration for SystemService {
    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn status(&self) -> Status {
        match self {
            Self::MainApp(app) => match app.status() {
                main_app::Status::NotRegistered => Status::NotRegistered,
                main_app::Status::Enabled => Status::Enabled,
                main_app::Status::RequiresApproval => Status::RequiresApproval,
                main_app::Status::NotFound => Status::NotFound,
            },
            Self::Agent { service, carried } => {
                // SAFETY: `service` is a live SMAppService; the call takes
                // nothing.
                let status = match unsafe { service.status() } {
                    SMAppServiceStatus::Enabled => Status::Enabled,
                    SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
                    SMAppServiceStatus::NotFound => Status::NotFound,
                    _ => Status::NotRegistered,
                };
                status.of_agent(*carried)
            }
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn register(&self) -> Result<(), String> {
        match self {
            Self::MainApp(app) => app.register(),
            // SAFETY: `service` is a live SMAppService; the call takes
            // nothing.
            Self::Agent { service, .. } => match unsafe { service.registerAndReturnError() } {
                Ok(()) => Ok(()),
                Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => {
                    Ok(())
                }
                Err(error) => Err(describe(&error)),
            },
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks every SMAppService method unsafe; none of them is"
    )]
    fn unregister(&self) -> Result<(), String> {
        match self {
            Self::MainApp(app) => app.unregister(),
            // SAFETY: `service` is a live SMAppService; the call takes
            // nothing.
            Self::Agent { service, .. } => {
                unsafe { service.unregisterAndReturnError() }.map_err(|error| describe(&error))
            }
        }
    }
}

/// What `error`, the daemon's agent's, says as the user reads it: the
/// cause behind the system's bare words.
#[expect(
    unsafe_code,
    reason = "objc2 reads SMAppService's error domain from an extern static"
)]
fn describe(error: &NSError) -> String {
    let said = error.localizedDescription().to_string();
    // SAFETY: the framework defines the constant, which never changes once
    // the process has loaded it.
    let domain = unsafe { SMAppServiceErrorDomain };
    let ours = error.domain().to_string() == domain.to_string();
    agent_refusal(ours.then(|| error.code()), &said)
}
