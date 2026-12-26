//! A macOS app bundle's launchd agent, for Concierge and Ensemblr alike.
//! The app and command-line client use the same channel-specific label, and
//! `SMAppService` registers the plist carried in
//! `Contents/Library/LaunchAgents`.
//!
//! The planning half builds on every platform, so its identity and launchctl
//! behavior stay covered by the ordinary test suite. Only
//! `Agent::for_main_bundle` and `SystemRegistration` talk to macOS.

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

/// What the system says about something the app registers with
/// `SMAppService`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It isn't registered, so it doesn't start at login.
    NotRegistered,
    /// It is registered and may run.
    Enabled,
    /// It is registered, but the user turned it off in System Settings.
    RequiresApproval,
    /// The app doesn't carry it.
    NotFound,
}

impl Status {
    /// What the system's answer means for an agent whose plist the app
    /// `carries` in `Contents/Library/LaunchAgents`, or doesn't.
    ///
    /// macOS says "not found" for an agent the app doesn't carry, and also
    /// for one it has never registered, whose Background Task Management
    /// record doesn't exist yet; only the bundle tells the two apart.
    #[must_use]
    pub const fn of_agent(self, carries: bool) -> Self {
        match self {
            Self::NotFound if carries => Self::NotRegistered,
            status => status,
        }
    }
}

/// What `SMAppService` refused, in the system's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The error's code when it is one of `SMAppService`'s own.
    pub code: Option<isize>,
    /// The system's description of it.
    pub said: String,
}

impl fmt::Display for Refusal {
    /// Writes the system's description into `formatter`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.said)
    }
}

/// Something the app registers with `SMAppService`. Each call asks the
/// system and may block for a moment, so none of them runs on the main
/// thread.
pub trait Registration: fmt::Debug {
    /// What the system says about it now.
    fn status(&self) -> Status;

    /// Registers it, which starts an agent at once. Registering what is
    /// registered already succeeds.
    ///
    /// # Errors
    ///
    /// What the system refused.
    fn register(&self) -> Result<(), Refusal>;

    /// Unregisters it, which stops an agent.
    ///
    /// # Errors
    ///
    /// What the system refused.
    fn unregister(&self) -> Result<(), Refusal>;
}

/// Why the daemon's agent couldn't be started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentError {
    /// The user turned it off in System Settings.
    TurnedOff,
    /// The app doesn't carry its plist.
    NotCarried,
    /// macOS refused to register or unregister it.
    Refused(Refusal),
    /// What `launchctl` said went wrong.
    Launchctl(String),
}

impl fmt::Display for AgentError {
    /// Writes the English sentence for this failure into `formatter`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TurnedOff => formatter.write_str(
                "the app isn't allowed to run in the background; turn it on in System Settings > General > Login Items",
            ),
            Self::NotCarried => {
                formatter.write_str("the app doesn't carry its daemon's launchd agent")
            }
            Self::Refused(refusal) => refusal.fmt(formatter),
            Self::Launchctl(said) => formatter.write_str(said),
        }
    }
}

impl std::error::Error for AgentError {}

/// Runs `launchctl` with the given arguments and answers what it printed, or
/// what it said went wrong.
pub type Launchctl<'a> = &'a mut dyn FnMut(&[&str]) -> Result<String, String>;

/// A channel's daemon agent in one user's GUI launchd domain.
#[derive(Debug)]
pub struct Agent {
    domain: String,
    identity: Identity,
    /// The absolute path of the daemon this bundle carries.
    program: String,
    registration: Box<dyn Registration>,
}

impl Agent {
    /// The daemon agent carried by the current main bundle, when that bundle
    /// has `app_id`. A cargo-built binary has no app bundle and answers
    /// `None`, so development keeps its own fallback. `daemon` is the
    /// program the bundle's plist names.
    ///
    /// The program is kept as launchd prints it, resolved: `/private/tmp`,
    /// not `/tmp`.
    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn for_main_bundle(app_id: &str, daemon: &std::path::Path) -> Option<Self> {
        if !crate::login::main_app::from_bundle(app_id) {
            return None;
        }
        let identity = Identity::new(app_id);
        let registration = Box::new(SystemRegistration::new(identity.plist()));
        let program = std::fs::canonicalize(daemon).unwrap_or_else(|_| daemon.to_owned());
        Some(Self::new(
            rustix::process::getuid().as_raw(),
            identity,
            program.display().to_string(),
            registration,
        ))
    }

    /// The agent `identity` names in user `uid`'s GUI domain, which runs
    /// `program` and which `registration` registers.
    #[must_use]
    pub fn new(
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
    pub fn start(&self) -> Result<(), AgentError> {
        self.start_with(&mut |arguments| {
            crate::service::output("/bin/launchctl", arguments).map_err(|error| error.to_string())
        })
    }

    /// [`Agent::start`], asking `launchctl` in place of the system's.
    ///
    /// # Errors
    ///
    /// Why launchctl or macOS refused the agent.
    pub fn start_with(&self, launchctl: Launchctl<'_>) -> Result<(), AgentError> {
        self.bring_up(&["kickstart"], launchctl)
    }

    /// Stops the daemon if it runs and starts it again, asking `launchctl`,
    /// and registers the agent first as [`Agent::start`] does.
    ///
    /// # Errors
    ///
    /// Why launchctl or macOS refused the agent.
    pub fn restart_with(&self, launchctl: Launchctl<'_>) -> Result<(), AgentError> {
        self.bring_up(&["kickstart", "-k"], launchctl)
    }

    /// Runs `kickstart` on the agent launchd has loaded for this bundle's
    /// daemon, and registers it otherwise, which starts the daemon.
    ///
    /// An agent loaded from a copy of the app that has since moved, been
    /// replaced or been deleted, such as a build run from a scratch folder,
    /// is booted out first: kickstarting it starts that copy's daemon, or
    /// nothing.
    ///
    /// # Errors
    ///
    /// Why launchctl or macOS refused the agent.
    fn bring_up(&self, kickstart: &[&str], launchctl: Launchctl<'_>) -> Result<(), AgentError> {
        let service = self.service();
        match launchctl(&["print", &service]) {
            Ok(printed) if self.runs_this_program(&printed) => {
                launchctl(&[kickstart, &[service.as_str()]].concat())
                    .map(drop)
                    .map_err(AgentError::Launchctl)
            }
            Ok(_) => {
                launchctl(&["bootout", &service]).map_err(AgentError::Launchctl)?;
                register(self.registration.as_ref())
            }
            Err(_) => register(self.registration.as_ref()),
        }
    }

    /// Whether `printed`, launchd's description of the loaded agent, names
    /// this bundle's daemon.
    ///
    /// An `SMAppService` agent's program appears only there, quoted, as its
    /// helper event's `Executable`; a description without it is treated as
    /// another copy's, so the agent is registered afresh.
    fn runs_this_program(&self, printed: &str) -> bool {
        printed.contains(&format!("\"{}\"", self.program))
    }

    /// The service, as `launchctl` names it.
    fn service(&self) -> String {
        format!("{}/{}", self.domain, self.identity.label())
    }
}

/// Registers the app's `agent`. One the system has registered but launchd
/// hasn't loaded, as after `launchctl bootout`, is registered again.
///
/// # Errors
///
/// Why macOS refused it, or that the user turned it off or the app lacks it.
fn register(agent: &dyn Registration) -> Result<(), AgentError> {
    match agent.status() {
        Status::NotRegistered => agent.register().map_err(AgentError::Refused),
        Status::Enabled => {
            agent.unregister().map_err(AgentError::Refused)?;
            agent.register().map_err(AgentError::Refused)
        }
        Status::RequiresApproval => Err(AgentError::TurnedOff),
        Status::NotFound => Err(AgentError::NotCarried),
    }
}

#[cfg(target_os = "macos")]
use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_foundation::{NSBundle, NSError, NSString};
#[cfg(target_os = "macos")]
use objc2_service_management::{
    SMAppService, SMAppServiceErrorDomain, SMAppServiceStatus, kSMErrorAlreadyRegistered,
    kSMErrorJobNotFound,
};

/// `SMAppService`'s code for unregistering a job it doesn't have.
#[cfg(target_os = "macos")]
const JOB_NOT_FOUND: u32 = kSMErrorJobNotFound;
/// `SMAppService`'s code for unregistering a job it doesn't have, for the
/// tests of platforms without the framework.
#[cfg(all(not(target_os = "macos"), test))]
const JOB_NOT_FOUND: u32 = 6;

/// An agent the app carries in `Contents/Library/LaunchAgents`, as
/// `SMAppService` sees it.
#[cfg(target_os = "macos")]
#[derive(Debug)]
pub struct SystemRegistration {
    service: Retained<SMAppService>,
    /// Whether the app's bundle holds the agent's plist.
    carried: bool,
}

#[cfg(target_os = "macos")]
impl SystemRegistration {
    /// The registration of the agent whose plist is named `plist`.
    ///
    /// macOS can't say whether an agent it doesn't find is missing or only
    /// never registered, so this also looks in the bundle
    /// ([`Status::of_agent`]).
    #[must_use]
    #[expect(
        unsafe_code,
        reason = "objc2 marks the SMAppService constructor unsafe; it copies the filename"
    )]
    pub fn new(plist: &str) -> Self {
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
    /// What the system says about the agent now.
    #[expect(
        unsafe_code,
        reason = "objc2 marks the SMAppService status accessor unsafe; it takes no input"
    )]
    fn status(&self) -> Status {
        // SAFETY: `service` is retained and the accessor takes no arguments.
        let status = match unsafe { self.service.status() } {
            SMAppServiceStatus::Enabled => Status::Enabled,
            SMAppServiceStatus::RequiresApproval => Status::RequiresApproval,
            SMAppServiceStatus::NotFound => Status::NotFound,
            _ => Status::NotRegistered,
        };
        status.of_agent(self.carried)
    }

    /// Registers the agent; one registered already is left as it is.
    ///
    /// # Errors
    ///
    /// What the system refused.
    #[expect(
        unsafe_code,
        reason = "objc2 marks SMAppService registration unsafe; the retained service owns its input"
    )]
    fn register(&self) -> Result<(), Refusal> {
        // SAFETY: `service` is retained and the method takes no arguments.
        match unsafe { self.service.registerAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) if u32::try_from(error.code()) == Ok(kSMErrorAlreadyRegistered) => Ok(()),
            Err(error) => Err(refusal(&error)),
        }
    }

    /// Unregisters the agent; one the system no longer has is done.
    ///
    /// # Errors
    ///
    /// What the system refused.
    #[expect(
        unsafe_code,
        reason = "objc2 marks SMAppService unregistration unsafe; the retained service owns its input"
    )]
    fn unregister(&self) -> Result<(), Refusal> {
        // SAFETY: `service` is retained and the method takes no arguments.
        match unsafe { self.service.unregisterAndReturnError() } {
            Ok(()) => Ok(()),
            Err(error) => unregister_result(refusal(&error)),
        }
    }
}

#[cfg(target_os = "macos")]
impl Registration for crate::login::main_app::MainApp {
    /// What the system says about the login item now.
    fn status(&self) -> Status {
        use crate::login::main_app::{MainApp, Status as Item};

        match MainApp::status(self) {
            Item::NotRegistered => Status::NotRegistered,
            Item::Enabled => Status::Enabled,
            Item::RequiresApproval => Status::RequiresApproval,
            Item::NotFound => Status::NotFound,
        }
    }

    /// Registers the login item.
    ///
    /// # Errors
    ///
    /// What the system refused, with no code.
    fn register(&self) -> Result<(), Refusal> {
        crate::login::main_app::MainApp::register(self).map_err(|said| Refusal { code: None, said })
    }

    /// Unregisters the login item.
    ///
    /// # Errors
    ///
    /// What the system refused, with no code.
    fn unregister(&self) -> Result<(), Refusal> {
        crate::login::main_app::MainApp::unregister(self)
            .map_err(|said| Refusal { code: None, said })
    }
}

/// What unregistering answers when the system refused with `refusal`.
///
/// Unregistering is idempotent: another client may have removed a stale
/// enabled registration after this client read its status.
///
/// # Errors
///
/// `refusal`, unless it says the job is already gone.
#[cfg(any(target_os = "macos", test))]
fn unregister_result(refusal: Refusal) -> Result<(), Refusal> {
    let gone = refusal
        .code
        .is_some_and(|code| u32::try_from(code) == Ok(JOB_NOT_FOUND));
    if gone { Ok(()) } else { Err(refusal) }
}

/// `error` as a [`Refusal`], with its code when `SMAppService` raised it.
#[cfg(target_os = "macos")]
#[expect(
    unsafe_code,
    reason = "objc2 reads SMAppService's error domain from an extern static"
)]
fn refusal(error: &NSError) -> Refusal {
    // SAFETY: the framework defines the constant, which never changes once
    // the process has loaded it.
    let domain = unsafe { SMAppServiceErrorDomain };
    let ours = error.domain().to_string() == domain.to_string();
    Refusal {
        code: ours.then(|| error.code()),
        said: error.localizedDescription().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::{
        Agent, AgentError, Identity, Launchctl, Refusal, Registration, Status, unregister_result,
    };

    const NONE: [&str; 0] = [];
    const PROGRAM: &str = "/Applications/Ensemblr.app/Contents/MacOS/ensemblr-daemon";

    #[derive(Debug)]
    struct Fake {
        status: Status,
        calls: Rc<RefCell<Vec<&'static str>>>,
    }

    impl Registration for Fake {
        /// The status this fake was made with.
        fn status(&self) -> Status {
            self.status
        }

        /// Records a registration and succeeds.
        fn register(&self) -> Result<(), Refusal> {
            self.calls.borrow_mut().push("register");
            Ok(())
        }

        /// Records an unregistration and succeeds.
        fn unregister(&self) -> Result<(), Refusal> {
            self.calls.borrow_mut().push("unregister");
            Ok(())
        }
    }

    /// `app_id`'s agent, whose registration has `status`, and the calls made
    /// on that registration.
    fn agent(app_id: &str, status: Status) -> (Agent, Rc<RefCell<Vec<&'static str>>>) {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let registration = Box::new(Fake {
            status,
            calls: Rc::clone(&calls),
        });
        (
            Agent::new(501, Identity::new(app_id), PROGRAM.to_owned(), registration),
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

    /// Starts or restarts an agent through a given `launchctl`.
    type Act = fn(&Agent, Launchctl<'_>) -> Result<(), AgentError>;

    /// Runs `act` on `agent` against a launchctl that has loaded nothing, or
    /// an agent it describes as `loaded`, and answers the outcome and what
    /// `launchctl` was asked.
    fn asked_to(
        act: Act,
        agent: &Agent,
        loaded: Option<&str>,
    ) -> (Result<(), AgentError>, Vec<String>) {
        let mut calls = Vec::new();
        let outcome = act(agent, &mut |arguments| {
            calls.push(arguments.join(" "));
            match (arguments[0], loaded) {
                ("print", None) => Err("not loaded".to_owned()),
                ("print", Some(program)) => Ok(printed(program)),
                _ => Ok(String::new()),
            }
        });
        (outcome, calls)
    }

    /// [`asked_to`] for a start of `agent`, with `loaded` as what `launchctl`
    /// says is loaded.
    fn asked(agent: &Agent, loaded: Option<&str>) -> (Result<(), AgentError>, Vec<String>) {
        asked_to(Agent::start_with, agent, loaded)
    }

    #[test]
    fn the_app_gets_its_agent_identity() {
        let identity = Identity::new("dev.ensemblr.app");
        assert_eq!(identity.label(), "dev.ensemblr.app.daemon");
        assert_eq!(identity.plist(), "dev.ensemblr.app.daemon.plist");
    }

    #[test]
    fn a_loaded_agent_is_kickstarted() {
        let (agent, registrations) = agent("dev.ensemblr.app", Status::Enabled);

        let (outcome, calls) = asked(&agent, Some(PROGRAM));

        outcome.unwrap();
        assert_eq!(
            calls,
            [
                "print gui/501/dev.ensemblr.app.daemon",
                "kickstart gui/501/dev.ensemblr.app.daemon",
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
            let (agent, registrations) = agent("dev.ensemblr.app", Status::Enabled);

            let (outcome, calls) = asked(&agent, Some(stale));

            outcome.unwrap();
            assert_eq!(
                calls,
                [
                    "print gui/501/dev.ensemblr.app.daemon",
                    "bootout gui/501/dev.ensemblr.app.daemon",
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
            let (agent, registrations) = agent("dev.ensemblr.app", status);

            let (outcome, launchctl) = asked(&agent, None);

            outcome.unwrap();
            assert_eq!(*registrations.borrow(), expected);
            assert_eq!(launchctl, ["print gui/501/dev.ensemblr.app.daemon"]);
        }
    }

    #[test]
    fn an_agent_that_cannot_be_registered_explains_why() {
        for (status, reason) in [
            (Status::RequiresApproval, "Login Items"),
            (Status::NotFound, "doesn't carry"),
        ] {
            let (agent, registrations) = agent("dev.ensemblr.app", status);
            let (outcome, _) = asked(&agent, None);

            assert!(outcome.unwrap_err().to_string().contains(reason));
            assert_eq!(*registrations.borrow(), NONE);
        }
    }

    #[test]
    fn a_restart_kills_the_daemon_of_this_copy_and_registers_past_another() {
        let (loaded, registrations) = agent("dev.ensemblr.app", Status::Enabled);

        let (outcome, calls) = asked_to(Agent::restart_with, &loaded, Some(PROGRAM));

        outcome.unwrap();
        assert_eq!(calls[1], "kickstart -k gui/501/dev.ensemblr.app.daemon");
        assert_eq!(*registrations.borrow(), NONE);

        let (stale, registrations) = agent("dev.ensemblr.app", Status::Enabled);

        let (outcome, calls) = asked_to(Agent::restart_with, &stale, Some("/elsewhere"));

        outcome.unwrap();
        assert_eq!(calls[1], "bootout gui/501/dev.ensemblr.app.daemon");
        assert_eq!(*registrations.borrow(), ["unregister", "register"]);
    }

    #[test]
    fn a_stale_enabled_status_survives_another_clients_unregister() {
        /// A refusal with `code` that says `said`.
        fn refusal(code: isize, said: &str) -> Refusal {
            Refusal {
                code: Some(code),
                said: said.to_owned(),
            }
        }

        assert_eq!(unregister_result(refusal(6, "job missing")), Ok(()));
        assert_eq!(
            unregister_result(refusal(3, "bad signature")),
            Err(refusal(3, "bad signature"))
        );
    }

    #[test]
    fn an_agent_the_app_carries_but_macos_doesnt_know_yet_reads_as_unregistered() {
        assert_eq!(Status::NotFound.of_agent(true), Status::NotRegistered);
    }

    #[test]
    fn an_agent_the_app_doesnt_carry_stays_not_found() {
        assert_eq!(Status::NotFound.of_agent(false), Status::NotFound);
    }

    #[test]
    fn what_macos_says_of_a_registered_agent_stands() {
        for status in [
            Status::NotRegistered,
            Status::Enabled,
            Status::RequiresApproval,
        ] {
            assert_eq!(status.of_agent(true), status);
            assert_eq!(status.of_agent(false), status);
        }
    }
}
