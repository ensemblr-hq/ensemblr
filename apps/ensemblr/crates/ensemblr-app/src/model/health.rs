//! The sidebar footer's one phrase: the worst of the daemon connection
//! and each Harness's readiness (phase 7, Builder B).
//!
//! One usable Harness is enough (ADR 0139): while one runs, the others
//! (not installed, signed out, or broken) are quiet lines in the popover,
//! never a warning. Only no usable Harness at all, the daemon, or a setup
//! check that breaks work (git, `gh`, a needed check) warns.

use ensemblr_client::{HarnessInfo, Readiness};
use ensemblr_core::HarnessId;
use ensemblr_core::setup::CheckId;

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
    /// It answered, but its list of models couldn't be read.
    ModelsUnreadable,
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
    /// A setup check that breaks work failed: git, `gh`, or a needed one.
    Setup(CheckId),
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
        Phrase::Harness(..) | Phrase::Setup(_) => 3,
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
        Phrase::Unreachable
        | Phrase::Incompatible
        | Phrase::NoAgent
        | Phrase::Harness(..)
        | Phrase::Setup(_) => Tone::Problem,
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
        Readiness::ModelsUnreadable => Problem::ModelsUnreadable,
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

/// Whether any Harness runs, the fake included: one is enough.
pub(crate) fn usable(harnesses: &[HarnessInfo]) -> bool {
    harnesses.iter().any(|info| info.readiness.is_ready())
}

/// The footer's phrase: the daemon's problem, else ready while any
/// Harness runs, else the worst Harness problem.
pub(crate) fn worst(connection: Connection, harnesses: &[HarnessInfo]) -> Phrase {
    let daemon = daemon(connection);
    if daemon != Phrase::Ready || usable(harnesses) {
        return daemon;
    }
    let phrases: Vec<Phrase> = reported(harnesses).map(harness).collect();
    if phrases.contains(&Phrase::Checking) {
        return Phrase::Checking;
    }
    let installed = phrases
        .iter()
        .any(|phrase| !matches!(phrase, Phrase::Harness(_, Problem::NotInstalled)));
    if !installed && !phrases.is_empty() {
        return Phrase::NoAgent;
    }
    phrases
        .into_iter()
        .max_by_key(|phrase| severity(*phrase))
        .unwrap_or(Phrase::Ready)
}

/// The footer's phrase once the setup checks are in: a `broken` check
/// turns Ready into its warning, so the footer never says Ready over a
/// popover that lists it as needing a fix. Any worse phrase stands.
pub(crate) const fn with_setup(phrase: Phrase, broken: Option<CheckId>) -> Phrase {
    match (phrase, broken) {
        (Phrase::Ready, Some(check)) => Phrase::Setup(check),
        _ => phrase,
    }
}

/// The popover's lines, each with its mark's tone: the daemon, then each
/// Harness. While one Harness runs, the others' lines are quiet.
pub(crate) fn lines(
    connection: Connection,
    harnesses: &[HarnessInfo],
) -> Vec<(Line, Phrase, Tone)> {
    let quiet = usable(harnesses);
    let daemon = daemon(connection);
    std::iter::once((Line::Daemon, daemon, tone(daemon)))
        .chain(reported(harnesses).map(|info| {
            let phrase = harness(info);
            let tone = match phrase {
                Phrase::Harness(..) if quiet => Tone::Absent,
                _ => tone(phrase),
            };
            (Line::Harness(info.harness), phrase, tone)
        }))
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

    use ensemblr_core::setup::CheckId;

    use super::{Line, Phrase, Problem, Tone, lines, with_setup, worst};
    use crate::model::Connection;

    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: None,
            can_branch: false,
        }
    }

    /// Returns a Harness that runs at a tested version.
    fn ready() -> Readiness {
        Readiness::Ready {
            version: "1.0.0".to_owned(),
            fit: ensemblr_client::VersionFit::Tested,
        }
    }

    #[test]
    fn unreadable_models_are_their_own_problem_not_a_timeout() {
        let harnesses = [info(HarnessId::Codex, Readiness::ModelsUnreadable)];
        assert_eq!(
            worst(Connection::Ready, &harnesses),
            Phrase::Harness(HarnessId::Codex, Problem::ModelsUnreadable)
        );
        assert_eq!(
            crate::strings::sidebar::health(Phrase::Harness(
                HarnessId::Codex,
                Problem::ModelsUnreadable
            )),
            "Codex models unreadable"
        );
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
    fn one_usable_harness_keeps_the_others_quiet() {
        let harnesses = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Codex, Readiness::NotSignedIn),
            info(HarnessId::Pi, Readiness::NotInstalled),
        ];
        assert_eq!(worst(Connection::Ready, &harnesses), Phrase::Ready);
        let tones: Vec<Tone> = lines(Connection::Ready, &harnesses)
            .into_iter()
            .map(|(_, _, tone)| tone)
            .collect();
        assert_eq!(tones, [Tone::Fine, Tone::Fine, Tone::Absent, Tone::Absent]);
    }

    #[test]
    fn unreadable_models_get_the_quiet_mark_every_other_not_ready_harness_gets() {
        let harnesses = [
            info(HarnessId::ClaudeCode, ready()),
            info(HarnessId::Codex, Readiness::ModelsUnreadable),
            info(HarnessId::Pi, Readiness::NotSignedIn),
        ];
        let tones: Vec<Tone> = lines(Connection::Ready, &harnesses)
            .into_iter()
            .map(|(_, _, tone)| tone)
            .collect();
        assert_eq!(tones, [Tone::Fine, Tone::Fine, Tone::Absent, Tone::Absent]);
    }

    #[test]
    fn no_usable_harness_warns() {
        let harnesses = [
            info(HarnessId::ClaudeCode, Readiness::NotInstalled),
            info(HarnessId::Codex, Readiness::NotSignedIn),
        ];
        let phrase = worst(Connection::Ready, &harnesses);
        assert_eq!(
            phrase,
            Phrase::Harness(HarnessId::Codex, Problem::NotSignedIn)
        );
        assert_eq!(super::tone(phrase), Tone::Problem);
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
            .map(|(line, ..)| line)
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

    #[test]
    fn a_broken_setup_check_turns_ready_into_its_warning() {
        let phrase = with_setup(Phrase::Ready, Some(CheckId::GhSignedIn));
        assert_eq!(phrase, Phrase::Setup(CheckId::GhSignedIn));
        // The popover lists it as Needs fixing, in red: so does the mark.
        assert_eq!(super::tone(phrase), Tone::Problem);
        assert_eq!(with_setup(Phrase::Ready, None), Phrase::Ready);
    }

    #[test]
    fn a_worse_phrase_outranks_a_broken_setup_check() {
        assert_eq!(
            with_setup(Phrase::Unreachable, Some(CheckId::Git)),
            Phrase::Unreachable
        );
    }
}
