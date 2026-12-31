//! Each setup check's name, each problem's words and each fix's label
//! (phase 15, Builder B), the footer's rollup, and the words of the
//! wizard's two project dialogs, Open GitHub project and Quick start,
//! from the catalogue's `setup.ftl`.

use ensemblr_client::settings::OwnerBlock;
use ensemblr_core::HarnessId;
use ensemblr_core::forge::Forge;
use ensemblr_core::root::ManagedDir;
use ensemblr_core::setup::{
    CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem, HostAccount, TokenSource,
};
use ensemblr_core::worktree::MIN_GIT_MERGE_TREE;
use ensemblr_lang::Msg;

use crate::model::setup::Summary;
use crate::strings::forge::forge_arg;
use crate::strings::settings;
use crate::strings::{msg, tr, tr_with};

/// A check's name; the forge CLI checks name their forge.
pub(crate) fn name(id: CheckId) -> String {
    match id {
        CheckId::Kaneo => tr("setup-name-kaneo").to_owned(),
        CheckId::Config => tr("setup-name-config").to_owned(),
        CheckId::Store => tr("setup-name-store").to_owned(),
        CheckId::Root => tr("setup-name-root").to_owned(),
        CheckId::Shell => tr("setup-name-shell").to_owned(),
        CheckId::Keyring => tr("setup-name-keyring").to_owned(),
        CheckId::Git => tr("setup-name-git").to_owned(),
        CheckId::GhInstalled => tr_with(
            "setup-name-forge-installed",
            &[forge_arg(Some(Forge::Github))],
        ),
        CheckId::GlabInstalled => tr_with(
            "setup-name-forge-installed",
            &[forge_arg(Some(Forge::Gitlab))],
        ),
        CheckId::GhSignedIn => tr_with(
            "setup-name-forge-signed-in",
            &[forge_arg(Some(Forge::Github))],
        ),
        CheckId::GlabSignedIn => tr_with(
            "setup-name-forge-signed-in",
            &[forge_arg(Some(Forge::Gitlab))],
        ),
        CheckId::Harness(harness) => harness_name(harness).to_owned(),
        CheckId::Linear => tr("setup-name-linear").to_owned(),
    }
}

/// A Harness's name.
pub(crate) fn harness_name(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "Claude Code",
        HarnessId::Codex => "Codex",
        HarnessId::Pi => "Pi",
        HarnessId::Muse => "Muse Code",
        HarnessId::Fake => tr("setup-harness-fake"),
    }
}

/// A check's state, as its pill says it.
pub(crate) fn state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Pending => tr("setup-state-pending"),
        CheckState::Running => tr("setup-state-running"),
        CheckState::Passed => tr("setup-state-passed"),
        CheckState::Warning(problem) => problem_word(problem),
        CheckState::Failed(CheckProblem::LinearNotConnected) => tr("setup-word-not-connected"),
        CheckState::Failed(_) => tr("setup-state-failed"),
    }
}

/// The pill of a Harness another one stands in for: its problem in a
/// pill's few words ("Not installed"), never a generic "Needs fixing".
pub(crate) fn stand_in_state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Failed(problem) | CheckState::Warning(problem) => problem_word(problem),
        other => self::state(other),
    }
}

/// A check's problem in a pill's few words, the same in Setup, Diagnostics
/// and the wizard.
pub(crate) fn problem_word(problem: &CheckProblem) -> &'static str {
    match problem {
        CheckProblem::KaneoReconnect
        | CheckProblem::KaneoSpecRefused
        | CheckProblem::KaneoUnreachable { .. }
        | CheckProblem::KaneoKeyAmbiguous { .. } => kaneo_problem_word(problem),
        CheckProblem::Harness { problem } => harness_problem_word(problem),
        CheckProblem::ConfigUnparseable { .. } => tr("setup-word-config-unparseable"),
        CheckProblem::Root { .. } => tr("setup-word-root"),
        CheckProblem::RootShared { .. } => tr("setup-word-root-shared"),
        CheckProblem::ShellFallback => tr("setup-word-shell-fallback"),
        CheckProblem::LowDisk { .. } => tr("setup-word-low-disk"),
        CheckProblem::KeyringUnavailable => tr("setup-word-keyring-unavailable"),
        CheckProblem::KeyringFallback => tr("setup-word-keyring-fallback"),
        CheckProblem::GitMissing | CheckProblem::GhMissing | CheckProblem::GlabMissing => {
            tr("setup-word-not-installed")
        }
        CheckProblem::GitOld { .. } => tr("setup-word-git-old"),
        CheckProblem::GlabOld { .. } => tr("setup-word-too-old"),
        CheckProblem::GhSignedOut | CheckProblem::GlabSignedOut { .. } => {
            tr("setup-word-not-signed-in")
        }
        CheckProblem::KaneoNotConnected | CheckProblem::LinearNotConnected => {
            tr("setup-word-not-connected")
        }
        CheckProblem::LinearReconnect { .. } => tr("setup-word-linear-reconnect"),
        CheckProblem::TimedOut => tr("setup-word-timed-out"),
        CheckProblem::Exited { .. } => tr("setup-word-exited"),
    }
}

/// A Kaneo check's `problem` in a pill's few words; anything but a refused
/// spec or a lost sign-in reads as unreachable.
fn kaneo_problem_word(problem: &CheckProblem) -> &'static str {
    match problem {
        CheckProblem::KaneoReconnect => tr("setup-word-kaneo-reconnect"),
        CheckProblem::KaneoSpecRefused => tr("setup-word-kaneo-spec-refused"),
        CheckProblem::KaneoKeyAmbiguous { .. } => tr("setup-word-kaneo-key-ambiguous"),
        _ => tr("setup-word-kaneo-unreachable"),
    }
}

/// A Harness check's `problem` in a pill's few words. Returns the words.
fn harness_problem_word(problem: &HarnessProblem) -> &'static str {
    match problem {
        HarnessProblem::NotInstalled => tr("setup-word-not-installed"),
        HarnessProblem::NotExecutable { .. } => tr("setup-word-harness-not-executable"),
        HarnessProblem::VersionUnreadable => tr("setup-word-harness-version-unreadable"),
        HarnessProblem::TooOld { .. } => tr("setup-word-too-old"),
        HarnessProblem::NotSignedIn => tr("setup-word-not-signed-in"),
        HarnessProblem::NoModels => tr("setup-word-harness-no-models"),
        HarnessProblem::ProbeTimedOut => tr("setup-word-timed-out"),
        HarnessProblem::ModelsUnreadable => MODELS_UNREADABLE_STATE.get(),
        HarnessProblem::Untested { .. } => UNTESTED.get(),
    }
}

/// A Harness that answered but whose models couldn't be read, under its
/// name in Setup and on the onboarding card.
pub(crate) const MODELS_UNREADABLE: Msg = msg("setup-models-unreadable");
/// The pill of that Harness: quiet, as the footer says it.
pub(crate) const MODELS_UNREADABLE_STATE: Msg = msg("setup-models-unreadable-state");
/// What Check again does for it, the line after that sentence.
pub(crate) const MODELS_UNREADABLE_NEXT: Msg = msg("setup-models-unreadable-next");

/// The line over a sign-in command for a Workspace on another Environment,
/// whose daemon this computer's Sign in can't reach.
pub(crate) fn run_on(environment: &str) -> String {
    tr_with("setup-run-on", &[("environment", environment.into())])
}

/// A Harness that runs on a version older than any Ensemblr was tested
/// with: muted, the same words in Setup, Diagnostics and Settings ›
/// Harnesses.
pub(crate) const UNTESTED: Msg = msg("setup-untested");
/// The tooltip of the mark on a Harness whose version is newer than any
/// Ensemblr was tested with (ADR 0228).
pub(crate) const NEWER: Msg = msg("setup-newer");

/// What a check that passed found, when it says nothing else.
pub(crate) fn passed(id: CheckId) -> String {
    match id {
        CheckId::Kaneo => tr("setup-passed-kaneo").to_owned(),
        CheckId::Config => tr("setup-passed-config").to_owned(),
        CheckId::Store => tr("setup-passed-store").to_owned(),
        CheckId::Root => tr("setup-passed-root").to_owned(),
        CheckId::Shell => tr("setup-passed-shell").to_owned(),
        CheckId::Keyring => tr("setup-passed-keyring").to_owned(),
        CheckId::Git | CheckId::GhInstalled | CheckId::GlabInstalled => {
            tr("setup-passed-installed").to_owned()
        }
        CheckId::GhSignedIn => tr_with(
            "setup-passed-forge-signed-in",
            &[forge_arg(Some(Forge::Github))],
        ),
        CheckId::GlabSignedIn => tr_with(
            "setup-passed-forge-signed-in",
            &[forge_arg(Some(Forge::Gitlab))],
        ),
        CheckId::Harness(_) => tr("setup-passed-harness").to_owned(),
        CheckId::Linear => tr("setup-passed-linear").to_owned(),
    }
}

/// What a pending check waits for.
pub(crate) fn pending(id: CheckId) -> &'static str {
    match id {
        CheckId::Shell | CheckId::Keyring | CheckId::Linear | CheckId::Kaneo => {
            tr("setup-pending-later")
        }
        _ => tr("setup-pending-not-checked"),
    }
}

/// What a check that warns or fails found.
pub(crate) fn problem(problem: &CheckProblem) -> String {
    environment_problem(problem)
        .or_else(|| forge_problem(problem))
        .or_else(|| service_problem(problem))
        .unwrap_or_default()
}

/// Problems with the root, the shell, the disk, the keyring and git.
///
/// `problem` is the check's problem. Returns its sentence, or `None` when it
/// is not one of these.
fn environment_problem(problem: &CheckProblem) -> Option<String> {
    Some(match problem {
        CheckProblem::ConfigUnparseable { line, column } => tr_with(
            "setup-problem-config-unparseable",
            &[
                ("line", line.to_string().into()),
                ("column", column.to_string().into()),
            ],
        ),
        CheckProblem::Root { problem } => settings::root_problem(*problem),
        CheckProblem::RootShared { dirs } => tr_with(
            "setup-problem-root-shared",
            &[("dirs", managed(dirs).into()), ("count", dirs.len().into())],
        ),
        CheckProblem::ShellFallback => tr("setup-problem-shell-fallback").to_owned(),
        CheckProblem::LowDisk { free } => {
            tr_with("setup-problem-low-disk", &[("free", bytes(*free).into())])
        }
        CheckProblem::KeyringUnavailable => tr("setup-problem-keyring-unavailable").to_owned(),
        CheckProblem::KeyringFallback => tr("setup-problem-keyring-fallback").to_owned(),
        CheckProblem::GitOld { version } => tr_with(
            "setup-problem-git-old",
            &[
                ("version", version.clone().into()),
                ("major", MIN_GIT_MERGE_TREE.0.to_string().into()),
                ("minor", MIN_GIT_MERGE_TREE.1.to_string().into()),
            ],
        ),
        CheckProblem::GitMissing => tr("setup-problem-git-missing").to_owned(),
        _ => return None,
    })
}

/// Problems with the GitHub and GitLab command-line tools.
///
/// `problem` is the check's problem. Returns its sentence, or `None` when it
/// is not one of these.
fn forge_problem(problem: &CheckProblem) -> Option<String> {
    Some(match problem {
        CheckProblem::GhMissing => tr_with(
            "setup-problem-forge-missing",
            &[forge_arg(Some(Forge::Github))],
        ),
        CheckProblem::GlabMissing => tr_with(
            "setup-problem-forge-missing",
            &[forge_arg(Some(Forge::Gitlab))],
        ),
        CheckProblem::GlabOld { minimum } => tr_with(
            "setup-problem-glab-old",
            &[("minimum", minimum.clone().into())],
        ),
        CheckProblem::GhSignedOut => tr_with(
            "setup-problem-forge-signed-out",
            &[forge_arg(Some(Forge::Github))],
        ),
        CheckProblem::GlabSignedOut { hosts } if hosts.is_empty() => tr_with(
            "setup-problem-forge-signed-out",
            &[forge_arg(Some(Forge::Gitlab))],
        ),
        CheckProblem::GlabSignedOut { hosts } => tr_with(
            "setup-problem-glab-signed-out-hosts",
            &[("hosts", hosts.join(", ").into())],
        ),
        _ => return None,
    })
}

/// Problems with a Harness, Linear and a check that ran out or exited.
///
/// `problem` is the check's problem. Returns its sentence, or `None` when it
/// is not one of these.
fn service_problem(problem: &CheckProblem) -> Option<String> {
    Some(match problem {
        CheckProblem::KaneoNotConnected => tr("setup-problem-kaneo-not-connected").to_owned(),
        CheckProblem::KaneoReconnect => tr("setup-problem-kaneo-reconnect").to_owned(),
        CheckProblem::KaneoSpecRefused => tr("setup-problem-kaneo-spec-refused").to_owned(),
        CheckProblem::KaneoUnreachable { .. } => tr("setup-problem-kaneo-unreachable").to_owned(),
        CheckProblem::KaneoKeyAmbiguous { key } => tr_with(
            "setup-problem-kaneo-key-ambiguous",
            &[("key", key.as_str().into())],
        ),
        CheckProblem::Harness { problem } => harness_problem(problem),
        CheckProblem::LinearNotConnected => tr("setup-problem-linear-not-connected").to_owned(),
        CheckProblem::LinearReconnect { count } => tr_with(
            "setup-problem-linear-reconnect",
            &[("count", (*count).into())],
        ),
        CheckProblem::TimedOut => tr("setup-problem-timed-out").to_owned(),
        CheckProblem::Exited {
            status: Some(status),
        } => tr_with(
            "setup-problem-exited",
            &[("status", status.to_string().into())],
        ),
        CheckProblem::Exited { status: None } => tr("setup-problem-exited-unknown").to_owned(),
        _ => return None,
    })
}

/// A Harness check's `problem` as a sentence. Returns the sentence.
pub(crate) fn harness_problem(problem: &HarnessProblem) -> String {
    match problem {
        HarnessProblem::NotInstalled => tr("setup-harness-problem-not-installed").to_owned(),
        HarnessProblem::NotExecutable { path } => tr_with(
            "setup-harness-problem-not-executable",
            &[("path", path.display().to_string().into())],
        ),
        HarnessProblem::VersionUnreadable => {
            tr("setup-harness-problem-version-unreadable").to_owned()
        }
        HarnessProblem::TooOld { needed } => tr_with(
            "setup-harness-problem-too-old",
            &[("version", needed.clone().into())],
        ),
        HarnessProblem::NotSignedIn => tr("setup-harness-problem-not-signed-in").to_owned(),
        HarnessProblem::NoModels => tr("setup-harness-problem-no-models").to_owned(),
        HarnessProblem::ProbeTimedOut => tr("setup-harness-problem-probe-timed-out").to_owned(),
        HarnessProblem::ModelsUnreadable => MODELS_UNREADABLE.get().to_owned(),
        HarnessProblem::Untested { version } => tr_with(
            "setup-harness-problem-untested",
            &[("version", version.clone().into())],
        ),
    }
}

/// The managed folders, named.
fn managed(dirs: &[ManagedDir]) -> String {
    let names: Vec<String> = dirs.iter().map(|dir| format!("{}/", dir.name())).collect();
    match names.as_slice() {
        [] => tr("setup-managed-none").to_owned(),
        [one] => one.clone(),
        [rest @ .., last] => tr_with(
            "setup-managed-list",
            &[("rest", rest.join(", ").into()), ("last", last.into())],
        ),
    }
}

/// A fix's button.
pub(crate) fn fix(fix: &Fix) -> String {
    match fix {
        Fix::Copy { .. } | Fix::Install { .. } | Fix::SignIn { .. } => {
            tr("setup-fix-run-in-terminal").to_owned()
        }
        Fix::OpenUrl { .. } => tr("setup-fix-open-instructions").to_owned(),
        Fix::OpenPane { pane } => tr_with(
            "setup-fix-open-pane",
            &[("pane", settings::pane_name(*pane).into())],
        ),
        Fix::OpenFile { .. } => tr("setup-fix-open-config").to_owned(),
        Fix::ChooseExecutable { .. } => tr("setup-fix-choose-program").to_owned(),
        Fix::ChooseRoot => tr("setup-fix-choose-root").to_owned(),
    }
}

/// A GitLab host's sign-in button: types its command in a Dock terminal.
pub(crate) const RUN_IN_TERMINAL: Msg = msg("setup-fix-run-in-terminal");

/// The toast after a fix's command was copied.
pub(crate) const COPIED: Msg = msg("setup-copied");

/// Runs one check again.
pub(crate) const RETRY: Msg = msg("setup-retry");
/// Diagnostics' one button that runs every check again.
pub(crate) const CHECK_ALL: Msg = msg("setup-check-all");

/// Under a command a fix offers.
pub(crate) const RUN_THEN_CHECK: Msg = msg("setup-run-then-check");

/// Returns `fact` as the line under a check shows it.
pub(crate) fn fact(fact: &Fact) -> String {
    match fact {
        Fact::Version(version) | Fact::NewerVersion(version) => {
            tr_with("setup-fact-version", &[("version", version.clone().into())])
        }
        Fact::Program(path) | Fact::Path(path) => path.display().to_string(),
        Fact::GitProtocol(protocol) => tr_with(
            "setup-fact-git-protocol",
            &[("protocol", protocol.to_uppercase().into())],
        ),
        Fact::Bytes(size) => bytes(*size),
        Fact::Accounts(accounts) => accounts
            .iter()
            .map(host_account)
            .collect::<Vec<_>>()
            .join(" · "),
        Fact::Account(account) => {
            tr_with("setup-fact-account", &[("account", account.clone().into())])
        }
    }
}

/// A signed-in host as the Git pane's account row names it: the login on the
/// host, or the host alone when the CLI didn't say the login.
pub(crate) fn account_on_host(account: &HostAccount) -> String {
    match &account.user {
        Some(user) => tr_with(
            "setup-fact-host-account",
            &[
                ("user", user.clone().into()),
                ("host", account.host.clone().into()),
            ],
        ),
        None => tr_with("setup-fact-host", &[("host", account.host.clone().into())]),
    }
}

/// Returns `account`, one `glab` is signed in to, as a line of a row shows
/// it: the login and the host, and the variable the token comes from when it
/// isn't `glab`'s own store.
fn host_account(account: &HostAccount) -> String {
    match (&account.user, &account.source) {
        (_, TokenSource::Stored) => account_on_host(account),
        (Some(user), TokenSource::Environment { variable }) => tr_with(
            "setup-fact-host-account-environment",
            &[
                ("user", user.clone().into()),
                ("host", account.host.clone().into()),
                ("variable", variable.clone().into()),
            ],
        ),
        (None, TokenSource::Environment { variable }) => tr_with(
            "setup-fact-host-environment",
            &[
                ("host", account.host.clone().into()),
                ("variable", variable.clone().into()),
            ],
        ),
    }
}

/// A size, in the unit that reads best.
pub(crate) fn bytes(size: u64) -> String {
    let mut value = size;
    let mut tenths = 0;
    let mut unit = None;
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1024 {
            break;
        }
        tenths = (value % 1024) * 10 / 1024;
        value /= 1024;
        unit = Some(next);
    }
    match unit {
        None => tr_with("setup-bytes-plain", &[("value", value.to_string().into())]),
        Some(unit) => {
            let shown = if value >= 10 {
                value.to_string()
            } else {
                format!(
                    "{value}{}{tenths}",
                    ensemblr_lang::current().decimal_separator()
                )
            };
            tr_with(
                "setup-bytes-unit",
                &[("value", shown.into()), ("unit", unit.into())],
            )
        }
    }
}

/// The footer popover's setup line.
pub(crate) fn summary(summary: Summary) -> String {
    match summary {
        Summary::Checking => tr("setup-summary-checking").to_owned(),
        Summary::Ready { to_look_at: 0 } => tr("setup-summary-ready").to_owned(),
        Summary::Ready { to_look_at } => {
            tr_with("setup-summary-looking", &[("count", to_look_at.into())])
        }
        Summary::NotReady { .. } => tr("setup-summary-not-ready").to_owned(),
    }
}

/// The popover's heading over the checks.
pub(crate) const SETUP: Msg = msg("setup-heading");

/// Opens Settings → Diagnostics.
pub(crate) const OPEN_DIAGNOSTICS: Msg = msg("setup-open-diagnostics");

/// Opens Settings.
pub(crate) const SETTINGS: Msg = msg("setup-settings");

/// The toast after a sign-in's terminal opened: whose Dock it is in.
pub(crate) fn terminal_started(workspace: &str) -> String {
    tr_with(
        "setup-fix-terminal-started",
        &[("workspace", workspace.into())],
    )
}

/// The toast after the diagnostics bundle was copied.
pub(crate) fn bundle_copied(saved: &std::path::Path) -> String {
    tr_with(
        "setup-bundle-copied",
        &[("path", saved.display().to_string().into())],
    )
}

/// Shows the saved bundle in its folder.
pub(crate) const SHOW_IN_FOLDER: Msg = msg("setup-show-in-folder");

/// Its Location row.
pub(crate) const LOCATION: Msg = msg("setup-location");

/// Where a clone or a new project goes when no folder was chosen and the
/// root isn't known yet.
pub(crate) const DEFAULT_FOLDER: Msg = msg("setup-default-folder");

/// Picks another folder.
pub(crate) const BROWSE: Msg = msg("setup-browse");

/// Its confirm button.
pub(crate) const CLONE: Msg = msg("setup-clone");

/// Its confirm button while the clone runs.
pub(crate) const CLONING: Msg = msg("setup-cloning");

/// The clone dialog closed while its clone runs.
pub(crate) const CLONE_GOES_ON: Msg = msg("setup-clone-goes-on");

/// Create project closed while the Project is made.
pub(crate) const CREATE_GOES_ON: Msg = msg("setup-create-goes-on");

/// Recent repos while the daemon is away.
pub(crate) const RECENT_OFFLINE: Msg = msg("setup-recent-offline");

/// The row that clones what was typed.
pub(crate) fn clone_typed(repository: &str) -> String {
    tr_with("setup-clone-typed", &[("repository", repository.into())])
}

/// The pill of a private repository.
pub(crate) const PRIVATE: Msg = msg("setup-private");

/// Quick start's title.
pub(crate) const QUICK_START_TITLE: Msg = msg("setup-quick-start-title");

/// Quick start's one line.
pub(crate) const QUICK_START_NOTE: Msg = msg("setup-quick-start-note");

/// Its name field.
pub(crate) const NAME: Msg = msg("setup-name");

/// The name's placeholder.
pub(crate) const NAME_PLACEHOLDER: Msg = msg("setup-name-placeholder");

/// Its parent folder row.
pub(crate) const PARENT: Msg = msg("setup-parent");

/// The Environment picker's tooltip in the flows that add a Project.
pub(crate) const ENVIRONMENT_TIP: Msg = msg("setup-environment-tip");

/// Quick start's line when asking `gh` for the owners failed, saying why.
pub(crate) fn kept_local(why: &str) -> String {
    tr_with("setup-kept-local", &[("why", why.into())])
}

/// Its confirm button.
pub(crate) const CREATE: Msg = msg("setup-create");
/// The Create button while the repository is made.
pub(crate) const CREATING: Msg = msg("setup-creating");

/// Why an organization can't take a new repository.
pub(crate) fn blocked(block: OwnerBlock) -> &'static str {
    match block {
        OwnerBlock::NoAccess => tr("setup-blocked-no-access"),
        OwnerBlock::OwnersOnly => tr("setup-blocked-owners-only"),
    }
}

/// A GitHub account the user owns, `login`, among the owners.
pub(crate) fn owner_you(login: &str) -> String {
    tr_with("setup-owner-you", &[("login", login.into())])
}

#[cfg(test)]
mod tests {
    use super::bytes;

    #[test]
    fn a_warning_says_what_it_warns_of_never_works() {
        use ensemblr_core::setup::{CheckProblem, CheckState};
        for problem in [
            CheckProblem::LowDisk { free: 1 },
            CheckProblem::ShellFallback,
            CheckProblem::KeyringFallback,
            CheckProblem::LinearNotConnected,
            CheckProblem::LinearReconnect { count: 1 },
            CheckProblem::RootShared { dirs: Vec::new() },
        ] {
            let said = super::state(&CheckState::Warning(problem.clone()));
            assert_ne!(said, "Works", "{problem:?}");
            assert_eq!(said, super::problem_word(&problem));
        }
    }

    #[test]
    fn a_harness_too_old_to_run_says_so_and_names_the_version_it_needs() {
        use crate::model::health::{Phrase, Problem};
        use crate::strings::{settings_rows, sidebar};
        use ensemblr_client::Readiness;
        use ensemblr_core::HarnessId;
        use ensemblr_core::setup::HarnessProblem;

        let problem = HarnessProblem::TooOld {
            needed: "1.5.5".to_owned(),
        };
        let readiness = Readiness::TooOld {
            version: "1.4.0".to_owned(),
            needed: "1.5.5".to_owned(),
        };
        let phrase = Phrase::Harness(HarnessId::Muse, Problem::TooOld);

        assert_eq!(super::harness_problem_word(&problem), "Too old");
        assert_eq!(
            super::harness_problem(&problem),
            "Ensemblr needs version 1.5.5 or later."
        );
        assert_eq!(settings_rows::harnesses::readiness(&readiness), "Too old");
        assert_eq!(sidebar::health(phrase), "Muse Code is too old");
        assert_eq!(sidebar::line_state(phrase), "Too old");
    }

    #[test]
    fn a_newer_harness_reads_ready_in_settings() {
        use crate::strings::settings_rows::harnesses::readiness;
        use ensemblr_client::{Readiness, VersionFit};

        let ready = |fit| Readiness::Ready {
            version: "9.0.0".to_owned(),
            fit,
        };

        assert_eq!(readiness(&ready(VersionFit::Newer)), "Ready");
        assert_eq!(readiness(&ready(VersionFit::Tested)), "Ready");
    }

    #[test]
    fn an_older_harness_reads_the_same_in_setup_diagnostics_and_settings() {
        use ensemblr_client::{Readiness, VersionFit};
        use ensemblr_core::setup::{CheckProblem, CheckState, HarnessProblem};

        let untested = CheckState::Warning(CheckProblem::Harness {
            problem: HarnessProblem::Untested {
                version: "1.0.0".to_owned(),
            },
        });
        let ready = Readiness::Ready {
            version: "1.0.0".to_owned(),
            fit: VersionFit::Older,
        };

        assert_eq!(super::state(&untested), "Works · untested version");
        let linear = CheckState::Warning(CheckProblem::LinearNotConnected);
        assert_eq!(super::state(&linear), "Not connected");
        assert_eq!(
            crate::strings::onboarding::state(&untested),
            super::UNTESTED
        );
        assert_eq!(
            crate::strings::settings_rows::harnesses::readiness(&ready),
            super::UNTESTED
        );
    }

    #[test]
    fn sizes_read_in_their_best_unit() {
        assert_eq!(bytes(512), "512 bytes");
        assert_eq!(bytes(1536), "1.5 KB");
        assert_eq!(bytes(300 * 1024 * 1024), "300 MB");
    }
}

#[cfg(test)]
mod stand_in_tests {
    use ensemblr_core::setup::{CheckProblem, CheckState, HarnessProblem};

    #[test]
    fn a_stand_in_harness_names_its_problem_not_needs_fixing() {
        let failed = |problem| CheckState::Failed(CheckProblem::Harness { problem });
        assert_eq!(
            super::stand_in_state(&failed(HarnessProblem::NotSignedIn)),
            "Not signed in"
        );
        assert_eq!(
            super::stand_in_state(&failed(HarnessProblem::NotInstalled)),
            "Not installed"
        );
        assert_eq!(super::stand_in_state(&CheckState::Passed), "Ready");
    }
}

#[cfg(test)]
mod forge_tests {
    use ensemblr_core::setup::{CheckProblem, Fact, HostAccount, TokenSource};

    use super::{fact, problem};

    #[test]
    fn glab_problems_say_merge_requests_and_name_the_hosts() {
        let missing = problem(&CheckProblem::GlabMissing);
        assert!(missing.contains("glab") && missing.contains("Merge requests"));
        let signed_out = problem(&CheckProblem::GlabSignedOut {
            hosts: vec!["gitlab.com".to_owned(), "git.acme.dev".to_owned()],
        });
        assert!(signed_out.contains("gitlab.com, git.acme.dev"));
        let none = problem(&CheckProblem::GlabSignedOut { hosts: Vec::new() });
        assert!(none.contains("isn't signed in") && !none.contains("to "));
        let old = problem(&CheckProblem::GlabOld {
            minimum: "1.122.0".to_owned(),
        });
        assert!(old.contains("1.122.0"));
        assert!(problem(&CheckProblem::GhMissing).contains("Pull requests"));
    }

    #[test]
    fn glab_accounts_read_one_per_host_with_the_variable_when_it_is_the_source() {
        let accounts = Fact::Accounts(vec![
            HostAccount {
                host: "gitlab.com".to_owned(),
                user: Some("sam".to_owned()),
                source: TokenSource::Stored,
            },
            HostAccount {
                host: "git.acme.dev".to_owned(),
                user: None,
                source: TokenSource::Environment {
                    variable: "GITLAB_TOKEN".to_owned(),
                },
            },
        ]);
        assert_eq!(
            fact(&accounts),
            "sam on gitlab.com · git.acme.dev, from GITLAB_TOKEN"
        );
    }
}

#[cfg(test)]
mod kaneo_tests {
    use super::*;
    /// Verifies kaneo spec refusal names supported floor; takes no inputs and returns nothing.
    #[test]
    fn kaneo_spec_refusal_names_supported_floor() {
        assert!(problem(&CheckProblem::KaneoSpecRefused).contains("v2.29.3"));
    }
}
