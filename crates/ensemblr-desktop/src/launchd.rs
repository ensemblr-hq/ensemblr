//! A macOS app bundle's launchd agent. The app and command-line client use
//! the same channel-specific label, and `SMAppService` registers the plist
//! carried in `Contents/Library/LaunchAgents`.
//!
//! The planning half builds on every platform, so its identity and launchctl
//! behavior stay covered by the ordinary test suite. Only the
//! `Agent::for_main_bundle` constructor talks to macOS.

#[cfg(any(target_os = "macos", test))]
use std::fmt;

/// The launchd names derived from one app's bundle identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    label: String,
    plist: String,
}

impl Identity {
    /// Names the daemon agent carried by `app_id`'s app bundle.
    #[must_use]
    pub fn new(app_id: &str) -> Self {
        let label = format!("{app_id}.daemon");
        let plist = format!("{label}.plist");
        Self { label, plist }
    }

    /// The service label launchd knows.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The plist filename carried by the app.
    #[must_use]
    pub fn plist(&self) -> &str {
        &self.plist
    }
}

/// What macOS says about the app's agent.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    NotRegistered,
    Enabled,
    RequiresApproval,
    NotFound,
}

/// The part of `SMAppService` the launch rule needs.
#[cfg(any(target_os = "macos", test))]
trait Registration: fmt::Debug {
    fn status(&self) -> Status;
    fn register(&self) -> Result<(), String>;
    fn unregister(&self) -> Result<(), String>;
}

/// A channel's daemon agent in one user's GUI launchd domain.
#[cfg(any(target_os = "macos", test))]
#[derive(Debug)]
pub struct Agent {
    domain: String,
    identity: Identity,
    /// The absolute path of the daemon this bundle carries.
    program: String,
    registration: Box<dyn Registration>,
}

#[cfg(any(target_os = "macos", test))]
impl Agent {
    /// The daemon agent carried by the current main bundle, when that bundle
    /// has `app_id`. A cargo-built binary has no app bundle and answers
    /// `None`, so development keeps its direct-spawn fallback. `daemon` is
    /// the program the bundle's plist names.
    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn for_main_bundle(app_id: &str, daemon: &std::path::Path) -> Option<Self> {
        if !crate::login::main_app::from_bundle(app_id) {
            return None;
        }
        let identity = Identity::new(app_id);
        let registration = Box::new(SystemRegistration::new(identity.plist()));
        // launchd prints the resolved path: `/private/tmp`, not `/tmp`.
        let program = std::fs::canonicalize(daemon).unwrap_or_else(|_| daemon.to_owned());
        Some(Self::registered(
            rustix::process::getuid().as_raw(),
            identity,
            program.display().to_string(),
            registration,
        ))
    }

    fn registered(
        uid: u32,
        identity: Identity,
        program: String,
        registration: Box<dyn Registration>,
    ) -> Self {
        Self {
            domain: format!("gui/{uid}"),
            identity,
            program,
            registration,
        }
    }

    /// Starts the daemon unless it already runs, registering the bundle's
    /// agent first when launchd has not loaded it, or has loaded it for
    /// another copy of the app.
    ///
    /// # Errors
    ///
    /// Why launchctl or macOS refused the agent.
    pub fn start(&self) -> Result<(), String> {
        self.start_with(&mut |arguments| {
            crate::service::output("/bin/launchctl", arguments).map_err(|error| error.to_string())
        })
    }

    fn start_with(
        &self,
        launchctl: &mut dyn FnMut(&[&str]) -> Result<String, String>,
    ) -> Result<(), String> {
        let service = self.service();
        match launchctl(&["print", &service]) {
            Ok(printed) if self.runs_this_program(&printed) => {
                launchctl(&["kickstart", &service]).map(drop)
            }
            // Registered from a copy of the app that has since moved, been
            // replaced or been deleted, such as a build run from a scratch
            // folder: kickstarting it starts that copy's daemon, or nothing.
            Ok(_) => {
                launchctl(&["bootout", &service])?;
                register(self.registration.as_ref())
            }
            Err(_) => register(self.registration.as_ref()),
        }
    }

    /// Whether launchd's description of the loaded agent names this bundle's
    /// daemon. An `SMAppService` agent's program appears only there, quoted,
    /// as its helper event's `Executable`; a description without it is
    /// treated as another copy's, so the agent is registered afresh.
    fn runs_this_program(&self, printed: &str) -> bool {
        printed.contains(&format!("\"{}\"", self.program))
    }

    fn service(&self) -> String {
        format!("{}/{}", self.domain, self.identity.label())
    }
}

#[cfg(any(target_os = "macos", test))]
fn register(agent: &dyn Registration) -> Result<(), String> {
    match agent.status() {
        Status::NotRegistered => agent.register(),
        Status::Enabled => {
            agent.unregister()?;
            agent.register()
        }
        Status::RequiresApproval => Err(
            "Ensemblr isn't allowed to run in the background; turn it on in System Settings > General > Login Items"
                .to_owned(),
        ),
        Status::NotFound => Err("the app doesn't carry its daemon's launchd agent".to_owned()),
    }
}

#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSBundle, NSError, NSString};
#[cfg(target_os = "macos")]
use objc2_service_management::{
    SMAppService, SMAppServiceStatus, kSMErrorAlreadyRegistered, kSMErrorJobNotFound,
};

#[cfg(target_os = "macos")]
const JOB_NOT_FOUND: u32 = kSMErrorJobNotFound;
#[cfg(all(not(target_os = "macos"), test))]
const JOB_NOT_FOUND: u32 = 6;

#[cfg(target_os = "macos")]
#[derive(Debug)]
struct SystemRegistration {
    service: Retained<SMAppService>,
    carried: bool,
}

#[cfg(target_os = "macos")]
impl SystemRegistration {
    #[expect(
        unsafe_code,
        reason = "objc2 marks the SMAppService constructor unsafe; it copies the filename"
    )]
    fn new(plist: &str) -> Self {
        let carried = std::path::Path::new(&NSBundle::mainBundle().bundlePath().to_string())
            .join("Contents/Library/LaunchAgents")
            .join(plist)
            .is_file();
        let plist = NSString::from_str(plist);
        // SAFETY: the class method copies `plist` and returns a retained service.
        let service = unsafe { SMAppService::agentServiceWithPlistName(&plist) };
        Self { service, carried }
    }
}

#[cfg(target_os = "macos")]
impl Registration for SystemRegistration {
    #[expect(
        unsafe_code,
        reason = "objc2 marks the SMAppService status accessor unsafe; it takes no input"
    )]
    fn status(&self) -> Status {
        // SAFETY: `service` is retained and the accessor takes no arguments.
        match unsafe { self.service.status() } {
            SMAppServiceStatus::Enabled => Status::Enabled,
            SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
            SMAppServiceStatus::NotFound if self.carried => Status::NotRegistered,
            SMAppServiceStatus::NotFound => Status::NotFound,
            _ => Status::NotRegistered,
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks SMAppService registration unsafe; the retained service owns its input"
    )]
    fn register(&self) -> Result<(), String> {
        // SAFETY: `service` is retained and the method takes no arguments.
        match unsafe { self.service.registerAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => Ok(()),
            Err(error) => Err(describe(&error)),
        }
    }

    #[expect(
        unsafe_code,
        reason = "objc2 marks SMAppService unregistration unsafe; the retained service owns its input"
    )]
    fn unregister(&self) -> Result<(), String> {
        // SAFETY: `service` is retained and the method takes no arguments.
        match unsafe { self.service.unregisterAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) => unregister_result(u32::try_from(error.code()).ok(), describe(&error)),
        }
    }
}

/// Unregistering is idempotent: another client may have removed a stale
/// enabled registration after this client read its status.
#[cfg(any(target_os = "macos", test))]
fn unregister_result(code: Option<u32>, said: String) -> Result<(), String> {
    if code == Some(JOB_NOT_FOUND) {
        Ok(())
    } else {
        Err(said)
    }
}

#[cfg(target_os = "macos")]
fn describe(error: &NSError) -> String {
    error.localizedDescription().to_string()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{Agent, Identity, Registration, Status, unregister_result};

    const NONE: [&str; 0] = [];
    const PROGRAM: &str = "/Applications/Ensemblr.app/Contents/MacOS/ensemblr-daemon";

    #[derive(Debug)]
    struct Fake {
        status: Status,
        calls: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Registration for Fake {
        fn status(&self) -> Status {
            self.status
        }

        fn register(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("register");
            Ok(())
        }

        fn unregister(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("unregister");
            Ok(())
        }
    }

    fn agent(app_id: &str, status: Status) -> (Agent, Rc<RefCell<Vec<&'static str>>>) {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let registration = Box::new(Fake {
            status,
            calls: Rc::clone(&calls),
        });
        (
            Agent::registered(501, Identity::new(app_id), PROGRAM.to_owned(), registration),
            calls,
        )
    }

    /// What `launchctl print` says about an `SMAppService` agent for `program`.
    fn printed(program: &str) -> String {
        format!(
            "program identifier = Contents/MacOS/ensemblr-daemon (mode: 2)\n\
             descriptor = {{\n\"Executable\" => \"{program}\"\n}}\n"
        )
    }

    /// Starts `agent` against a launchctl that has loaded nothing, or an
    /// agent it describes as `loaded`.
    fn asked(agent: &Agent, loaded: Option<&str>) -> (Result<(), String>, Vec<String>) {
        let mut calls = Vec::new();
        let outcome = agent.start_with(&mut |arguments| {
            calls.push(arguments.join(" "));
            match (arguments[0], loaded) {
                ("print", None) => Err("not loaded".to_owned()),
                ("print", Some(program)) => Ok(printed(program)),
                _ => Ok(String::new()),
            }
        });
        (outcome, calls)
    }

    #[test]
    fn each_channel_gets_its_own_agent_identity() {
        for (app_id, label, plist) in [
            (
                "dev.soldunov.ensemblr",
                "dev.soldunov.ensemblr.daemon",
                "dev.soldunov.ensemblr.daemon.plist",
            ),
            (
                "dev.soldunov.ensemblr-canary",
                "dev.soldunov.ensemblr-canary.daemon",
                "dev.soldunov.ensemblr-canary.daemon.plist",
            ),
            (
                "dev.soldunov.ensemblr-next",
                "dev.soldunov.ensemblr-next.daemon",
                "dev.soldunov.ensemblr-next.daemon.plist",
            ),
        ] {
            let identity = Identity::new(app_id);

            assert_eq!(identity.label(), label);
            assert_eq!(identity.plist(), plist);
        }
    }

    #[test]
    fn a_loaded_channel_agent_is_kickstarted() {
        let (agent, registrations) = agent("dev.soldunov.ensemblr-canary", Status::Enabled);

        let (outcome, calls) = asked(&agent, Some(PROGRAM));

        outcome.unwrap();
        assert_eq!(
            calls,
            [
                "print gui/501/dev.soldunov.ensemblr-canary.daemon",
                "kickstart gui/501/dev.soldunov.ensemblr-canary.daemon",
            ]
        );
        assert_eq!(*registrations.borrow(), NONE);
    }

    #[test]
    fn an_agent_loaded_for_another_copy_of_the_app_is_registered_again() {
        for stale in [
            "/private/tmp/scratch/target/macos/Ensemblr.app/Contents/MacOS/ensemblr-daemon",
            "/Applications/Ensemblr.app.old/Contents/MacOS/ensemblr-daemon",
            "",
        ] {
            let (agent, registrations) = agent("dev.soldunov.ensemblr", Status::Enabled);

            let (outcome, calls) = asked(&agent, Some(stale));

            outcome.unwrap();
            assert_eq!(
                calls,
                [
                    "print gui/501/dev.soldunov.ensemblr.daemon",
                    "bootout gui/501/dev.soldunov.ensemblr.daemon",
                ]
            );
            assert_eq!(*registrations.borrow(), ["unregister", "register"]);
        }
    }

    #[test]
    fn an_unloaded_agent_is_registered_or_registered_again() {
        for (status, expected) in [
            (Status::NotRegistered, &["register"][..]),
            (Status::Enabled, &["unregister", "register"][..]),
        ] {
            let (agent, registrations) = agent("dev.soldunov.ensemblr", status);

            let (outcome, launchctl) = asked(&agent, None);

            outcome.unwrap();
            assert_eq!(*registrations.borrow(), expected);
            assert_eq!(launchctl, ["print gui/501/dev.soldunov.ensemblr.daemon"]);
        }
    }

    #[test]
    fn an_agent_that_cannot_be_registered_explains_why() {
        for (status, reason) in [
            (Status::RequiresApproval, "Login Items"),
            (Status::NotFound, "doesn't carry"),
        ] {
            let (agent, registrations) = agent("dev.soldunov.ensemblr", status);
            let (outcome, _) = asked(&agent, None);

            assert!(outcome.unwrap_err().contains(reason));
            assert_eq!(*registrations.borrow(), NONE);
        }
    }

    #[test]
    fn a_stale_enabled_status_survives_another_clients_unregister() {
        assert_eq!(unregister_result(Some(6), "job missing".to_owned()), Ok(()));
        assert_eq!(
            unregister_result(Some(3), "bad signature".to_owned()),
            Err("bad signature".to_owned())
        );
    }
}
