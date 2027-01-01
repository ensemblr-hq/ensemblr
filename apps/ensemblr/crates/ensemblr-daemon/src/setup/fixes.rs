//! The fixes a check offers, by Harness and platform, and a Harness's
//! readiness as a check (phase 15 §1.4). The commands and pages are each
//! vendor's own, as their install pages give them in October 2026: Claude
//! Code's setup page (`code.claude.com/docs/en/setup`, Concierge's), Muse Code's
//! install script, Codex's
//! CLI page and its install script, Pi's site and its install script. The
//! live recipes keep them honest.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{
    CheckProblem, CheckState, Fact, Fix, HarnessProblem, Program, Step, Way,
};
use ensemblr_harness::{InstallPlan, InstallWay};
use ensemblr_protocol::{HarnessInfo, Readiness, VersionFit};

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

/// Muse Code's install script, documentation and sign-in (checked in
/// December 2026).
const MUSE: Vendor = Vendor {
    install: "curl -fsSL https://dev.meta.ai/install.sh | bash",
    page: "https://dev.meta.ai/docs/muse-code",
    sign_in: Some("muse login"),
};

/// Pi's documentation, which covers its providers.
const PI_PROVIDERS: &str = "https://pi.dev/docs/latest";

/// What the checks know of this Mac when they offer a Fix.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Offer {
    /// Homebrew is installed: its way is offered too.
    pub(super) brew: bool,
}

/// One way of doing a Fix, as the line under the button says it.
fn step(way: Way, runs: impl Into<String>, from: &str) -> Step {
    Step {
        way,
        runs: runs.into(),
        from: from.to_owned(),
    }
}

/// `gh auth login`'s flags when the daemon runs it: the browser flow, over
/// HTTPS.
pub(super) const GH_SIGN_IN: &str =
    "gh auth login --hostname github.com --git-protocol https --web";

/// `git`'s fixes: Linux's download page; on macOS the Command Line Tools
/// to install, which the daemon starts, and the Mac page.
pub(super) fn git() -> Vec<Fix> {
    if cfg!(target_os = "macos") {
        vec![
            Fix::Install {
                program: Program::Git,
                ways: vec![step(
                    Way::Vendor,
                    "xcode-select --install",
                    "Apple's Command Line Tools",
                )],
                copy: "xcode-select --install".to_owned(),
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

/// `gh`'s fixes: on macOS an Install, through Homebrew first when it is
/// found and else from GitHub's release, and the page.
pub(super) fn gh(offer: Offer) -> Vec<Fix> {
    let page = Fix::OpenUrl {
        url: "https://cli.github.com/".to_owned(),
    };
    if !cfg!(target_os = "macos") {
        return vec![page];
    }
    let release = step(
        Way::Vendor,
        "download the latest gh from github.com/cli/cli, check it and unpack it to ~/.local/bin/gh",
        "GitHub's release",
    );
    let (ways, copy) = if offer.brew {
        let brew = step(Way::Homebrew, "brew install gh", "Homebrew");
        (vec![brew, release], "brew install gh")
    } else {
        (vec![release], "open https://cli.github.com/")
    };
    vec![
        Fix::Install {
            program: Program::Gh,
            ways,
            copy: copy.to_owned(),
        },
        page,
    ]
}

/// Signing `gh` in to github.com: a browser flow the daemon runs.
pub(super) fn gh_sign_in() -> Vec<Fix> {
    vec![Fix::SignIn {
        program: Program::Gh,
        ways: vec![step(Way::Vendor, GH_SIGN_IN, "GitHub, in your browser")],
        copy: "gh auth login --hostname github.com".to_owned(),
        host: None,
    }]
}

/// What `harness`'s vendor publishes to install and sign in, or `None` for
/// the fake.
const fn vendor(harness: HarnessId) -> Option<&'static Vendor> {
    match harness {
        HarnessId::ClaudeCode => Some(&CLAUDE),
        HarnessId::Codex => Some(&CODEX),
        HarnessId::Pi => Some(&PI),
        HarnessId::Muse => Some(&MUSE),
        HarnessId::Fake => None,
    }
}

/// `harness`'s check from `info`, what phase 6 found of it, with the
/// installs `offer` allows among its fixes. Returns the outcome: pending
/// while the Harness hasn't been looked for, or isn't looked for at all.
pub(super) fn harness(harness: HarnessId, info: Option<&HarnessInfo>, offer: Offer) -> Outcome {
    let Some(info) = info else {
        return Outcome::pending();
    };
    let program = info.program.clone().map(Fact::Program);
    let failed = |problem: HarnessProblem, fixes: Vec<Fix>| Outcome {
        facts: program.clone().into_iter().collect(),
        ..Outcome::failed(CheckProblem::Harness { problem }, fixes)
    };
    let vendor = vendor(harness);
    let install = || install_fixes(harness, vendor, offer, updated(harness, info));
    match &info.readiness {
        Readiness::Ready { version, fit } => {
            let found = if *fit == VersionFit::Newer {
                Fact::NewerVersion(version.clone())
            } else {
                Fact::Version(version.clone())
            };
            let facts = std::iter::once(found).chain(program.clone()).collect();
            let state = if *fit == VersionFit::Older {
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
        Readiness::NotSignedIn => failed(HarnessProblem::NotSignedIn, sign_in(harness, vendor)),
        Readiness::NoModels => failed(
            HarnessProblem::NoModels,
            vec![Fix::OpenUrl {
                url: match vendor {
                    Some(vendor) if harness != HarnessId::Pi => vendor.page,
                    _ => PI_PROVIDERS,
                }
                .to_owned(),
            }],
        ),
        Readiness::TooOld { version, needed } => Outcome {
            facts: std::iter::once(Fact::Version(version.clone()))
                .chain(program.clone())
                .collect(),
            ..failed(
                HarnessProblem::TooOld {
                    needed: needed.clone(),
                },
                install(),
            )
        },
        Readiness::ProbeTimedOut => failed(HarnessProblem::ProbeTimedOut, Vec::new()),
        Readiness::ModelsUnreadable => failed(HarnessProblem::ModelsUnreadable, Vec::new()),
    }
}

/// The program of `harness` whose own installer comes first among its install
/// fixes, from `info`: a Muse Code's, and a Codex's when it is too old. `None`
/// where the vendor's installer does. A Codex whose version can't be read is
/// among those: `brew install` leaves a cask that is current as it is, so it
/// wouldn't repair one.
fn updated(harness: HarnessId, info: &HarnessInfo) -> Option<&std::path::Path> {
    match (harness, &info.readiness) {
        (HarnessId::Muse, _) | (HarnessId::Codex, Readiness::TooOld { .. }) => {
            info.program.as_deref()
        }
        _ => None,
    }
}

/// A Harness's install fixes: on macOS the Install the daemon runs, for
/// Claude Code, Codex and Muse Code; the command to copy and the page; and picking
/// the program by hand. `program` is the one to update, if any: its own way
/// comes first.
fn install_fixes(
    harness: HarnessId,
    vendor: Option<&Vendor>,
    offer: Offer,
    program: Option<&std::path::Path>,
) -> Vec<Fix> {
    let Some(vendor) = vendor else {
        return Vec::new();
    };
    let mut fixes = Vec::new();
    if let Some((plan, from)) = install_plan(harness).filter(|_| cfg!(target_os = "macos")) {
        let mut ways = vec![step(
            Way::Vendor,
            plan.command_line(InstallWay::Script),
            from,
        )];
        if offer.brew {
            ways.push(step(
                Way::Homebrew,
                plan.command_line(InstallWay::Homebrew),
                "Homebrew",
            ));
        }
        if program.is_some_and(|path| {
            let resolved = path.canonicalize().unwrap_or_else(|_| path.to_owned());
            plan.update_way(&resolved) == InstallWay::Homebrew
        }) {
            ways.reverse();
        }
        let copy = ways
            .first()
            .filter(|way| way.way == Way::Homebrew)
            .map_or_else(|| vendor.install.to_owned(), |way| way.runs.clone());
        fixes.push(Fix::Install {
            program: Program::Harness(harness),
            ways,
            copy,
        });
    } else {
        fixes.push(Fix::Copy {
            command: vendor.install.to_owned(),
        });
    }
    fixes.push(Fix::OpenUrl {
        url: vendor.page.to_owned(),
    });
    fixes.push(Fix::ChooseExecutable { harness });
    fixes
}

/// The Install a Harness has on macOS, and who it comes from.
fn install_plan(harness: HarnessId) -> Option<(&'static InstallPlan, &'static str)> {
    match harness {
        HarnessId::ClaudeCode => Some((&ensemblr_claude::INSTALL_PLAN, "Anthropic's installer")),
        HarnessId::Codex => Some((&ensemblr_codex::INSTALL_PLAN, "OpenAI's installer")),
        HarnessId::Muse => Some((&ensemblr_muse::INSTALL_PLAN, "Meta's installer")),
        HarnessId::Pi | HarnessId::Fake => None,
    }
}

/// The fix for a Harness that isn't signed in: the Sign-in the daemon runs
/// for Claude Code, Codex and Muse Code, or Pi's provider documentation.
fn sign_in(harness: HarnessId, vendor: Option<&Vendor>) -> Vec<Fix> {
    let Some(command) = vendor.and_then(|vendor| vendor.sign_in) else {
        return vec![Fix::OpenUrl {
            url: PI_PROVIDERS.to_owned(),
        }];
    };
    let program = Program::Harness(harness);
    let ways = ensemblr_core::setup::harness_sign_in_ways(harness);
    if ways.is_empty() {
        return vec![Fix::Copy {
            command: command.to_owned(),
        }];
    }
    vec![Fix::SignIn {
        program,
        ways,
        copy: command.to_owned(),
        host: None,
    }]
}

/// Offers Homebrew for glab when `offer` permits it, and its installation page.
pub(super) fn glab(offer: Offer) -> Vec<Fix> {
    let mut fixes = Vec::new();
    if cfg!(target_os = "macos") && offer.brew {
        fixes.push(Fix::Install {
            program: Program::Glab,
            ways: vec![step(Way::Homebrew, "brew install glab", "Homebrew")],
            copy: "brew install glab".into(),
        });
    }
    fixes.push(Fix::OpenUrl {
        url: "https://docs.gitlab.com/cli/installation/".into(),
    });
    fixes
}

/// Offers a terminal sign-in that asks which host to use, for when no Project
/// names one: GitLab.com is no more the answer than a self-managed server.
pub(super) fn glab_sign_in_any_host() -> Vec<Fix> {
    glab_terminal_sign_in("glab auth login".to_owned(), None)
}

/// Offers a terminal sign-in for `host`, with a shell-quoted copy command.
pub(super) fn glab_sign_in(host: &str) -> Vec<Fix> {
    let quoted = host.replace('\'', "'\"'\"'");
    glab_terminal_sign_in(
        format!("glab auth login --hostname '{quoted}'"),
        Some(host.to_owned()),
    )
}

/// The terminal Sign-in that runs `copy`, for `host` when there is one.
/// `glab` itself asks whether to use the browser, a code or a token
/// (ADR 0242), so `copy` carries no `--web`. Returns the one Fix.
fn glab_terminal_sign_in(copy: String, host: Option<String>) -> Vec<Fix> {
    vec![Fix::SignIn {
        program: Program::Glab,
        ways: vec![step(Way::Terminal, &copy, "GitLab CLI")],
        copy,
        host,
    }]
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_core::HarnessId;
    use ensemblr_core::setup::{CheckProblem, CheckState, Fact, Fix, HarnessProblem, Program, Way};
    use ensemblr_protocol::{HarnessInfo, Readiness, VersionFit};

    use super::{Offer, harness};

    fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
        HarnessInfo {
            harness,
            readiness,
            program: Some(PathBuf::from("/bin/codex")),
            can_branch: false,
        }
    }

    #[test]
    fn a_harness_whose_models_cant_be_read_isnt_called_timed_out() {
        let outcome = harness(
            HarnessId::Codex,
            Some(&info(HarnessId::Codex, Readiness::ModelsUnreadable)),
            Offer { brew: true },
        );

        assert_eq!(
            outcome.state,
            CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::ModelsUnreadable
            })
        );
    }

    #[test]
    fn a_harness_that_isnt_installed_offers_its_install() {
        let outcome = harness(
            HarnessId::Codex,
            Some(&info(HarnessId::Codex, Readiness::NotInstalled)),
            Offer { brew: true },
        );

        assert_eq!(
            outcome.state,
            CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::NotInstalled
            })
        );
        if cfg!(target_os = "macos") {
            let Fix::Install {
                program,
                ways,
                copy,
            } = &outcome.fixes[0]
            else {
                panic!("{:?}", outcome.fixes);
            };
            assert_eq!(*program, Program::Harness(HarnessId::Codex));
            assert_eq!(copy, "curl -fsSL https://chatgpt.com/codex/install.sh | sh");
            assert_eq!(
                ways.iter().map(|step| step.way).collect::<Vec<_>>(),
                [Way::Vendor, Way::Homebrew]
            );
        } else {
            assert!(
                matches!(&outcome.fixes[0], Fix::Copy { command } if command.contains("codex"))
            );
        }
        assert!(matches!(outcome.fixes[1], Fix::OpenUrl { .. }));
        assert_eq!(
            outcome.fixes[2],
            Fix::ChooseExecutable {
                harness: HarnessId::Codex
            }
        );
    }

    #[test]
    fn without_homebrew_the_install_has_the_vendors_way_only() {
        let outcome = harness(
            HarnessId::ClaudeCode,
            Some(&info(HarnessId::ClaudeCode, Readiness::NotInstalled)),
            Offer::default(),
        );

        if let Fix::Install { ways, .. } = &outcome.fixes[0] {
            assert_eq!(ways.len(), 1);
            assert_eq!(ways[0].way, Way::Vendor);
        }
    }

    #[test]
    fn pi_keeps_its_links() {
        let outcome = harness(
            HarnessId::Pi,
            Some(&info(HarnessId::Pi, Readiness::NotInstalled)),
            Offer { brew: true },
        );

        assert!(matches!(&outcome.fixes[0], Fix::Copy { .. }));
    }

    /// Returns the ways the Install of `id` at `program` offers in
    /// `readiness`, in order, and whether the command to copy is the first's.
    #[cfg(target_os = "macos")]
    fn ways_at(id: HarnessId, program: PathBuf, readiness: Readiness) -> (Vec<Way>, bool) {
        let found = HarnessInfo {
            program: Some(program),
            ..info(id, readiness)
        };
        let outcome = harness(id, Some(&found), Offer { brew: true });
        let Some(Fix::Install { ways, copy, .. }) = outcome.fixes.first() else {
            panic!("no Install: {:?}", outcome.fixes);
        };
        (
            ways.iter().map(|step| step.way).collect(),
            *copy == ways[0].runs,
        )
    }

    /// Returns a link to an empty `program` in `directory`'s `cask`, as
    /// Homebrew leaves one.
    #[cfg(target_os = "macos")]
    fn from_cask(directory: &std::path::Path, cask: &str, program: &str) -> PathBuf {
        let installed = directory.join("Caskroom").join(cask).join("1.0.0");
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(installed.join(program), "").unwrap();
        let link = directory.join(program);
        std::os::unix::fs::symlink(installed.join(program), &link).unwrap();
        link
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn an_update_uses_the_installed_programs_way_first() {
        let directory = tempfile::tempdir().unwrap();
        let too_old = || Readiness::TooOld {
            version: "1.0.0".to_owned(),
            needed: "1.5.5".to_owned(),
        };
        for (id, cask, program) in [
            (HarnessId::Muse, "muse-code", "muse"),
            (HarnessId::Codex, "codex", "codex"),
        ] {
            let link = from_cask(directory.path(), cask, program);
            let elsewhere = directory.path().join("vendor").join(program);

            assert_eq!(
                ways_at(id, link, too_old()),
                (vec![Way::Homebrew, Way::Vendor], true)
            );
            assert_eq!(
                ways_at(id, elsewhere, too_old()),
                (vec![Way::Vendor, Way::Homebrew], true)
            );
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn a_codex_from_homebrew_whose_version_cant_be_read_keeps_openais_installer_first() {
        let directory = tempfile::tempdir().unwrap();
        let link = from_cask(directory.path(), "codex", "codex");

        let (ways, _) = ways_at(HarnessId::Codex, link, Readiness::VersionUnreadable);

        assert_eq!(ways, [Way::Vendor, Way::Homebrew]);
    }

    #[test]
    fn muse_code_is_offered_its_own_sign_in_install_and_page() {
        let checked = |readiness| {
            harness(
                HarnessId::Muse,
                Some(&info(HarnessId::Muse, readiness)),
                Offer::default(),
            )
        };

        let signed_out = checked(Readiness::NotSignedIn);
        let too_old = checked(Readiness::TooOld {
            version: "1.5.1".to_owned(),
            needed: "1.5.5".to_owned(),
        });
        let no_models = checked(Readiness::NoModels);

        assert!(matches!(
            &signed_out.fixes[..],
            [Fix::SignIn { ways, copy, .. }]
                if copy == "muse login" && ways[0].way == Way::Vendor
        ));
        assert_eq!(
            too_old.state,
            CheckState::Failed(CheckProblem::Harness {
                problem: HarnessProblem::TooOld {
                    needed: "1.5.5".to_owned()
                }
            })
        );
        assert!(too_old.facts.contains(&Fact::Version("1.5.1".to_owned())));
        assert!(
            too_old
                .fixes
                .iter()
                .any(|fix| matches!(fix, Fix::OpenUrl { url } if url.contains("dev.meta.ai")))
        );
        assert_eq!(
            no_models.fixes,
            [Fix::OpenUrl {
                url: "https://dev.meta.ai/docs/muse-code".to_owned()
            }]
        );
    }

    #[test]
    fn a_newer_version_passes_and_says_so_and_an_older_one_warns() {
        let at = |version: &str, fit| {
            harness(
                HarnessId::Codex,
                Some(&info(
                    HarnessId::Codex,
                    Readiness::Ready {
                        version: version.to_owned(),
                        fit,
                    },
                )),
                Offer::default(),
            )
        };

        let newer = at("9.0.0", VersionFit::Newer);
        let older = at("0.99.0", VersionFit::Older);

        assert_eq!(newer.state, CheckState::Passed);
        assert_eq!(
            newer.facts,
            [
                Fact::NewerVersion("9.0.0".to_owned()),
                Fact::Program(PathBuf::from("/bin/codex"))
            ]
        );
        assert_eq!(
            older.state,
            CheckState::Warning(CheckProblem::Harness {
                problem: HarnessProblem::Untested {
                    version: "0.99.0".to_owned()
                }
            })
        );
    }

    #[test]
    fn signed_out_offers_the_sign_in_and_an_older_version_still_passes() {
        let signed_out = harness(
            HarnessId::Codex,
            Some(&info(HarnessId::Codex, Readiness::NotSignedIn)),
            Offer::default(),
        );
        let claude = harness(
            HarnessId::ClaudeCode,
            Some(&info(HarnessId::ClaudeCode, Readiness::NotSignedIn)),
            Offer::default(),
        );
        let untested = harness(
            HarnessId::Codex,
            Some(&info(
                HarnessId::Codex,
                Readiness::Ready {
                    version: "0.99.0".to_owned(),
                    fit: VersionFit::Older,
                },
            )),
            Offer::default(),
        );

        let Fix::SignIn {
            program,
            ways,
            copy,
            ..
        } = &signed_out.fixes[0]
        else {
            panic!("{:?}", signed_out.fixes);
        };
        assert_eq!(*program, Program::Harness(HarnessId::Codex));
        assert_eq!(copy, "codex login");
        assert_eq!(ways.len(), 1);
        let Fix::SignIn { ways, .. } = &claude.fixes[0] else {
            panic!("{:?}", claude.fixes);
        };
        assert_eq!(
            ways.iter().map(|step| step.way).collect::<Vec<_>>(),
            [Way::Vendor, Way::Console]
        );
        assert!(untested.state.passes());
        assert_eq!(
            untested.facts,
            [
                Fact::Version("0.99.0".to_owned()),
                Fact::Program(PathBuf::from("/bin/codex"))
            ]
        );
        assert_eq!(
            harness(HarnessId::Pi, None, Offer::default()).state,
            CheckState::Pending
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn gh_without_homebrew_offers_a_command_to_copy_not_a_web_address() {
        let fixes = super::gh(Offer { brew: false });

        let Fix::Install { copy, .. } = &fixes[0] else {
            panic!("{fixes:?}");
        };
        assert!(!copy.starts_with("http"), "{copy}");
        assert_eq!(copy, "open https://cli.github.com/");
    }

    #[test]
    fn a_gitlab_sign_in_runs_the_command_it_shows_and_names_its_host_apart() {
        for (fixes, command, expected) in [
            (super::glab_sign_in_any_host(), "glab auth login", None),
            (
                super::glab_sign_in("gitlab.com"),
                "glab auth login --hostname 'gitlab.com'",
                Some("gitlab.com"),
            ),
            (
                super::glab_sign_in("git.acme.dev:8443"),
                "glab auth login --hostname 'git.acme.dev:8443'",
                Some("git.acme.dev:8443"),
            ),
        ] {
            let [
                Fix::SignIn {
                    ways, copy, host, ..
                },
            ] = fixes.as_slice()
            else {
                panic!("one Sign-in, not {fixes:?}");
            };
            assert_eq!(copy, command);
            assert_eq!(ways[0].runs, command);
            assert_eq!(host.as_deref(), expected);
        }
    }
}
