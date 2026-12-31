//! What the daemon says about itself and this machine, for the Settings
//! screen's Diagnostics and for bug reports (ADR 0040).
//!
//! It carries paths, versions and the `PATH` `claude` runs with, and no
//! other environment value: a report copied from it goes into bug reports.

use std::path::PathBuf;

use concierge_core::Harness;
use serde::{Deserialize, Serialize};

use crate::claude::{ClaudeCheck, SignInProgress};
use crate::fix::Fixes;
use crate::grant::GrantStatus;
use crate::wire;

/// The daemon, the user's `claude`, `codex` and `pi`, and what this machine
/// supports, as the daemon found them when asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostics {
    /// The daemon's version (`0.1.0`).
    pub version: String,
    /// The daemon's process id.
    pub pid: u32,
    /// When the daemon started, in milliseconds since the Unix epoch.
    pub started: u64,
    /// The socket the daemon listens on.
    pub socket: PathBuf,
    /// Where the daemon's log goes.
    pub log: LogSink,
    /// The `claude` the daemon runs, checked as the setup screen checks
    /// it, without the account's email and organization: a report goes
    /// into bug reports.
    pub claude: ClaudeCheck,
    /// Codex, Pi and Muse Code, the optional Harnesses, in that order, whether
    /// or not this Machine has them (ADR 0087, ADR 0089, ADR 0324).
    pub harnesses: Vec<HarnessCheck>,
    /// The `PATH` the daemon hands `claude`: the login shell's (ADR 0013),
    /// or `None` when it couldn't read one and `claude` gets the daemon's
    /// own.
    pub path: Option<String>,
    /// Whether Tasks below Full access can run here: bubblewrap and user
    /// namespaces (ADR 0016).
    pub sandbox: Support,
    /// Whether each Grant can work on this machine.
    pub grants: Vec<GrantStatus>,
    /// Where the history, the Projects and the Scratch live, and how much
    /// space each takes.
    pub storage: Vec<StorageUsage>,
}

/// What the Setup screen reads: every Harness the daemon checks, so one
/// answer says whether any of them can run Tasks (ADR 0050, ADR 0200).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupCheck {
    /// The user's `claude`, with who it is signed in as.
    pub claude: ClaudeCheck,
    /// Codex, Pi and Muse Code, in that order, whether or not this Machine has them.
    pub harnesses: Vec<HarnessCheck>,
}

/// What the daemon found out about the user's `codex`, `pi` or `muse`, the way it
/// checks `claude` for [`ClaudeCheck`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HarnessCheck {
    /// Codex, Pi or Muse Code.
    #[serde(with = "wire::harness")]
    pub harness: Harness,
    /// Whether it can run Tasks here.
    pub status: HarnessStatus,
    /// The program the daemon runs, or `None` when it found none.
    pub program: Option<PathBuf>,
    /// What `--version` said, or `None` when it said nothing usable.
    pub version: Option<String>,
    /// The oldest version Concierge supports.
    pub oldest_supported: String,
    /// Whether `version` is older than `oldest_supported`.
    pub outdated: bool,
    /// The sign-in the daemon started, while it waits for the user or once
    /// it failed, as for [`ClaudeCheck::sign_in`]. Only Codex has one to
    /// start (ADR 0199).
    pub sign_in: Option<SignInProgress>,
    /// Installing it from here, and the Install the daemon started, as for
    /// [`ClaudeCheck::fixes`].
    #[serde(default)]
    pub fixes: Fixes,
    /// The daemon started without this Harness, has found it, and restarts
    /// as soon as no Task is busy to run Tasks with it, as for
    /// [`ClaudeCheck::restarting`].
    pub restarting: bool,
}

/// Whether Codex, Pi or Muse Code can run Tasks on this Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum HarnessStatus {
    /// Installed and signed in: `codex login status` says so, or Pi offers
    /// models from at least one of its providers.
    Ready,
    /// Installed, but not signed in.
    LoggedOut,
    /// Not on this Machine.
    Missing,
    /// It didn't say.
    Unknown {
        /// Why, in words a person can act on.
        message: String,
    },
}

/// Whether something this machine needs is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Support {
    /// It works.
    Available {
        /// What provides it, such as the `bwrap` the sandbox runs.
        detail: Option<String>,
    },
    /// It doesn't.
    Unavailable {
        /// Why, in words a person can act on.
        reason: String,
    },
}

/// One of the places the daemon keeps things, and its size.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageUsage {
    /// What it holds.
    pub kind: StorageKind,
    /// Where it is.
    pub path: PathBuf,
    /// How many bytes its files take, or `None` when the daemon couldn't
    /// measure it.
    pub bytes: Option<u64>,
}

/// What a place the daemon keeps holds (ADR 0006, ADR 0007).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageKind {
    /// The history database, with its write-ahead log.
    Database,
    /// Every Project's directory.
    Projects,
    /// Every Task's Scratch.
    Scratch,
}

/// Where the daemon writes its log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "to", rename_all = "snake_case")]
pub enum LogSink {
    /// The systemd journal, under this syslog identifier.
    Journal {
        /// The identifier, `concierge-daemon`.
        identifier: String,
    },
    /// This file, which `CONCIERGE_LOG_FILE` named: on macOS,
    /// `~/Library/Logs/Concierge/daemon.log`.
    File {
        /// The file's absolute path.
        path: PathBuf,
    },
    /// Its standard error, wherever whoever started it sent that.
    Stderr,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_core::{Grant, Harness};
    use serde_json::json;

    use super::{
        Diagnostics, HarnessCheck, HarnessStatus, LogSink, StorageKind, StorageUsage, Support,
    };
    use crate::claude::{ClaudeCheck, ClaudeStatus};
    use crate::grant::{GrantAvailability, GrantStatus};
    use crate::message::{ClientFrame, RequestId};
    use crate::request::Request;
    use crate::response::Response;

    fn diagnostics() -> Diagnostics {
        Diagnostics {
            version: "0.1.0".to_owned(),
            pid: 4242,
            started: 1_760_000_000_000,
            socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
            log: LogSink::Journal {
                identifier: "concierge-daemon".to_owned(),
            },
            claude: ClaudeCheck {
                status: ClaudeStatus::Ready,
                program: Some(PathBuf::from("/home/u/.local/bin/claude")),
                version: Some("2.1.0".to_owned()),
                oldest_supported: "2.1.290".to_owned(),
                outdated: true,
                account: None,
                sign_in: None,
                fixes: crate::Fixes::default(),
                restarting: false,
            },
            harnesses: vec![
                HarnessCheck {
                    harness: Harness::Codex,
                    status: HarnessStatus::LoggedOut,
                    program: Some(PathBuf::from("/home/u/.local/bin/codex")),
                    version: Some("0.163.0".to_owned()),
                    oldest_supported: "0.163.0".to_owned(),
                    outdated: false,
                    sign_in: None,
                    fixes: crate::Fixes::default(),
                    restarting: false,
                },
                HarnessCheck {
                    harness: Harness::Pi,
                    status: HarnessStatus::Missing,
                    program: None,
                    version: None,
                    oldest_supported: "1.3.0".to_owned(),
                    outdated: false,
                    sign_in: None,
                    fixes: crate::Fixes::default(),
                    restarting: false,
                },
            ],
            path: Some("/home/u/.local/bin:/usr/bin".to_owned()),
            sandbox: Support::Unavailable {
                reason: "bwrap isn't installed".to_owned(),
            },
            grants: vec![GrantStatus {
                grant: Grant::ComputerUse,
                availability: GrantAvailability::Available,
            }],
            storage: vec![StorageUsage {
                kind: StorageKind::Scratch,
                path: PathBuf::from("/home/u/.local/share/concierge/scratch"),
                bytes: None,
            }],
        }
    }

    #[test]
    fn the_diagnostics_answer_survives_the_wire() {
        let answer = Response::Diagnostics {
            diagnostics: Box::new(diagnostics()),
        };
        let json = serde_json::to_value(&answer).unwrap();
        assert_eq!(json["type"], json!("diagnostics"));
        assert_eq!(
            json["diagnostics"]["log"],
            json!({"to": "journal", "identifier": "concierge-daemon"})
        );
        assert_eq!(
            json["diagnostics"]["sandbox"],
            json!({"state": "unavailable", "reason": "bwrap isn't installed"})
        );
        assert_eq!(json["diagnostics"]["storage"][0]["kind"], json!("scratch"));
        assert_eq!(
            json["diagnostics"]["harnesses"][0],
            json!({
                "harness": "codex",
                "status": {"state": "logged_out"},
                "program": "/home/u/.local/bin/codex",
                "version": "0.163.0",
                "oldest_supported": "0.163.0",
                "outdated": false,
                "sign_in": null,
                "fixes": {"install_ways": [], "install": null},
                "restarting": false,
            })
        );
        assert_eq!(
            json["diagnostics"]["harnesses"][1]["status"],
            json!({"state": "missing"})
        );
        let back: Response = serde_json::from_value(json).unwrap();
        assert_eq!(back, answer);
    }

    #[test]
    fn a_log_file_goes_by_its_path() {
        let log = LogSink::File {
            path: PathBuf::from("/Users/u/Library/Logs/Concierge/daemon.log"),
        };

        let json = serde_json::to_value(&log).unwrap();

        assert_eq!(
            json,
            json!({"to": "file", "path": "/Users/u/Library/Logs/Concierge/daemon.log"})
        );
        assert_eq!(serde_json::from_value::<LogSink>(json).unwrap(), log);
    }

    #[test]
    fn asking_for_diagnostics_names_nothing_else() {
        let frame = ClientFrame {
            id: RequestId(9),
            request: Request::Diagnostics,
        };
        let json = serde_json::to_value(&frame).unwrap();
        assert_eq!(json["request"], json!({"type": "diagnostics"}));
        let back: ClientFrame = serde_json::from_value(json).unwrap();
        assert_eq!(back, frame);
    }
}
