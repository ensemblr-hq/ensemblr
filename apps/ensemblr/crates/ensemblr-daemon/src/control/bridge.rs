//! The Ensemblr Bridge on Ensemblr's side (phase 13, Builder A; ADR 0112,
//! ADR 0124, ADR 0126). Once the control server listens, the daemon writes
//! `control.json` beside its socket with this run's Bridge token, its
//! version and its root ([`file`]); a clean stop removes it before the server stops. The Bridge
//! token's six ops ([`ops`]) list Ensemblr's Projects, mint, release and
//! renew a Concierge Task token for each Concierge Harness process, scoped
//! to the Projects its Task links, grant exact settings permits, and take
//! agents' messages by long poll ([`take`]); `message_concierge` posts to the
//! same mailbox ([`deliver`]), naming the Task that started or last steered the
//! sender's tree ([`started`]). Ensemblr posts there too, by itself, when such
//! a root's turn ends or waits for the user ([`outcome`], ADR 0306).
//! The mailbox and tokens live in memory for the daemon's run, so a restart
//! rotates every token and drops waiting Bridge messages. Failed deliveries
//! become machine-local unread notifications through `control::notifications`
//! (ADR 0252), which survive restarts and are offered to their Task at the next
//! poll (ADR 0307).

mod deliver;
mod file;
mod ops;
mod outcome;
mod started;
mod take;

use std::path::PathBuf;
use std::sync::Mutex;

use ensemblr_bridge::ControlFile;
use ensemblr_control::bridge::Mailbox;

pub(crate) use self::deliver::message_concierge;
pub(crate) use self::ops::run;
#[cfg(test)]
pub(crate) use self::outcome::due;
pub(crate) use self::outcome::{TurnEnd, ended, waiting};
pub(crate) use self::started::{Claim, Started, StartedBy, brief, claim, commit, task_of};
use super::server;
use crate::shared::Shared;
use crate::state::lock;

/// What the Bridge keeps for the daemon's run.
#[derive(Debug, Default)]
pub(crate) struct Bridge {
    /// Where agents' messages wait for Concierge's poll.
    pub(crate) mailbox: Mailbox,
    /// The roots Concierge Tasks started.
    pub(crate) started: Started,
    /// The control file this run wrote, until a clean stop removes it.
    written: Mutex<Option<PathBuf>>,
}

/// The control server listens on `port`: writes the control file with
/// this run's Bridge token. Without it Concierge can't find Ensemblr, and
/// everything else works on.
pub(crate) fn listening_on(shared: &Shared, port: u16) {
    let Some(token) = server::registry(shared).bridge() else {
        tracing::error!("no Bridge token: Concierge can't reach Ensemblr this run");
        return;
    };
    let places = &shared.config.places;
    let path = places.control_file();
    // Concierge reads it as text: a root that isn't UTF-8 can't be named.
    let Some(root) = places.root.to_str() else {
        tracing::error!(root = %places.root.display(), "the root isn't UTF-8: Concierge can't reach Ensemblr this run");
        return;
    };
    let control = ControlFile::new(port, token.hex(), env!("CARGO_PKG_VERSION"), root);
    match file::write(&path, &control) {
        Ok(()) => {
            tracing::info!(path = %path.display(), "the Ensemblr Bridge's control file is written");
            *lock(&shared.control.bridge.written) = Some(path);
        }
        Err(error) => {
            tracing::error!(%error, path = %path.display(), "couldn't write the Ensemblr Bridge's control file");
        }
    }
}

/// The daemon stops: the control file goes, before the server does.
pub(crate) fn stopping(shared: &Shared) {
    if let Some(path) = lock(&shared.control.bridge.written).take() {
        file::remove(&path);
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::Path;

    use ensemblr_bridge::release::{self, Os};
    use ensemblr_core::paths::{Env, Platform, resolve};
    use ensemblr_core::product::Channel;

    /// What Concierge looks for is where Release Ensemblr writes it, on
    /// both platforms: its data directory is the one Concierge takes for
    /// Ensemblr being installed, and its root the one Concierge keeps read
    /// only before Ensemblr names its own.
    #[test]
    fn release_writes_its_control_file_where_concierge_looks_for_it() {
        let home = Path::new("/home/ada");
        for (platform, os) in [(Platform::Linux, Os::Linux), (Platform::Macos, Os::Macos)] {
            for data_home in [None, Some("/data")] {
                let env = Env {
                    home: Some(OsString::from(home)),
                    xdg_runtime_dir: Some(OsString::from("/run/user/1000")),
                    xdg_data_home: data_home.map(OsString::from),
                    ..Env::default()
                };
                let places = resolve(&env, platform, Channel::Release).unwrap();
                assert_eq!(
                    Some(places.control_file()),
                    release::control_file(os, home, Some(OsStr::new("/run/user/1000"))),
                    "{platform:?}"
                );
                assert_eq!(
                    places.data_dir,
                    release::data_dir(os, home, data_home.map(OsStr::new)),
                    "{platform:?} {data_home:?}"
                );
                assert_eq!(places.root, release::root(home), "{platform:?}");
            }
        }
    }
}
