//! The sidebar footer's one phrase: the worst of the daemon connection
//! and each Harness's readiness (phase 7, Builder B).
//!
//! A Harness that isn't installed is no problem while another one runs:
//! most people use one or two. Nothing installed at all is.

use ensemblr_client::{HarnessInfo, Readiness};
use ensemblr_core::HarnessId;

use crate::model::Connection;

/// What is wrong with a Harness, as the footer words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    /// Not on the login shell's `PATH`.
    NotInstalled,
    /// There, but it can't be run.
    NotExecutable,
    /// It ran, but said no version.
    VersionUnreadable,
    /// Not signed in.
    NotSignedIn,
    /// It offers no model Ensemblr may run.
    NoModels,
    /// It didn't answer in time.
    TimedOut,
}

/// One line of the footer or its popover: a code `strings::sidebar::health`
/// words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phrase {
    /// Everything runs.
    Ready,
    /// The daemon hasn't asked the Harnesses yet.
    Checking,
    /// The app is connecting, or starting the daemon.
    Connecting,
    /// The daemon can't be reached.
    Unreachable,
    /// The daemon speaks another protocol version.
    Incompatible,
    /// No Harness is installed.
    NoAgent,
    /// A Harness has a problem.
    Harness(HarnessId, Problem),
}

/// How the footer's mark shows a phrase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// All is well.
    Fine,
    /// Something is under way.
    Busy,
    /// A Harness isn't installed: nothing is wrong while another runs.
    Absent,
    /// Something needs fixing.
    Problem,
}

/// How bad a phrase is, the worst highest.
const fn severity(phrase: Phrase) -> u8 {
    match phrase {
        Phrase::Ready => 0,
        Phrase::Checking => 1,
        Phrase::Harness(_, Problem::NotInstalled) => 2,
        Phrase::Harness(..) => 3,
        Phrase::NoAgent => 4,
        Phrase::Connecting => 5,
        Phrase::Unreachable | Phrase::Incompatible => 6,
    }
}

/// How the footer's mark shows `phrase`.
pub(crate) const fn tone(phrase: Phrase) -> Tone {
    match phrase {
        Phrase::Ready => Tone::Fine,
        Phrase::Checking | Phrase::Connecting => Tone::Busy,
        Phrase::Harness(_, Problem::NotInstalled) => Tone::Absent,
        Phrase::Unreachable | Phrase::Incompatible | Phrase::NoAgent | Phrase::Harness(..) => {
            Tone::Problem
        }
    }
}

/// The Harnesses the footer reports on: the fake one is for tests.
fn reported(harnesses: &[HarnessInfo]) -> impl Iterator<Item = &HarnessInfo> {
    harnesses
        .iter()
        .filter(|info| info.harness != HarnessId::Fake)
}

/// How one Harness stands.
pub(crate) const fn harness(info: &HarnessInfo) -> Phrase {
    let problem = match &info.readiness {
        Readiness::Ready { .. } => return Phrase::Ready,
        Readiness::Unprobed => return Phrase::Checking,
        Readiness::NotInstalled => Problem::NotInstalled,
        Readiness::NotExecutable { .. } => Problem::NotExecutable,
        Readiness::VersionUnreadable => Problem::VersionUnreadable,
        Readiness::NotSignedIn => Problem::NotSignedIn,
        Readiness::NoModels => Problem::NoModels,
        Readiness::ProbeTimedOut => Problem::TimedOut,
    };
    Phrase::Harness(info.harness, problem)
}

/// How the daemon connection stands.
pub(crate) const fn daemon(connection: Connection) -> Phrase {
    match connection {
        Connection::Connecting => Phrase::Connecting,
        Connection::Ready => Phrase::Ready,
        Connection::Unreachable => Phrase::Unreachable,
        Connection::Incompatible => Phrase::Incompatible,
    }
}

/// The footer's phrase: the worst problem there is.
pub(crate) fn worst(connection: Connection, harnesses: &[HarnessInfo]) -> Phrase {
    let daemon = daemon(connection);
    if daemon != Phrase::Ready {
        return daemon;
    }
    let mut phrases: Vec<Phrase> = reported(harnesses).map(harness).collect();
    let installed = phrases.iter().any(|phrase| {
        !matches!(
            phrase,
            Phrase::Harness(_, Problem::NotInstalled) | Phrase::Checking
        )
    });
    let checking = phrases.contains(&Phrase::Checking);
    if !installed && !checking && !phrases.is_empty() {
        return Phrase::NoAgent;
    }
    // Not installed is fine while another runs.
    phrases.retain(|phrase| !matches!(phrase, Phrase::Harness(_, Problem::NotInstalled)));
    phrases
        .into_iter()
        .max_by_key(|phrase| severity(*phrase))
        .unwrap_or(Phrase::Ready)
}

/// The popover's lines: the daemon, then each Harness.
pub(crate) fn lines(connection: Connection, harnesses: &[HarnessInfo]) -> Vec<(Line, Phrase)> {
    std::iter::once((Line::Daemon, daemon(connection)))
        .chain(reported(harnesses).map(|info| (Line::Harness(info.harness), harness(info))))
        .collect()
}

/// What a popover line is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    /// The daemon.
    Daemon,
    /// A Harness.
    Harness(HarnessId),
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{HarnessInfo, Readiness};
    use ensemblr_core::HarnessId;

    use super::{Line, Phrase, Problem, lines, worst};
    use crate::model::Connection;

    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: None,
            can_branch: false,
        }
    }

    fn ready() -> Readiness {
        Readiness::Ready {
            version: "1.0.0".to_owned(),
            untested: false,
        }
    }

    #[test]
    fn the_daemon_comes_before_any_harness() {
        let harnesses = [info(HarnessId::ClaudeCode, Readiness::NotSignedIn)];
        assert_eq!(
            worst(Connection::Unreachable, &harnesses),
            Phrase::Unreachable
        );
        assert_eq!(
            worst(Connection::Connecting, &harnesses),
            Phrase::Connecting
        );
        assert_eq!(
            worst(Connection::Ready, &harnesses),
            Phrase::Harness(HarnessId::ClaudeCode, Problem::NotSignedIn)
        );
    }

    #[test]
    fn a_harness_not_installed_is_fine_while_another_runs() {
        let harnesses = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Codex, Readiness::NotInstalled),
            info(HarnessId::Pi, Readiness::NotInstalled),
        ];
        assert_eq!(worst(Connection::Ready, &harnesses), Phrase::Ready);
    }

    #[test]
    fn nothing_installed_says_so() {
        let harnesses = [
            info(HarnessId::ClaudeCode, Readiness::NotInstalled),
            info(HarnessId::Codex, Readiness::NotInstalled),
        ];
        assert_eq!(worst(Connection::Ready, &harnesses), Phrase::NoAgent);
    }

    #[test]
    fn harnesses_still_being_asked_are_checking() {
        let harnesses = [
            info(HarnessId::ClaudeCode, Readiness::Unprobed),
            info(HarnessId::Codex, Readiness::NotInstalled),
        ];
        assert_eq!(worst(Connection::Ready, &harnesses), Phrase::Checking);
    }

    #[test]
    fn the_popover_lists_the_daemon_then_each_harness_but_the_fake() {
        let harnesses = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Fake, ready()),
            info(HarnessId::Codex, Readiness::NotSignedIn),
        ];
        let listed: Vec<Line> = lines(Connection::Ready, &harnesses)
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        assert_eq!(
            listed,
            [
                Line::Daemon,
                Line::Harness(HarnessId::ClaudeCode),
                Line::Harness(HarnessId::Codex)
            ]
        );
    }
}
