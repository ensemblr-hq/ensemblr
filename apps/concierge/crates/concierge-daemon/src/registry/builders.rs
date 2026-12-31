//! How the daemon configures what every Task's actor shares.

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_codex::CodexBackend;
use ensemblr_harness::TOOL_GATE_HOLD;
use ensemblr_muse::MuseBackend;
use ensemblr_pi::PiBackend;

use super::Shared;
use crate::claude_setup::ClaudeSetup;
use crate::computer_use::Broker;
use crate::config::{ClaudeSearch, InstallSetting};
use crate::connectors::CatalogProbes;
use crate::diagnostics::Process;
use crate::setup_fixes::SetupFixes;

impl Shared {
    /// This stopping a Chat's Harness after `after` with nothing to do, if
    /// that is given.
    #[must_use]
    pub(crate) fn with_chat_idle(self, after: Option<Duration>) -> Self {
        Self {
            chat_idle: after.unwrap_or(self.chat_idle),
            ..self
        }
    }

    /// This refusing a held call after `after`, if that is given, and never
    /// later than [`TOOL_GATE_HOLD`].
    #[must_use]
    pub(crate) fn with_tool_gate_hold(self, after: Option<Duration>) -> Self {
        Self {
            tool_gate_hold: after.map_or(self.tool_gate_hold, |after| after.min(TOOL_GATE_HOLD)),
            ..self
        }
    }

    /// This reading Ensemblr's control file at `file`, if it is given.
    #[must_use]
    pub(crate) fn with_ensemblr(
        self,
        places: crate::ensemblr::EnsemblrPlaces,
        renewal: Option<Duration>,
    ) -> Self {
        let ensemblr = crate::ensemblr::Bridge::load(places, &self.store, renewal);
        Self { ensemblr, ..self }
    }

    /// This waiting `wait` for Ensemblr's Shared memory, if that is given.
    #[must_use]
    pub(crate) fn with_ensemblr_memory_wait(self, wait: Option<Duration>) -> Self {
        Self {
            ensemblr: self.ensemblr.with_memory_wait(wait),
            ..self
        }
    }

    /// This probing Claude Code's MCP servers for the catalog when
    /// `enabled` (ADR 0056).
    #[must_use]
    pub(crate) fn with_catalog_probes(self, enabled: bool) -> Self {
        Self {
            probes: CatalogProbes::new(enabled),
            ..self
        }
    }

    /// This renewing the lease on a turn every `every`, if that is given.
    #[must_use]
    pub(crate) fn with_turn_renewal(self, every: Option<Duration>) -> Self {
        Self {
            sync: self.sync.with_renewal(every),
            ..self
        }
    }

    /// This having the messages held for another Machine's turn ask the
    /// server again every `every`, if that is given.
    #[must_use]
    pub(crate) fn with_held_retry(self, every: Option<Duration>) -> Self {
        Self {
            sync: self.sync.with_held_retry(every),
            ..self
        }
    }

    /// This with `broker` holding every Task's Computer use.
    #[must_use]
    pub(crate) fn with_computer_use(self, broker: Arc<Broker>) -> Self {
        Self {
            computer_use: broker,
            ..self
        }
    }

    /// This running Muse Code Tasks on `muse`, when there is one.
    #[must_use]
    pub(crate) fn with_muse(self, muse: Option<MuseBackend>) -> Self {
        Self { muse, ..self }
    }

    /// This running Codex Tasks on `codex`, when there is one.
    #[must_use]
    pub(crate) fn with_codex(self, codex: Option<CodexBackend>) -> Self {
        Self { codex, ..self }
    }

    /// This running Pi Tasks on `pi`, when there is one.
    #[must_use]
    pub(crate) fn with_pi(self, pi: Option<PiBackend>) -> Self {
        Self { pi, ..self }
    }

    /// This with a `claude` it started without looked for as `search` says.
    #[must_use]
    pub(crate) fn with_claude_search(self, search: ClaudeSearch) -> Self {
        Self {
            claude_setup: ClaudeSetup::new(search),
            ..self
        }
    }

    /// This with Installs run as `setting` says.
    #[must_use]
    pub(crate) fn with_install_setting(self, setting: InstallSetting) -> Self {
        Self {
            setup_fixes: SetupFixes::new(setting),
            ..self
        }
    }

    /// This with `process` telling the diagnostics about the daemon's own
    /// process.
    #[must_use]
    pub(crate) fn with_process(self, process: Process) -> Self {
        Self { process, ..self }
    }

    /// This with the login shell's `PATH`, as the Harness the daemon found
    /// got it.
    #[must_use]
    pub(crate) fn with_login_path(self, path: Option<OsString>) -> Self {
        Self {
            login_path: path,
            ..self
        }
    }

    /// This with Tasks at Full access told to run the terminal client as
    /// `command`.
    #[must_use]
    pub(crate) fn with_terminal_client(self, command: Option<PathBuf>) -> Self {
        Self {
            terminal_client: command,
            ..self
        }
    }
}
