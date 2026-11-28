//! Each setup check's name, each problem's words and each fix's label
//! (phase 15, Builder B), the footer's rollup, and the words of the
//! wizard's two project dialogs, Open GitHub project and Quick start.

use ensemblr_client::settings::OwnerBlock;
use ensemblr_core::HarnessId;
use ensemblr_core::root::ManagedDir;
use ensemblr_core::setup::{CheckId, CheckProblem, CheckState, Fact, Fix, HarnessProblem};
use ensemblr_core::worktree::MIN_GIT_MERGE_TREE;

use crate::model::setup::Summary;
use crate::strings::settings;

/// A check's name.
pub(crate) const fn name(id: CheckId) -> &'static str {
    match id {
        CheckId::Config => "config.json",
        CheckId::Store => "Ensemblr's store",
        CheckId::Root => "Root folder",
        CheckId::Shell => "Login shell",
        CheckId::Keyring => "Keyring",
        CheckId::Git => "Git",
        CheckId::GhInstalled => "GitHub CLI",
        CheckId::GhSignedIn => "GitHub sign-in",
        CheckId::Harness(harness) => harness_name(harness),
        CheckId::Linear => "Linear",
    }
}

/// A Harness's name.
pub(crate) const fn harness_name(harness: HarnessId) -> &'static str {
    match harness {
        HarnessId::ClaudeCode => "Claude Code",
        HarnessId::Codex => "Codex",
        HarnessId::Pi => "Pi",
        HarnessId::Fake => "Test agent",
    }
}

/// A check's state, as its pill says it.
pub(crate) const fn state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Pending => "Not checked",
        CheckState::Running => "Checking",
        CheckState::Passed => "Ready",
        // A warning says what it warns of: "Works" beside a warning mark
        // read as two answers.
        CheckState::Warning(problem) => problem_word(problem),
        CheckState::Failed(CheckProblem::LinearNotConnected) => "Not connected",
        CheckState::Failed(_) => "Needs fixing",
    }
}

/// The pill of a Harness another one stands in for: its problem in a
/// pill's few words ("Not installed"), never a generic "Needs fixing".
pub(crate) const fn stand_in_state(state: &CheckState) -> &'static str {
    match state {
        CheckState::Failed(problem) | CheckState::Warning(problem) => problem_word(problem),
        other => self::state(other),
    }
}

/// A check's problem in a pill's few words, the same in Setup, Diagnostics
/// and the wizard.
pub(crate) const fn problem_word(problem: &CheckProblem) -> &'static str {
    match problem {
        CheckProblem::Harness { problem } => harness_problem_word(problem),
        CheckProblem::ConfigUnparseable { .. } => "Doesn't read",
        CheckProblem::Root { .. } => "Can't be used",
        CheckProblem::RootShared { .. } => "Folder in use",
        CheckProblem::ShellFallback => "Default PATH",
        CheckProblem::LowDisk { .. } => "Low on space",
        CheckProblem::KeyringUnavailable => "Not answering",
        CheckProblem::KeyringFallback => "Kept in a file",
        CheckProblem::GitMissing | CheckProblem::GhMissing => "Not installed",
        CheckProblem::GitOld { .. } => "Too old for worktrees",
        CheckProblem::GhSignedOut => "Not signed in",
        CheckProblem::LinearNotConnected => "Not connected",
        CheckProblem::LinearReconnect { .. } => "Needs signing in again",
        CheckProblem::TimedOut => "Didn't answer",
        CheckProblem::Exited { .. } => "Failed",
    }
}

/// A Harness check's problem in a pill's few words.
const fn harness_problem_word(problem: &HarnessProblem) -> &'static str {
    match problem {
        HarnessProblem::NotInstalled => "Not installed",
        HarnessProblem::NotExecutable { .. } => "Can't be run",
        HarnessProblem::VersionUnreadable => "Version unknown",
        HarnessProblem::NotSignedIn => "Not signed in",
        HarnessProblem::NoModels => "No models",
        HarnessProblem::ProbeTimedOut => "Didn't answer",
        HarnessProblem::Untested { .. } => UNTESTED,
    }
}

/// A Harness that answered but whose models couldn't be read, under its
/// name in Setup and on the onboarding card. The daemon words this check
/// as a timeout; the app words it from the Harness's readiness.
pub(crate) const MODELS_UNREADABLE: &str = "It answered, but Ensemblr couldn't read its models.";
/// The pill of that Harness: quiet, as the footer says it.
pub(crate) const MODELS_UNREADABLE_STATE: &str = "Models unreadable";
/// What Check again does for it, the line after that sentence.
pub(crate) const MODELS_UNREADABLE_NEXT: &str = "Check again asks it for its models once more.";

/// The line over a sign-in command for a Workspace on another Environment,
/// whose daemon this computer's Sign in can't reach.
pub(crate) fn run_on(environment: &str) -> String {
    format!("Run this on {environment}:")
}

/// A Harness that runs on a version Ensemblr wasn't tested with: muted,
/// the same words in Setup, Diagnostics and Settings › Harnesses.
pub(crate) const UNTESTED: &str = "Works · untested version";

/// What a check that passed found, when it says nothing else.
pub(crate) const fn passed(id: CheckId) -> &'static str {
    match id {
        CheckId::Config => "Read without problems.",
        CheckId::Store => "Open.",
        CheckId::Root => "Ensemblr can keep its clones and Workspaces here.",
        CheckId::Shell => "Your login shell's PATH reaches every agent.",
        CheckId::Keyring => "Secrets are kept in the system keyring.",
        CheckId::Git | CheckId::GhInstalled => "Installed.",
        CheckId::GhSignedIn => "Signed in to github.com.",
        CheckId::Harness(_) => "Installed and signed in.",
        CheckId::Linear => "Connected.",
    }
}

/// What a pending check waits for.
pub(crate) const fn pending(id: CheckId) -> &'static str {
    match id {
        CheckId::Shell | CheckId::Keyring | CheckId::Linear => "Arrives in a later version.",
        _ => "Not checked yet.",
    }
}

/// What a check that warns or fails found.
pub(crate) fn problem(problem: &CheckProblem) -> String {
    match problem {
        CheckProblem::ConfigUnparseable { line, column } => format!(
            "config.json doesn't read at line {line}, column {column}. Ensemblr uses its last \
             good copy until it's fixed."
        ),
        CheckProblem::Root { problem } => settings::root_problem(*problem),
        CheckProblem::RootShared { dirs } => format!(
            "{} already {} something: another copy of Ensemblr may use this folder.",
            managed(dirs),
            if dirs.len() == 1 { "holds" } else { "hold" }
        ),
        CheckProblem::ShellFallback => {
            "Your login shell's PATH couldn't be read, so agents get Ensemblr's own.".to_owned()
        }
        CheckProblem::LowDisk { free } => {
            format!("Only {} free where Ensemblr keeps its store.", bytes(*free))
        }
        CheckProblem::KeyringUnavailable => "The system keyring doesn't answer.".to_owned(),
        CheckProblem::KeyringFallback => {
            "Secrets are kept in Ensemblr's own file, as you chose.".to_owned()
        }
        CheckProblem::GitOld { version } => format!(
            "Git {version} is older than {}.{}, so a Child worktree can't merge back.",
            MIN_GIT_MERGE_TREE.0, MIN_GIT_MERGE_TREE.1
        ),
        CheckProblem::GitMissing => {
            "Git isn't installed. Ensemblr needs it for Workspaces.".to_owned()
        }
        CheckProblem::GhMissing => {
            "The GitHub CLI isn't installed. Pull requests won't work without it.".to_owned()
        }
        CheckProblem::GhSignedOut => {
            "The GitHub CLI isn't signed in. Pull requests won't work until it is.".to_owned()
        }
        CheckProblem::Harness { problem } => harness_problem(problem),
        CheckProblem::LinearNotConnected => "No Linear account is connected.".to_owned(),
        CheckProblem::LinearReconnect { count } => format!(
            "{count} Linear {} to connect again.",
            if *count == 1 {
                "account needs"
            } else {
                "accounts need"
            }
        ),
        CheckProblem::TimedOut => "It didn't answer within 10 seconds.".to_owned(),
        CheckProblem::Exited {
            status: Some(status),
        } => {
            format!("The check's command failed with status {status}.")
        }
        CheckProblem::Exited { status: None } => "The check couldn't run.".to_owned(),
    }
}

fn harness_problem(problem: &HarnessProblem) -> String {
    match problem {
        HarnessProblem::NotInstalled => "Not installed.".to_owned(),
        HarnessProblem::NotExecutable { path } => {
            format!("{} can't be run.", path.display())
        }
        HarnessProblem::VersionUnreadable => "It ran but didn't say its version.".to_owned(),
        HarnessProblem::NotSignedIn => "Not signed in.".to_owned(),
        HarnessProblem::NoModels => "It offers no model Ensemblr may run.".to_owned(),
        HarnessProblem::ProbeTimedOut => "It didn't answer in time.".to_owned(),
        HarnessProblem::Untested { version } => {
            format!("Version {version} hasn't been tested with Ensemblr yet.")
        }
    }
}

/// The managed folders, named.
fn managed(dirs: &[ManagedDir]) -> String {
    let names: Vec<String> = dirs.iter().map(|dir| format!("{}/", dir.name())).collect();
    match names.as_slice() {
        [] => "The folder".to_owned(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A fix's button.
pub(crate) fn fix(fix: &Fix) -> String {
    match fix {
        // A command to run shows in a command box with its own Copy; no
        // row draws a button for one.
        Fix::Copy { .. } | Fix::Install { .. } | Fix::SignIn { .. } => {
            "Run in a terminal".to_owned()
        }
        Fix::OpenUrl { .. } => "Open instructions".to_owned(),
        Fix::OpenPane { pane } => format!("Open {}", settings::pane_name(*pane)),
        Fix::OpenFile { .. } => "Open config.json".to_owned(),
        Fix::ChooseExecutable { .. } => "Choose program".to_owned(),
        Fix::ChooseRoot => "Choose another folder".to_owned(),
    }
}

/// The toast after a fix's command was copied.
pub(crate) const COPIED: &str = "Copied. Run it in a terminal, then check again.";

/// Runs one check again.
pub(crate) const RETRY: &str = "Check again";
/// Diagnostics' one button that runs every check again.
pub(crate) const CHECK_ALL: &str = "Check all again";

/// Under a command a fix offers.
pub(crate) const RUN_THEN_CHECK: &str = "Run this in a terminal, then choose Check again:";

/// A fact, as the line under a check shows it.
pub(crate) fn fact(fact: &Fact) -> String {
    match fact {
        Fact::Version(version) => format!("Version {version}"),
        Fact::Program(path) | Fact::Path(path) => path.display().to_string(),
        Fact::Bytes(size) => bytes(*size),
        Fact::Count(count) => count.to_string(),
        Fact::Account(account) => format!("Signed in as {account}"),
    }
}

/// A size, in the unit that reads best.
pub(crate) fn bytes(size: u64) -> String {
    let mut value = size;
    let mut tenths = 0;
    let mut unit = "bytes";
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1024 {
            break;
        }
        tenths = (value % 1024) * 10 / 1024;
        value /= 1024;
        unit = next;
    }
    if unit == "bytes" || value >= 10 {
        format!("{value} {unit}")
    } else {
        format!("{value}.{tenths} {unit}")
    }
}

/// The footer popover's setup line.
pub(crate) fn summary(summary: Summary) -> String {
    match summary {
        Summary::Checking => "Checking setup…".to_owned(),
        Summary::Ready { to_look_at: 0 } => "Set up and ready".to_owned(),
        Summary::Ready { to_look_at: 1 } => "Ready, with 1 thing to look at".to_owned(),
        Summary::Ready { to_look_at } => format!("Ready, with {to_look_at} things to look at"),
        Summary::NotReady { .. } => "No agent is ready yet".to_owned(),
    }
}

/// The popover's heading over the checks.
pub(crate) const SETUP: &str = "Setup";

/// Opens Settings → Diagnostics.
pub(crate) const OPEN_DIAGNOSTICS: &str = "Open Diagnostics";

/// Opens Settings.
pub(crate) const SETTINGS: &str = "Settings";

/// The toast after the diagnostics bundle was copied.
pub(crate) fn bundle_copied(saved: &std::path::Path) -> String {
    format!(
        "Copied the diagnostics bundle. Saved to {}.",
        saved.display()
    )
}

/// Shows the saved bundle in its folder.
pub(crate) const SHOW_IN_FOLDER: &str = "Show in folder";

// The wizard's project dialogs (phase 15 §1.6).

/// Open GitHub project's title.
pub(crate) const GITHUB_TITLE: &str = "Clone GitHub repo";

/// The label above its filter.
pub(crate) const REPOSITORY_URL: &str = "Repository URL";

/// Its filter.
pub(crate) const GITHUB_FILTER: &str = "Search repos or paste URL";

/// The label above its list.
pub(crate) const RECENT: &str = "Recent repos";

/// Its Location row.
pub(crate) const LOCATION: &str = "Location";

/// Where a clone or a new project goes when no folder was chosen and the
/// root isn't known yet.
pub(crate) const DEFAULT_FOLDER: &str = "Ensemblr's repos folder";

/// Picks another folder.
pub(crate) const BROWSE: &str = "Browse";

/// Its confirm button.
pub(crate) const CLONE: &str = "Clone repo";

/// Its confirm button while the clone runs.
pub(crate) const CLONING: &str = "Cloning…";

/// The clone dialog closed while its clone runs.
pub(crate) const CLONE_GOES_ON: &str =
    "Still cloning. Its first Workspace opens when the clone is done.";

/// Create project closed while the Project is made.
pub(crate) const CREATE_GOES_ON: &str =
    "Still creating the Project. Its first Workspace opens when it's ready.";

/// While the list loads.
pub(crate) const LOADING: &str = "Asking GitHub for your repositories…";

/// Recent repos while the daemon is away.
pub(crate) const RECENT_OFFLINE: &str = "Your repositories show here once Ensemblr reconnects.";

/// When the filter leaves nothing.
pub(crate) const NO_REPOSITORIES: &str =
    "No repository matches. Paste owner/name or a URL to clone it.";

/// The row that clones what was typed.
pub(crate) fn clone_typed(repository: &str) -> String {
    format!("Clone {repository}")
}

/// The pill of a private repository.
pub(crate) const PRIVATE: &str = "Private";

/// Quick start's title.
pub(crate) const QUICK_START_TITLE: &str = "Create Project";

/// Quick start's one line.
pub(crate) const QUICK_START_NOTE: &str =
    "Create a local folder and initialize a new git repository.";

/// Its name field.
pub(crate) const NAME: &str = "Project name";

/// The name's placeholder.
pub(crate) const NAME_PLACEHOLDER: &str = "my-new-project";

/// Its parent folder row.
pub(crate) const PARENT: &str = "Parent folder";

/// Its owner picker.
pub(crate) const OWNER: &str = "GitHub owner";

/// The owner select while `gh` is asked for the owners.
pub(crate) const OWNERS_LOADING: &str = "Asking GitHub for your accounts…";

/// The Environment picker's tooltip in the flows that add a Project.
pub(crate) const ENVIRONMENT_TIP: &str = "Choose the computer the Project goes on";

/// The owner picker's note when there is no owner to choose.
pub(crate) const LOCAL_ONLY: &str = "Stays on this computer: GitHub isn't signed in.";

/// Quick start's line when asking `gh` for the owners failed, saying why.
pub(crate) fn kept_local(why: &str) -> String {
    format!("Stays on this computer: {why}")
}

/// Its confirm button.
pub(crate) const CREATE: &str = "Create";
/// The Create button while the repository is made.
pub(crate) const CREATING: &str = "Creating…";

/// Why an organization can't take a new repository.
pub(crate) const fn blocked(block: OwnerBlock) -> &'static str {
    match block {
        OwnerBlock::NoAccess => "No access",
        OwnerBlock::OwnersOnly => "Owners only",
    }
}

/// The user, among the owners.
pub(crate) const YOU: &str = "you";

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
    fn an_untested_harness_reads_the_same_in_setup_diagnostics_and_settings() {
        use ensemblr_client::Readiness;
        use ensemblr_core::setup::{CheckProblem, CheckState, HarnessProblem};

        let untested = CheckState::Warning(CheckProblem::Harness {
            problem: HarnessProblem::Untested {
                version: "9.0.0".to_owned(),
            },
        });
        let ready = Readiness::Ready {
            version: "9.0.0".to_owned(),
            untested: true,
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
