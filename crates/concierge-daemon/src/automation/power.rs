//! Login and wake, from the operating system (ADR 0021).
//!
//! A login token names the user's login session: on Linux the boot id and
//! the time logind says the user's sessions began, as `<boot id>/<time>`.
//! A daemon that restarts inside the same login reads the same token, so
//! only a new login fires the login-or-wake Trigger. When logind's half is
//! missing from either token, [`same_login`] compares the boot ids alone.
//! Wake comes from logind's `PrepareForSleep` signal on the system bus.
//!
//! On macOS the token is the boot session's UUID, `kern.bootsessionuuid`,
//! with an empty login half, `<uuid>/`: there is no logind to say when the
//! login began, so a reboot is a login and a daemon restart isn't. Sleep
//! and wake come from `IOKit`'s system power notifications, on a thread that
//! runs a run loop for them; it lets every sleep go ahead at once.

use tokio::sync::broadcast;

use super::clock::PowerEvent;

/// Whether two login tokens name the same login.
///
/// Tokens are `<boot id>/<logind time>`. A token whose logind half is empty
/// (logind didn't answer in time, or isn't there) can't say when the login
/// began, so against it only the boot ids are compared: a restart in the
/// same boot isn't a new login, and a reboot is. Comparing the whole token
/// would call every daemon restart a login whenever logind is slow once.
pub(super) fn same_login(last: &str, now: &str) -> bool {
    let (last_boot, last_since) = last.split_once('/').unwrap_or((last, ""));
    let (boot, since) = now.split_once('/').unwrap_or((now, ""));
    if last_boot != boot {
        return false;
    }
    last_since.is_empty() || since.is_empty() || last_since == since
}

/// The token of the login this daemon runs in, or `None` when nothing
/// says which login it is.
pub(super) async fn login_token() -> Option<String> {
    platform::login_token().await
}

/// Sends a [`PowerEvent`] to `events` each time the machine suspends or
/// wakes, until the bus goes away.
///
/// # Errors
///
/// Why the machine's power management can't be watched, in words a person
/// can read.
pub(super) async fn watch(events: broadcast::Sender<PowerEvent>) -> Result<(), String> {
    platform::watch(events).await
}

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    use futures_util::StreamExt as _;
    use tokio::sync::broadcast;
    use tokio::time::timeout;
    use zbus::zvariant::OwnedObjectPath;
    use zbus::{Connection, Proxy};

    use super::PowerEvent;

    const LOGIND: &str = "org.freedesktop.login1";
    const MANAGER_PATH: &str = "/org/freedesktop/login1";
    const MANAGER: &str = "org.freedesktop.login1.Manager";
    const USER: &str = "org.freedesktop.login1.User";
    const BOOT_ID: &str = "/proc/sys/kernel/random/boot_id";
    /// How long logind gets to answer before the token goes without it.
    const PATIENCE: Duration = Duration::from_secs(5);

    pub(super) async fn login_token() -> Option<String> {
        let boot = match tokio::fs::read_to_string(BOOT_ID).await {
            Ok(boot) => Some(boot.trim().to_owned()),
            Err(error) => {
                tracing::warn!(%error, "couldn't read the boot id");
                None
            }
        };
        let login = match timeout(PATIENCE, user_since()).await {
            Ok(Ok(since)) => Some(since),
            Ok(Err(error)) => {
                tracing::warn!(%error, "couldn't ask logind when this login began; a reboot still counts as a login");
                None
            }
            Err(_) => {
                tracing::warn!(
                    "logind didn't say when this login began; a reboot still counts as a login"
                );
                None
            }
        };
        match (boot, login) {
            (None, None) => None,
            (boot, login) => Some(format!(
                "{}/{}",
                boot.unwrap_or_default(),
                login.map(|since| since.to_string()).unwrap_or_default()
            )),
        }
    }

    /// When logind says this user's sessions began, in microseconds.
    async fn user_since() -> zbus::Result<u64> {
        let connection = Connection::system().await?;
        let manager = Proxy::new(&connection, LOGIND, MANAGER_PATH, MANAGER).await?;
        let uid = rustix::process::getuid().as_raw();
        let user: OwnedObjectPath = manager.call("GetUser", &(uid,)).await?;
        let user = Proxy::new(&connection, LOGIND, user, USER).await?;
        user.get_property::<u64>("Timestamp").await
    }

    pub(super) async fn watch(events: broadcast::Sender<PowerEvent>) -> Result<(), String> {
        let describe =
            |error: zbus::Error| format!("Concierge can't hear the machine wake: {error}.");
        let connection = Connection::system().await.map_err(describe)?;
        let manager = Proxy::new(&connection, LOGIND, MANAGER_PATH, MANAGER)
            .await
            .map_err(describe)?;
        let mut signals = manager
            .receive_signal("PrepareForSleep")
            .await
            .map_err(describe)?;
        tracing::info!("listening for suspend and wake");
        while let Some(signal) = signals.next().await {
            match signal.body().deserialize::<bool>() {
                Ok(sleeping) => {
                    let event = if sleeping {
                        PowerEvent::Sleeping
                    } else {
                        PowerEvent::Woke
                    };
                    // Nobody receiving means the engine stopped.
                    if events.send(event).is_err() {
                        return Ok(());
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "logind sent a PrepareForSleep it couldn't read");
                }
            }
        }
        Err("Concierge stopped hearing the machine wake: the system bus went away.".to_owned())
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::cell::Cell;
    use std::ffi::{CStr, c_void};
    use std::future::{Ready, ready};
    use std::time::Duration;

    use tokio::sync::{broadcast, oneshot};

    use super::PowerEvent;

    /// `mach_port_t`, which `io_connect_t` and `io_object_t` are.
    type MachPort = u32;
    type NotificationPort = *mut c_void;
    type RunLoop = *mut c_void;
    type RunLoopSource = *mut c_void;
    type CfString = *const c_void;
    /// `IOServiceInterestCallback`.
    type InterestCallback = extern "C" fn(*mut c_void, MachPort, u32, *mut c_void);

    // `iokit_common_msg(…)` from IOKit's `IOMessage.h`.
    const CAN_SYSTEM_SLEEP: u32 = 0xE000_0270;
    const SYSTEM_WILL_SLEEP: u32 = 0xE000_0280;
    const SYSTEM_HAS_POWERED_ON: u32 = 0xE000_0300;

    /// `kCFRunLoopRunFinished`: the run loop has no sources left.
    const RUN_FINISHED: i32 = 1;

    /// How often the thread looks whether anyone still listens.
    const CHECK_EVERY: Duration = Duration::from_secs(5);

    #[expect(
        unsafe_code,
        reason = "IOKit's power notifications have no safe binding"
    )]
    #[link(name = "IOKit", kind = "framework")]
    unsafe extern "C" {
        fn IORegisterForSystemPower(
            refcon: *mut c_void,
            port: *mut NotificationPort,
            callback: InterestCallback,
            notifier: *mut MachPort,
        ) -> MachPort;
        fn IODeregisterForSystemPower(notifier: *mut MachPort) -> i32;
        fn IOAllowPowerChange(root: MachPort, notification: isize) -> i32;
        fn IOServiceClose(connection: MachPort) -> i32;
        fn IONotificationPortGetRunLoopSource(port: NotificationPort) -> RunLoopSource;
        fn IONotificationPortDestroy(port: NotificationPort);
    }

    #[expect(unsafe_code, reason = "CoreFoundation's run loop has no safe binding")]
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        #[link_name = "kCFRunLoopDefaultMode"]
        static DEFAULT_MODE: CfString;
        fn CFRunLoopGetCurrent() -> RunLoop;
        fn CFRunLoopAddSource(run_loop: RunLoop, source: RunLoopSource, mode: CfString);
        fn CFRunLoopRemoveSource(run_loop: RunLoop, source: RunLoopSource, mode: CfString);
        fn CFRunLoopRunInMode(mode: CfString, seconds: f64, return_after_source: u8) -> i32;
    }

    /// What the power callback works with, on the watching thread's stack.
    struct Context {
        events: broadcast::Sender<PowerEvent>,
        /// The root power domain's connection, which allows a sleep.
        root: Cell<MachPort>,
    }

    pub(super) fn login_token() -> Ready<Option<String>> {
        let token = boot_session().map(|session| format!("{session}/"));
        if token.is_none() {
            tracing::warn!("couldn't read the boot session; every daemon start counts as a login");
        }
        ready(token)
    }

    /// `kern.bootsessionuuid`: a UUID that changes with every boot.
    #[expect(unsafe_code, reason = "sysctlbyname has no safe binding")]
    fn boot_session() -> Option<String> {
        let mut buffer = [0_u8; 64];
        let mut length = buffer.len();
        // SAFETY: the name is NUL-terminated, `buffer` is writable for
        // `length` bytes, and no new value is set.
        let status = unsafe {
            libc::sysctlbyname(
                c"kern.bootsessionuuid".as_ptr(),
                buffer.as_mut_ptr().cast(),
                &raw mut length,
                std::ptr::null_mut(),
                0,
            )
        };
        if status != 0 {
            return None;
        }
        let session = CStr::from_bytes_until_nul(buffer.get(..length)?).ok()?;
        let session = session.to_str().ok()?.trim();
        (!session.is_empty()).then(|| session.to_owned())
    }

    pub(super) async fn watch(events: broadcast::Sender<PowerEvent>) -> Result<(), String> {
        let (done, finished) = oneshot::channel();
        std::thread::Builder::new()
            .name("concierge-power".to_owned())
            .spawn(move || {
                let _sent = done.send(run(&events));
            })
            .map_err(|error| format!("Concierge can't hear the machine wake: {error}."))?;
        finished
            .await
            .unwrap_or_else(|_| Err("Concierge stopped hearing the machine wake.".to_owned()))
    }

    /// Registers for power notifications and runs this thread's run loop
    /// until nobody receives `events` any more.
    #[expect(unsafe_code, reason = "registers with IOKit and runs a CFRunLoop")]
    fn run(events: &broadcast::Sender<PowerEvent>) -> Result<(), String> {
        let context = Context {
            events: events.clone(),
            root: Cell::new(0),
        };
        let mut port: NotificationPort = std::ptr::null_mut();
        let mut notifier: MachPort = 0;
        // SAFETY: `context` outlives the registration, which ends below
        // before it goes; the out-pointers are live locals.
        let root = unsafe {
            IORegisterForSystemPower(
                (&raw const context).cast_mut().cast(),
                &raw mut port,
                on_power,
                &raw mut notifier,
            )
        };
        if root == 0 {
            return Err(
                "Concierge can't hear the machine wake: IOKit refused its power notifications."
                    .to_owned(),
            );
        }
        // The callback runs only inside the run loop below, on this thread.
        context.root.set(root);
        // SAFETY: `port` is the notification port IOKit just made, and the
        // run loop is this thread's.
        let (run_loop, source) = unsafe {
            let source = IONotificationPortGetRunLoopSource(port);
            let run_loop = CFRunLoopGetCurrent();
            CFRunLoopAddSource(run_loop, source, DEFAULT_MODE);
            (run_loop, source)
        };
        tracing::info!("listening for sleep and wake");
        let mut outcome = Ok(());
        while events.receiver_count() > 0 {
            // SAFETY: runs this thread's run loop, which holds the source.
            let result = unsafe { CFRunLoopRunInMode(DEFAULT_MODE, CHECK_EVERY.as_secs_f64(), 0) };
            if result == RUN_FINISHED {
                outcome = Err(
                    "Concierge stopped hearing the machine wake: its run loop ended.".to_owned(),
                );
                break;
            }
        }
        // SAFETY: each of these came from the registration above and is
        // released once; the callback can't run after the source is gone.
        unsafe {
            CFRunLoopRemoveSource(run_loop, source, DEFAULT_MODE);
            IODeregisterForSystemPower(&raw mut notifier);
            IOServiceClose(root);
            IONotificationPortDestroy(port);
        }
        outcome
    }

    /// `IOKit`'s power callback: tells the engine, and lets every sleep go
    /// ahead, since `IOKit` waits for an answer before it sleeps.
    #[expect(unsafe_code, reason = "reads the context IOKit hands back")]
    extern "C" fn on_power(
        refcon: *mut c_void,
        _service: MachPort,
        message: u32,
        argument: *mut c_void,
    ) {
        // SAFETY: `refcon` is the `Context` `run` registered, alive until it
        // deregisters, and this runs on its thread inside its run loop.
        let context = unsafe { &*refcon.cast::<Context>() };
        let event = match message {
            SYSTEM_WILL_SLEEP => Some(PowerEvent::Sleeping),
            SYSTEM_HAS_POWERED_ON => Some(PowerEvent::Woke),
            _ => None,
        };
        // Nobody receiving means the engine stopped; the run loop notices.
        if let Some(event) = event {
            let _sent = context.events.send(event);
        }
        if matches!(message, CAN_SYSTEM_SLEEP | SYSTEM_WILL_SLEEP) {
            // SAFETY: `root` is the live connection from the registration,
            // and `argument` is the notification id IOKit passed with it.
            unsafe {
                IOAllowPowerChange(context.root.get(), argument as isize);
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod platform {
    use std::future::{Ready, ready};

    use tokio::sync::broadcast;

    use super::PowerEvent;

    pub(super) fn login_token() -> Ready<Option<String>> {
        ready(None)
    }

    pub(super) fn watch(_events: broadcast::Sender<PowerEvent>) -> Ready<Result<(), String>> {
        ready(Err(
            "Concierge can't hear the machine wake on this system yet.".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::same_login;

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn on_macos_the_token_is_the_boot_session_alone() {
        let token = super::login_token().await.unwrap();

        assert_eq!(token.len(), 37, "{token}");
        assert!(token.ends_with('/'), "{token}");
        assert_eq!(super::login_token().await, Some(token));
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn on_macos_watching_registers_with_iokit_and_stops_when_nobody_listens() {
        use std::time::Duration;

        let (events, received) = tokio::sync::broadcast::channel(4);
        let watching = tokio::spawn(super::watch(events));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(!watching.is_finished());

        drop(received);
        let outcome = tokio::time::timeout(Duration::from_secs(15), watching)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(outcome, Ok(()));
    }

    #[test]
    fn the_same_boot_and_login_time_is_the_same_login() {
        assert!(same_login("boot-1/100", "boot-1/100"));
        assert!(!same_login("boot-1/100", "boot-1/200"));
    }

    #[test]
    fn a_new_boot_is_a_new_login_whatever_logind_says() {
        assert!(!same_login("boot-1/100", "boot-2/100"));
        assert!(!same_login("boot-1/", "boot-2/"));
        assert!(!same_login("boot-1/100", "boot-2/"));
    }

    #[test]
    fn without_logind_on_either_side_only_the_boot_counts() {
        assert!(same_login("boot-1/100", "boot-1/"));
        assert!(same_login("boot-1/", "boot-1/100"));
        assert!(same_login("boot-1/", "boot-1/"));
        assert!(same_login("boot-1", "boot-1/100"));
    }
}
