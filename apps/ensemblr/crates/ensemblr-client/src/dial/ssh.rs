//! The SSH route (ADR 0193): the system's `ssh` running the other Machine's
//! `ensemblr daemon pipe`. Part B3 builds [`SshDial::dial`]; this file holds
//! the types its callers code against.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{Dial, DialError, Dialing};

/// Where to log in: what the user typed in the Add Environment dialog.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshTarget {
    /// A host name, an address, or an alias from the user's `~/.ssh/config`.
    pub host: String,
    /// The user to log in as; `None` lets `ssh` decide.
    pub user: Option<String>,
    /// The port; `None` is `ssh`'s default.
    pub port: Option<u16>,
    /// `-i <file>`; `None` lets `ssh` pick, from the agent or its config.
    pub identity: Option<PathBuf>,
}

impl SshTarget {
    /// `ssh://user@host:port`, as the Environments list shows it.
    #[must_use]
    pub fn describe(&self) -> String {
        let user = self
            .user
            .as_ref()
            .map(|user| format!("{user}@"))
            .unwrap_or_default();
        let port = self.port.map(|port| format!(":{port}")).unwrap_or_default();
        format!("ssh://{user}{}{port}", self.host)
    }
}

/// The askpass `ssh` runs: this app's own executable with one variable set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Askpass {
    /// The program `SSH_ASKPASS` names.
    pub program: PathBuf,
    /// The channel's askpass variable and its value, `<socket>\t<token>`.
    pub variable: (String, String),
}

/// Reaches a daemon on another Machine through the system's `ssh` running
/// `ensemblr daemon pipe` there (ADR 0193).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshDial {
    /// Where to log in.
    pub target: SshTarget,
    /// The remote command; `None` is the default script.
    pub command: Option<String>,
    /// How `ssh` asks for a password or passphrase; `None` lets `ssh` fail
    /// instead of asking.
    pub askpass: Option<Askpass>,
    /// `-F <file>`: tests only. Production never passes it.
    pub config_file: Option<PathBuf>,
    /// Extra `-o` options: tests only (`UserKnownHostsFile`,
    /// `IdentitiesOnly`, `IdentityAgent=none`).
    pub options: Vec<String>,
    /// The folder the `ControlPath` sockets go in, `<run>/ssh`.
    pub control_dir: PathBuf,
}

impl Dial for SshDial {
    fn dial(&self) -> Dialing<'_> {
        // Part B3 replaces this body: spawn `ssh`, read the banner, hand
        // out the child's stdout and stdin.
        Box::pin(async move {
            Err(DialError::Ssh {
                target: self.target.describe(),
                status: None,
                stderr: "the SSH route is not built yet".to_owned(),
            })
        })
    }

    fn describe(&self) -> String {
        self.target.describe()
    }
}
