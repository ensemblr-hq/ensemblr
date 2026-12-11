//! What a check's row offers for an Install or a Sign-in (phase 20 §D), as
//! plain data: a button to start one, a run in progress, a failure. The
//! views draw a [`Plan`]; the choice is made here, so tests can read it.
//!
//! The buttons exist only for this computer's Environment. Another
//! Environment's row stays on the Fixes the user takes ([`Plan::Taken`]).

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{
    Check, CheckId, Fact, Fix, FixKind, FixRun, Program, Step, Way, harness_sign_in_ways,
};

use crate::strings::fixes as words;

#[cfg(any(test, feature = "ui-snapshots"))]
pub(crate) mod testing;

/// One way of doing an Install or a Sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice {
    /// How.
    pub(crate) way: Way,
    /// The button's label.
    pub(crate) label: String,
    /// What it does and where it comes from: the row's line when this is
    /// the main way, the second way's tooltip.
    pub(crate) says: String,
}

/// A GitLab host's sign-in: `glab auth login --hostname <host>`, for the user
/// to run in a terminal (ADR 0242).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HostSignIn {
    /// The host, such as `gitlab.com`.
    pub(crate) host: String,
    /// The command that signs in to it, to type in a terminal or copy.
    pub(crate) command: String,
}

/// What a row shows for its Install or Sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Plan {
    /// Nothing of its own: the row draws the Fixes the user takes.
    Taken,
    /// A button to start one, the main way first.
    Offer {
        /// Whose.
        program: Program,
        /// Which.
        kind: FixKind,
        /// The ways; the first is the main button.
        choices: Vec<Choice>,
    },
    /// One GitLab host's sign-in a Dock terminal runs, a row per host.
    Terminal {
        /// The hosts that need a sign-in, in the daemon's order.
        hosts: Vec<HostSignIn>,
    },
    /// One in progress, or failed.
    Run {
        /// The run as the daemon reports it.
        run: FixRun,
        /// The command for the user to run themselves.
        copy: Option<String>,
    },
}

/// Whether `run` belongs on `check`'s row: a Harness's card takes its
/// Install and its Sign-in, `gh`'s two rows one each.
fn is_for(check: CheckId, run: &FixRun) -> bool {
    match check {
        CheckId::Git => run.program == Program::Git,
        CheckId::GhInstalled => run.program == Program::Gh && run.kind == FixKind::Install,
        CheckId::GhSignedIn => run.program == Program::Gh && run.kind == FixKind::SignIn,
        CheckId::GlabInstalled => run.program == Program::Glab && run.kind == FixKind::Install,
        CheckId::GlabSignedIn => run.program == Program::Glab && run.kind == FixKind::SignIn,
        CheckId::Harness(harness) => run.program == Program::Harness(harness),
        _ => false,
    }
}

/// The host a `glab auth login --hostname <host>` command signs in to.
fn host_of(command: &str) -> Option<&str> {
    let mut words = command.split_whitespace();
    words.find(|word| *word == "--hostname")?;
    words.next()
}

/// The hosts `check` offers a terminal sign-in for, one per Sign-in whose
/// way is a [`Way::Terminal`]: empty for any other check.
pub(crate) fn terminal_hosts(check: &Check) -> Vec<HostSignIn> {
    check
        .fixes
        .iter()
        .filter_map(|fix| match fix {
            Fix::SignIn {
                program: Program::Glab,
                ways,
                copy,
            } if ways.iter().any(|step| step.way == Way::Terminal) => {
                host_of(copy).map(|host| HostSignIn {
                    host: host.to_owned(),
                    command: copy.clone(),
                })
            }
            _ => None,
        })
        .collect()
}

/// The ways of the Install or the Sign-in `check` offers, if it does.
fn offered(check: &Check) -> Option<(Program, FixKind, &[Step], &str)> {
    check.fixes.iter().find_map(|fix| match fix {
        Fix::Install {
            program,
            ways,
            copy,
        } => Some((*program, FixKind::Install, ways.as_slice(), copy.as_str())),
        Fix::SignIn {
            program,
            ways,
            copy,
        } => Some((*program, FixKind::SignIn, ways.as_slice(), copy.as_str())),
        _ => None,
    })
}

/// The buttons for `ways`.
fn choices(program: Program, kind: FixKind, ways: &[Step], again: bool) -> Vec<Choice> {
    ways.iter()
        .enumerate()
        .map(|(n, step)| Choice {
            way: step.way,
            label: if n == 0 {
                words::first_choice(kind, again).to_owned()
            } else {
                words::second_choice(kind, step.way, &step.from)
            },
            says: words::says(program, kind, step.way),
        })
        .collect()
}

/// What `check`'s row offers, with the daemon's `runs` and whether the row
/// is for this computer's Environment (`own`).
pub(crate) fn plan(check: &Check, runs: &[FixRun], own: bool) -> Plan {
    if !own {
        return Plan::Taken;
    }
    let copy = offered(check).map(|(.., copy)| copy.to_owned());
    if let Some(run) = runs.iter().find(|run| is_for(check.id, run)) {
        return Plan::Run {
            run: run.clone(),
            copy,
        };
    }
    let hosts = terminal_hosts(check);
    if !hosts.is_empty() {
        return Plan::Terminal { hosts };
    }
    match offered(check) {
        Some((program, kind, ways, _)) if !ways.is_empty() => Plan::Offer {
            program,
            kind,
            choices: choices(program, kind, ways, false),
        },
        _ => Plan::Taken,
    }
}

/// What a Harness's Sign-in again shows: the run, when one goes on, else
/// the buttons. `None` for a Harness with no sign-in of its own (Pi).
pub(crate) fn sign_in_again(harness: HarnessId, runs: &[FixRun]) -> Option<Plan> {
    let (ways, copy) = sign_in_ways(harness)?;
    let program = Program::Harness(harness);
    Some(match runs.iter().find(|run| run.program == program) {
        Some(run) => Plan::Run {
            run: run.clone(),
            copy: Some(copy.to_owned()),
        },
        None => Plan::Offer {
            program,
            kind: FixKind::SignIn,
            choices: choices(program, FixKind::SignIn, &ways, true),
        },
    })
}

/// The command that signs `harness` in, for the user to run themselves.
/// `None` for a Harness with no sign-in of its own.
pub(crate) fn sign_in_command(harness: HarnessId) -> Option<&'static str> {
    sign_in_ways(harness).map(|(_, copy)| copy)
}

/// The Sign-in ways of a Harness the daemon runs, for a Harness that is
/// signed in already: the report offers no Fix then, so the app names them,
/// from the same place the daemon's offer does.
fn sign_in_ways(harness: HarnessId) -> Option<(Vec<Step>, &'static str)> {
    let ways = harness_sign_in_ways(harness);
    let copy = match harness {
        HarnessId::ClaudeCode => "claude auth login",
        HarnessId::Codex => "codex login",
        HarnessId::Pi | HarnessId::Fake => return None,
    };
    Some((ways, copy))
}

/// Who `check` says the program is signed in as, if it does.
pub(crate) fn account(check: &Check) -> Option<&str> {
    check.facts.iter().find_map(|fact| match fact {
        Fact::Account(account) => Some(account.as_str()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_core::setup::{CheckState, Role, RunState};

    use super::*;
    use crate::model::setup::testing::check;

    fn step(way: Way, runs: &str, from: &str) -> Step {
        Step {
            way,
            runs: runs.to_owned(),
            from: from.to_owned(),
        }
    }

    fn install(program: Program, ways: Vec<Step>) -> Fix {
        Fix::Install {
            program,
            ways,
            copy: "brew install gh".to_owned(),
        }
    }

    fn run(program: Program, kind: FixKind, state: RunState) -> FixRun {
        FixRun {
            program,
            kind,
            way: Way::Vendor,
            state,
            details: Vec::new(),
        }
    }

    fn gh_missing() -> Check {
        check(
            CheckId::GhInstalled,
            CheckState::Pending,
            Role::Needed,
            vec![install(
                Program::Gh,
                vec![
                    step(Way::Homebrew, "brew install gh", "Homebrew"),
                    step(Way::Vendor, "download gh", "GitHub's release"),
                ],
            )],
        )
    }

    #[test]
    fn an_install_offers_its_main_way_first_and_homebrew_second() {
        let Plan::Offer { choices, .. } = plan(&gh_missing(), &[], true) else {
            panic!("an Install offers buttons");
        };

        assert_eq!(choices[0].label, "Install");
        assert_eq!(choices[0].way, Way::Homebrew);
        assert_eq!(choices[1].label, "Use GitHub's release");
    }

    #[test]
    fn homebrew_second_choice_reads_as_homebrew() {
        let check = check(
            CheckId::GhInstalled,
            CheckState::Pending,
            Role::Needed,
            vec![install(
                Program::Gh,
                vec![
                    step(Way::Vendor, "script", "the vendor"),
                    step(Way::Homebrew, "brew install gh", "Homebrew"),
                ],
            )],
        );

        let Plan::Offer { choices, .. } = plan(&check, &[], true) else {
            panic!("an Install offers buttons");
        };

        assert_eq!(choices[1].label, "Use Homebrew");
    }

    #[test]
    fn another_environment_keeps_the_fixes_the_user_takes() {
        assert_eq!(plan(&gh_missing(), &[], false), Plan::Taken);
        let running = run(Program::Gh, FixKind::Install, RunState::Running);
        assert_eq!(plan(&gh_missing(), &[running], false), Plan::Taken);
    }

    #[test]
    fn a_run_shows_on_its_own_row_only() {
        let sign_in = run(Program::Gh, FixKind::SignIn, RunState::Running);
        let signed_out = check(
            CheckId::GhSignedIn,
            CheckState::Pending,
            Role::Needed,
            Vec::new(),
        );

        assert!(matches!(
            plan(&signed_out, std::slice::from_ref(&sign_in), true),
            Plan::Run { .. }
        ));
        assert_eq!(
            plan(&gh_missing(), &[sign_in], true),
            plan(&gh_missing(), &[], true)
        );
    }

    #[test]
    fn claude_codes_sign_in_again_offers_the_console_account() {
        let Some(Plan::Offer { choices, .. }) = sign_in_again(HarnessId::ClaudeCode, &[]) else {
            panic!("Claude Code signs in again");
        };

        assert_eq!(choices[0].label, "Sign in again");
        assert_eq!(choices[1].way, Way::Console);
        assert_eq!(choices[1].label, "Use a Console account");
        assert!(sign_in_again(HarnessId::Pi, &[]).is_none(), "Pi has none");
    }

    #[test]
    fn claude_codes_sign_in_again_says_what_it_does_without_the_command() {
        let Some(Plan::Offer { choices, .. }) = sign_in_again(HarnessId::ClaudeCode, &[]) else {
            panic!("Claude Code signs in again");
        };

        assert_eq!(
            choices[0].says,
            "Opens Claude Code's sign-in in your browser"
        );
    }

    #[test]
    fn a_failed_run_keeps_the_command_to_copy() {
        let mut failed_run = run(
            Program::Harness(HarnessId::Codex),
            FixKind::SignIn,
            RunState::Failed {
                message: "Sign-in didn't finish.".to_owned(),
                lines: vec!["error".to_owned()],
            },
        );
        failed_run.way = Way::Vendor;

        let Some(Plan::Run { run, copy }) = sign_in_again(HarnessId::Codex, &[failed_run]) else {
            panic!("a run shows");
        };

        assert!(matches!(run.state, RunState::Failed { .. }));
        assert_eq!(copy.as_deref(), Some("codex login"));
    }

    /// The signed-out `glab` check, one Sign-in per host of `hosts`.
    fn glab_signed_out(hosts: &[&str]) -> Check {
        use super::testing::{glab_sign_in, glab_signed_out as state};
        check(
            CheckId::GlabSignedIn,
            state(hosts),
            Role::Optional,
            hosts.iter().map(|host| glab_sign_in(host)).collect(),
        )
    }

    #[test]
    fn glab_signed_out_offers_one_terminal_sign_in_per_host() {
        let check = glab_signed_out(&["gitlab.com", "git.acme.dev"]);

        let Plan::Terminal { hosts } = plan(&check, &[], true) else {
            panic!("a signed-out glab offers terminal sign-ins");
        };

        assert_eq!(
            hosts,
            [
                HostSignIn {
                    host: "gitlab.com".to_owned(),
                    command: "glab auth login --hostname gitlab.com".to_owned(),
                },
                HostSignIn {
                    host: "git.acme.dev".to_owned(),
                    command: "glab auth login --hostname git.acme.dev".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn glab_sign_in_stays_a_command_to_copy_on_another_environment() {
        let check = glab_signed_out(&["gitlab.com"]);

        assert_eq!(plan(&check, &[], false), Plan::Taken);
    }

    #[test]
    fn a_sign_in_without_a_hostname_offers_no_terminal_row() {
        let fix = Fix::SignIn {
            program: Program::Glab,
            ways: vec![step(Way::Terminal, "glab auth login", "glab")],
            copy: "glab auth login".to_owned(),
        };
        let check = check(
            CheckId::GlabSignedIn,
            CheckState::Pending,
            Role::Optional,
            vec![fix],
        );

        assert_eq!(terminal_hosts(&check), Vec::new());
    }

    #[test]
    fn glabs_install_runs_on_its_own_row_with_the_homebrew_line() {
        let installed = install(
            Program::Glab,
            vec![step(Way::Homebrew, "brew install glab", "Homebrew")],
        );
        let check = check(
            CheckId::GlabInstalled,
            CheckState::Pending,
            Role::Optional,
            vec![installed],
        );
        let own_run = run(Program::Glab, FixKind::Install, RunState::Running);
        let gh_run = run(Program::Gh, FixKind::Install, RunState::Running);

        let Plan::Offer { choices, .. } = plan(&check, &[gh_run], true) else {
            panic!("glab offers its install");
        };
        assert_eq!(choices[0].says, "Runs Homebrew's glab formula");
        assert!(matches!(plan(&check, &[own_run], true), Plan::Run { .. }));
    }
}
