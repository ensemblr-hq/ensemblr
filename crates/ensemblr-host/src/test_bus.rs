//! A private session bus for the tests that talk D-Bus, so they never touch
//! the developer's own session.
//!
//! It needs `dbus-daemon`, which `nix develop` provides. Without it a test
//! prints why and returns, unless `CONCIERGE_REQUIRE_DBUS` is set, as it
//! should be wherever the tests must not be skipped.

#![expect(
    clippy::expect_used,
    reason = "a broken fixture should fail the test that uses it"
)]

use std::env;
use std::io::{BufRead as _, BufReader};
use std::process::{Child, Command, Stdio};

use zbus::Connection;
use zbus::connection::Builder;

/// What makes a missing `dbus-daemon` fail the test instead of skipping it.
const REQUIRE: &str = "CONCIERGE_REQUIRE_DBUS";

/// A `dbus-daemon --session` of its own, stopped when dropped.
#[derive(Debug)]
pub struct PrivateBus {
    daemon: Child,
    address: String,
}

impl PrivateBus {
    /// Starts a bus, or says why not and returns `None`.
    ///
    /// # Panics
    ///
    /// When `dbus-daemon` can't be started and `CONCIERGE_REQUIRE_DBUS` is
    /// set, or it prints no address.
    #[must_use]
    pub fn start() -> Option<Self> {
        let started = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .spawn();
        let mut daemon = match started {
            Ok(daemon) => daemon,
            Err(error) if env::var_os(REQUIRE).is_none() => {
                eprintln!("skipped: dbus-daemon can't be started ({error}); set {REQUIRE} to fail");
                return None;
            }
            Err(error) => panic!("dbus-daemon can't be started: {error}"),
        };
        let stdout = daemon.stdout.take().expect("the daemon's stdout is piped");
        let mut address = String::new();
        BufReader::new(stdout)
            .read_line(&mut address)
            .expect("the daemon prints its address");
        let address = address.trim().to_owned();
        assert!(!address.is_empty(), "dbus-daemon printed no address");
        Some(Self { daemon, address })
    }

    /// The bus's address, to connect to it by hand.
    #[must_use]
    pub fn address(&self) -> &str {
        &self.address
    }

    /// A new connection to this bus.
    ///
    /// # Panics
    ///
    /// When the bus refuses it.
    pub async fn connect(&self) -> Connection {
        Builder::address(self.address.as_str())
            .expect("the daemon printed a usable address")
            .build()
            .await
            .expect("the private bus accepts a connection")
    }
}

impl Drop for PrivateBus {
    /// Stops the bus and waits for it to end.
    fn drop(&mut self) {
        let _killed = self.daemon.kill();
        let _reaped = self.daemon.wait();
    }
}
