//! The fixes a check offers, by Harness and platform, and a Harness's
//! readiness as a check (phase 15 §1.4). The commands and pages are each
//! vendor's own, as their install pages give them in October 2026: Claude
//! Code's setup page (`code.claude.com/docs/en/setup`, Concierge's), Codex's
//! CLI page and its install script, Pi's site and its install script. The
//! live recipes keep them honest.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{CheckProblem, CheckState, Fact, Fix, HarnessProblem};
use ensemblr_protocol::{HarnessInfo, Readiness};

use super::checks::Outcome;

/// What a Harness's install fixes are.
struct Vendor {
    /// The command that installs it.
    install: &'static str,
    /// Its install page.
    page: &'static str,
    /// The command that signs it in; `None` where signing in happens
    /// inside it (Pi's providers).
    sign_in: Option<&'static str>,
}

/// Claude Code.
const CLAUDE: Vendor = Vendor {
    install: "curl -fsSL https://claude.ai/install.sh | bash",
    page: "https://code.claude.com/docs/en/setup",
    sign_in: Some("claude auth login"),
};

/// Codex.
const CODEX: Vendor = Vendor {
    install: "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
    page: "https://developers.openai.com/codex/cli",
    sign_in: Some("codex login"),
};

/// Pi: its providers are set up inside it, with `/login`.
const PI: Vendor = Vendor {
    install: "curl -fsSL https://pi.dev/install.sh | sh",
    page: "https://pi.dev",
    sign_in: None,
};

/// Pi's documentation, which covers its providers.
const PI_PROVIDERS: &str = "https://pi.dev/docs/latest";

/// `git`'s fixes: Linux's download page; on macOS the Command Line Tools
/// to install and the Mac page.
pub(super) fn git() -> Vec<Fix> {
    if cfg!(target_os = "macos") {
        vec![
            Fix::Copy {
                command: "xcode-select --install".to_owned(),
            },
            Fix::OpenUrl {
                url: "https://git-scm.com/download/mac".to_owned(),
            },
        ]
    } else {
        vec![Fix::OpenUrl {
            url: "https://git-scm.com/download/linux".to_owned(),
        }]
    }
}

/// `gh`'s install page.
pub(super) fn gh() -> Vec<Fix> {
    vec![Fix::OpenUrl {
        url: "https://cli.github.com/".to_owned(),
    }]
}

/// Signing `gh` in to github.com.
pub(super) fn gh_sign_in() -> Vec<Fix> {
    vec![Fix::Copy {
        command: "gh auth login --hostname github.com".to_owned(),
    }]
}

const fn vendor(harness: HarnessId) -> Option<&'static Vendor> {
    match harness {
        HarnessId::ClaudeCode => Some(&CLAUDE),
        HarnessId::Codex => Some(&CODEX),
        HarnessId::Pi => Some(&PI),
        HarnessId::Fake => None,
    }
}

/// `harness`'s check from what phase 6 found of it: pending while it
/// hasn't been looked for, or isn't looked for at all.
pub(super) fn harness(harness: HarnessId, info: Option<&HarnessInfo>) -> Outcome {
    let Some(info) = info else {
        return Outcome::pending();
    };
    let program = info.program.clone().map(Fact::Program);
    let failed = |problem: HarnessProblem, fixes: Vec<Fix>| Outcome {
        facts: program.clone().into_iter().collect(),
        ..Outcome::failed(CheckProblem::Harness { problem }, fixes)
    };
    let vendor = vendor(harness);
    let install = || {
        vendor.map_or_else(Vec::new, |vendor| {
            vec![
                Fix::Copy {
                    command: vendor.install.to_owned(),
                },
                Fix::OpenUrl {
                    url: vendor.page.to_owned(),
                },
                Fix::ChooseExecutable { harness },
            ]
        })
    };
    match &info.readiness {
        Readiness::Ready { version, untested } => {
            let facts = std::iter::once(Fact::Version(version.clone()))
                .chain(program.clone())
                .collect();
            let state = if *untested {
                CheckState::Warning(CheckProblem::Harness {
                    problem: HarnessProblem::Untested {
                        version: version.clone(),
                    },
                })
            } else {
                CheckState::Passed
            };
            Outcome {
                state,
                ..Outcome::passed(facts)
            }
        }
        Readiness::Unprobed => Outcome::pending(),
        Readiness::NotInstalled => failed(HarnessProblem::NotInstalled, install()),
        Readiness::NotExecutable { path } => failed(
            HarnessProblem::NotExecutable { path: path.clone() },
            vec![Fix::ChooseExecutable { harness }],
        ),
        Readiness::VersionUnreadable => failed(HarnessProblem::VersionUnreadable, install()),
        Readiness::NotSignedIn => failed(HarnessProblem::NotSignedIn, sign_in(vendor)),
        Readiness::NoModels => failed(
            HarnessProblem::NoModels,
            vec![Fix::OpenUrl {
                url: PI_PROVIDERS.to_owned(),
            }],
        ),
        Readiness::ProbeTimedOut => failed(HarnessProblem::ProbeTimedOut, Vec::new()),
    }
}

/// The fix for a Harness that isn't signed in: its command to copy, or
/// Pi's provider documentation.
fn sign_in(vendor: Option<&Vendor>) -> Vec<Fix> {
    match vendor.and_then(|vendor| vendor.sign_in) {
        Some(command) => vec![Fix::Copy {
            command: command.to_owned(),
        }],
        None => vec![Fix::OpenUrl {
            url: PI_PROVIDERS.to_owned(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_core::HarnessId;
    use ensemblr_core::setup::{CheckProblem, CheckState, Fact, Fix, HarnessProblem};
    use ensemblr_protocol::{HarnessInfo, Readiness};

    use super::harness;

    fn info(readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness: HarnessId::Codex,
            readiness,
            program: Some(PathBuf::from("/bin/codex")),
            can_branch: false,
        }
    }

    #[test]
    fn a_harness_that_isnt_installed_offers_its_install() {
        let outcome = harness(HarnessId::Codex, Some(&info(Readiness::NotInstalled)));

        assert_eq!(
            outcome.state,
            CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::NotInstalled
            })
        );
        assert!(matches!(&outcome.fixes[0], Fix::Copy { command } if command.contains("codex")));
        assert!(matches!(outcome.fixes[1], Fix::OpenUrl { .. }));
        assert_eq!(
            outcome.fixes[2],
            Fix::ChooseExecutable {
                harness: HarnessId::Codex
            }
        );
    }

    #[test]
    fn signed_out_copies_the_sign_in_and_an_untested_version_warns() {
        let signed_out = harness(HarnessId::Codex, Some(&info(Readiness::NotSignedIn)));
        let untested = harness(
            HarnessId::Codex,
            Some(&info(Readiness::Ready {
                version: "0.99.0".to_owned(),
                untested: true,
            })),
        );

        assert_eq!(
            signed_out.fixes,
            [Fix::Copy {
                command: "codex login".to_owned()
            }]
        );
        assert!(untested.state.passes());
        assert_eq!(
            untested.facts,
            [
                Fact::Version("0.99.0".to_owned()),
                Fact::Program(PathBuf::from("/bin/codex"))
            ]
        );
        assert_eq!(harness(HarnessId::Pi, None).state, CheckState::Pending);
    }
}
