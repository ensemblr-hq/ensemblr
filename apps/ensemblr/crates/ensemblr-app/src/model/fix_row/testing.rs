//! Reports with Installs and Sign-ins in them, for the view-model tests and
//! the snapshot scenes (phase 20 §D): what the daemon's report says on a
//! Mac with nothing installed, and the runs that follow.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{
    Check, CheckId, CheckProblem, CheckState, Fix, FixKind, FixRun, HarnessProblem, Program, Role,
    RunState, SetupReport, Step, Way,
};

use crate::model::setup::testing::check;

/// A way of doing a Fix.
pub(crate) fn step(way: Way, runs: &str, from: &str) -> Step {
    Step {
        way,
        runs: runs.to_owned(),
        from: from.to_owned(),
    }
}

/// A run of `program`'s `kind`, by the vendor's way, that printed a line.
pub(crate) fn run(program: Program, kind: FixKind, state: RunState) -> FixRun {
    FixRun {
        program,
        kind,
        way: Way::Vendor,
        state,
        details: vec![
            "Downloading the installer…".to_owned(),
            "Unpacking…".to_owned(),
        ],
    }
}

/// A failed run's state, with the lines it printed last.
pub(crate) fn failure(message: &str, lines: &[&str]) -> RunState {
    RunState::Failed {
        message: message.to_owned(),
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
    }
}

/// `harness`'s check in `state`, one of the Harnesses, with `fixes`.
pub(crate) fn harness(harness: HarnessId, state: CheckState, fixes: Vec<Fix>) -> Check {
    check(CheckId::Harness(harness), state, Role::OneOf, fixes)
}

/// A Harness that isn't installed.
pub(crate) fn not_installed() -> CheckState {
    CheckState::Failed(CheckProblem::Harness {
        problem: HarnessProblem::NotInstalled,
    })
}

/// A Harness that isn't signed in.
pub(crate) fn signed_out() -> CheckState {
    CheckState::Failed(CheckProblem::Harness {
        problem: HarnessProblem::NotSignedIn,
    })
}

/// Claude Code's Install: Anthropic's script, and Homebrew.
pub(crate) fn claude_install() -> Fix {
    Fix::Install {
        program: Program::Harness(HarnessId::ClaudeCode),
        ways: vec![
            step(
                Way::Vendor,
                "curl -fsSL https://claude.ai/install.sh | bash",
                "Anthropic",
            ),
            step(Way::Homebrew, "brew install --cask claude-code", "Homebrew"),
        ],
        copy: "curl -fsSL https://claude.ai/install.sh | bash".to_owned(),
    }
}

/// Claude Code's Sign-in: its own account, and an Anthropic Console one.
pub(crate) fn claude_sign_in() -> Fix {
    Fix::SignIn {
        program: Program::Harness(HarnessId::ClaudeCode),
        ways: ensemblr_core::setup::harness_sign_in_ways(HarnessId::ClaudeCode),
        copy: "claude auth login".to_owned(),
    }
}

/// Codex's Install.
pub(crate) fn codex_install() -> Fix {
    Fix::Install {
        program: Program::Harness(HarnessId::Codex),
        ways: vec![step(
            Way::Vendor,
            "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
            "OpenAI",
        )],
        copy: "curl -fsSL https://chatgpt.com/codex/install.sh | sh".to_owned(),
    }
}

/// Codex's Sign-in.
pub(crate) fn codex_sign_in() -> Fix {
    Fix::SignIn {
        program: Program::Harness(HarnessId::Codex),
        ways: ensemblr_core::setup::harness_sign_in_ways(HarnessId::Codex),
        copy: "codex login".to_owned(),
    }
}

/// git's Install: the Command Line Tools.
pub(crate) fn git_install() -> Fix {
    Fix::Install {
        program: Program::Git,
        ways: vec![step(
            Way::Vendor,
            "xcode-select --install",
            "Apple's Command Line Tools",
        )],
        copy: "xcode-select --install".to_owned(),
    }
}

/// `gh`'s Install: Homebrew first when `brew`, else GitHub's release.
pub(crate) fn gh_install(brew: bool) -> Fix {
    let release = step(
        Way::Vendor,
        "download the latest gh from github.com/cli/cli, check it and unpack it to ~/.local/bin/gh",
        "GitHub's release",
    );
    let ways = if brew {
        vec![step(Way::Homebrew, "brew install gh", "Homebrew"), release]
    } else {
        vec![release]
    };
    Fix::Install {
        program: Program::Gh,
        ways,
        copy: "open https://cli.github.com/".to_owned(),
    }
}

/// `gh`'s Sign-in.
pub(crate) fn gh_sign_in() -> Fix {
    Fix::SignIn {
        program: Program::Gh,
        ways: vec![step(
            Way::Vendor,
            "gh auth login --hostname github.com --git-protocol https --web",
            "GitHub, in your browser",
        )],
        copy: "gh auth login --hostname github.com".to_owned(),
    }
}

/// git missing.
pub(crate) const fn missing() -> CheckState {
    CheckState::Failed(CheckProblem::GitMissing)
}

/// `gh` missing: its own problem, not git's.
pub(crate) const fn gh_missing() -> CheckState {
    CheckState::Failed(CheckProblem::GhMissing)
}
/// `gh` signed out.
pub(crate) const fn gh_signed_out() -> CheckState {
    CheckState::Failed(CheckProblem::GhSignedOut)
}

/// The GitHub step's three checks in the states given, each failing one
/// with the Fix the daemon offers it (`brew`: Homebrew is found).
pub(crate) fn github(
    git: CheckState,
    installed: CheckState,
    signed_in: CheckState,
    brew: bool,
) -> Vec<Check> {
    let with = |id, state: CheckState, fix: Fix| {
        let fixes = if state == CheckState::Passed {
            Vec::new()
        } else {
            vec![fix]
        };
        check(id, state, Role::Needed, fixes)
    };
    vec![
        with(CheckId::Git, git, git_install()),
        with(CheckId::GhInstalled, installed, gh_install(brew)),
        with(CheckId::GhSignedIn, signed_in, gh_sign_in()),
    ]
}

/// `report` with `checks` in place of its checks of the same ids, and
/// `runs` as its runs.
pub(crate) fn with(report: SetupReport, checks: Vec<Check>, runs: Vec<FixRun>) -> SetupReport {
    let mut merged = report.checks;
    for new in checks {
        match merged.iter_mut().find(|check| check.id == new.id) {
            Some(old) => *old = new,
            None => merged.push(new),
        }
    }
    SetupReport {
        checks: merged,
        runs,
        ..report
    }
}
