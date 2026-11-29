//! What Diagnostics says of each thing that works or doesn't, as one
//! pattern: a capitalised word with a tone for its dot, and the reason, if
//! any, for the line under it.

use concierge_client::claude::{how_signed_in, sign_in_target, version_text};
use concierge_client::harness;
use concierge_client::{
    ClaudeCheck, ClaudeStatus, GrantAvailability, HarnessCheck, HarnessStatus, SignInProgress,
    Support,
};
use concierge_core::Harness;

use super::{LayerShell, connection_text};
use crate::hotkey::OFF_SWITCH;
use crate::model::status::{Connection, Hotkey};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// The colour of a status's dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// It works.
    Good,
    /// It doesn't, and something is missing for it.
    Warning,
    /// It mustn't be trusted, as a control file anyone else can read.
    Danger,
    /// A fact, or not known yet.
    Muted,
}

/// The lead-in to the command that signs a Harness in by hand.
const SIGN_IN_OR_RUN: Msg = msg("diagnostics-sign-in-or-run");

/// One status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Status {
    pub(crate) tone: Tone,
    /// One capitalised word or two, such as "Available".
    pub(crate) word: String,
    /// Why, or what provides it, as a sentence.
    pub(crate) reason: Option<String>,
    /// A command to run in a terminal, drawn in a command box under the
    /// reason, which then ends in a colon.
    pub(crate) command: Option<String>,
}

impl Status {
    fn new(tone: Tone, word: &str, reason: Option<String>) -> Self {
        Self {
            tone,
            word: word.to_owned(),
            reason: reason.map(|reason| sentence(&reason)),
            command: None,
        }
    }

    /// `self` with `command` for the user to run, after `reason`.
    fn with_command(mut self, command: &str) -> Self {
        self.command = Some(command.to_owned());
        self
    }

    /// [`Self::with_command`], when there is one.
    fn with_command_of(self, command: Option<&str>) -> Self {
        command.map_or(self.clone(), |command| self.with_command(command))
    }
}

/// Whether the daemon answers.
pub(crate) fn daemon(connection: &Connection) -> Status {
    match connection {
        Connection::Ready => Status::new(Tone::Good, tr("diagnostics-word-running"), None),
        Connection::Connecting | Connection::Reconnecting => {
            Status::new(Tone::Muted, tr("diagnostics-word-connecting"), None)
        }
        other => Status::new(
            Tone::Warning,
            tr("diagnostics-word-not-reachable"),
            Some(connection_text(other)),
        ),
    }
}

/// The version of `claude` when Concierge doesn't support it, with how to
/// update it. `None` when it is recent enough and the version is a fact.
pub(crate) fn outdated(check: &ClaudeCheck) -> Option<Status> {
    check.outdated.then(|| {
        too_old(
            check.version.as_deref(),
            &check.oldest_supported,
            TooOld::Claude,
        )
    })
}

/// The version of `codex` or `pi` when Concierge doesn't support it, as
/// [`outdated`] says it of `claude`.
pub(crate) fn harness_outdated(check: &HarnessCheck) -> Option<Status> {
    check.outdated.then(|| {
        too_old(
            check.version.as_deref(),
            &check.oldest_supported,
            TooOld::Harness,
        )
    })
}

/// Which Harness a version too old belongs to, which decides how to update it.
#[derive(Clone, Copy)]
enum TooOld {
    /// `claude`, which updates itself with a command.
    Claude,
    /// `codex` or `pi`.
    Harness,
}

/// The status of a version older than `oldest_supported`, with how to update it.
fn too_old(version: Option<&str>, oldest_supported: &str, which: TooOld) -> Status {
    let id_args = &[("oldest", oldest_supported.into())];
    let reason = match which {
        TooOld::Claude => tr_with("diagnostics-too-old-claude", id_args),
        TooOld::Harness => tr_with("diagnostics-too-old-harness", id_args),
    };
    Status::new(
        Tone::Warning,
        version.unwrap_or(tr("diagnostics-word-unknown")),
        Some(reason),
    )
}

/// The version `codex` or `pi` reports, as a fact.
pub(crate) fn harness_version(check: &HarnessCheck) -> String {
    harness::version_text(check).unwrap_or_else(|| tr("diagnostics-word-unknown").to_owned())
}

/// A Codex or Pi this Machine doesn't have. One Harness is enough, so it is a
/// fact, not a warning; the daemon picks one up by itself once it's there.
pub(crate) fn not_installed(harness: Harness) -> Status {
    Status::new(
        Tone::Muted,
        tr("diagnostics-word-not-installed"),
        Some(tr_with(
            "diagnostics-not-installed-reason",
            &[("program", harness.program().into())],
        )),
    )
}

/// Whether `codex` is signed in, or `pi` offers a model to run Tasks on,
/// which is what signed in means for Pi.
pub(crate) fn harness_signed_in(check: &HarnessCheck) -> Status {
    match &check.status {
        HarnessStatus::Ready => Status::new(
            Tone::Good,
            tr("diagnostics-word-yes"),
            (check.harness == Harness::Pi).then(|| tr("diagnostics-pi-signed-in").to_owned()),
        ),
        HarnessStatus::LoggedOut => Status::new(
            Tone::Warning,
            tr("diagnostics-word-no"),
            Some(match harness::sign_in_terminal(check.harness) {
                Some(_) => SIGN_IN_OR_RUN.get().to_owned(),
                None => harness::sign_in_step(check.harness).to_owned(),
            }),
        )
        .with_command_of(harness::sign_in_terminal(check.harness)),
        HarnessStatus::Missing => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unknown"),
            Some(tr_with(
                "diagnostics-program-missing",
                &[("program", check.harness.program().into())],
            )),
        ),
        HarnessStatus::Unknown { message } => Status::new(
            Tone::Muted,
            tr("diagnostics-word-unknown"),
            Some(message.clone()),
        ),
    }
}

/// The version `claude` reports, as a fact: "Unknown" when it said none.
pub(crate) fn version(check: &ClaudeCheck) -> String {
    version_text(check).unwrap_or_else(|| tr("diagnostics-word-unknown").to_owned())
}

/// Whether `claude` is signed in, and how. The account's email isn't
/// there: the daemon leaves it out of its diagnostics.
pub(crate) fn signed_in(check: &ClaudeCheck) -> Status {
    match &check.status {
        ClaudeStatus::Ready => Status::new(
            Tone::Good,
            tr("diagnostics-word-yes"),
            check.account.as_ref().map(|account| {
                tr_with(
                    "diagnostics-signed-in-with",
                    &[("how", how_signed_in(account).into())],
                )
            }),
        ),
        ClaudeStatus::LoggedOut => Status::new(
            Tone::Warning,
            tr("diagnostics-word-no"),
            Some(SIGN_IN_OR_RUN.get().to_owned()),
        )
        .with_command("claude auth login"),
        ClaudeStatus::Missing => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unknown"),
            Some(tr("diagnostics-claude-missing").to_owned()),
        ),
        ClaudeStatus::Unknown { message } => Status::new(
            Tone::Muted,
            tr("diagnostics-word-unknown"),
            Some(message.clone()),
        ),
    }
}

/// Where the sign-in the daemon started stands.
pub(crate) fn sign_in(progress: &SignInProgress) -> Status {
    match progress {
        SignInProgress::Waiting { method, .. } => Status::new(
            Tone::Muted,
            tr("diagnostics-word-waiting"),
            Some(tr_with(
                "diagnostics-sign-in-waiting",
                &[("target", sign_in_target(*method).into())],
            )),
        ),
        SignInProgress::Failed { message, .. } => Status::new(
            Tone::Warning,
            tr("diagnostics-word-failed"),
            Some(message.clone()),
        ),
    }
}

/// Whether something the daemon needs, such as the sandbox, works.
pub(crate) fn support(support: &Support) -> Status {
    match support {
        // What provides it, such as `bwrap 0.11.0`, stays as written.
        Support::Available { detail } => Status {
            reason: detail.clone(),
            ..Status::new(Tone::Good, tr("diagnostics-word-available"), None)
        },
        Support::Unavailable { reason } => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unavailable"),
            Some(reason.clone()),
        ),
    }
}

/// Whether a Grant works on this machine.
pub(crate) fn grant(availability: &GrantAvailability) -> Status {
    match availability {
        GrantAvailability::Available => {
            Status::new(Tone::Good, tr("diagnostics-word-available"), None)
        }
        GrantAvailability::Unavailable { reason } => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unavailable"),
            Some(reason.clone()),
        ),
    }
}

/// The `GlobalShortcuts` portal, as binding the global shortcuts found it.
pub(crate) fn portal(hotkey: &Hotkey) -> Status {
    match hotkey {
        Hotkey::Starting => Status::new(Tone::Muted, tr("diagnostics-word-checking"), None),
        Hotkey::Bound {
            configurable: true, ..
        } => Status::new(Tone::Good, tr("diagnostics-word-available"), None),
        // On macOS the app registers the keys itself; nothing else changes
        // them.
        Hotkey::Bound {
            configurable: false,
            ..
        } => Status::new(
            Tone::Good,
            tr("diagnostics-word-available"),
            (!cfg!(target_os = "macos")).then(|| tr("diagnostics-portal-keys").to_owned()),
        ),
        Hotkey::Unavailable { reason } => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unavailable"),
            Some(reason.clone()),
        ),
        Hotkey::Off => Status::new(
            Tone::Muted,
            tr("diagnostics-word-off"),
            Some(tr_with(
                "diagnostics-hotkey-off",
                &[("switch", OFF_SWITCH.into())],
            )),
        ),
    }
}

/// Whether the compositor floats the Quick panel over the desktop.
pub(crate) fn layer_shell(found: &LayerShell) -> Status {
    match found {
        LayerShell::Checking => Status::new(Tone::Muted, tr("diagnostics-word-checking"), None),
        LayerShell::Available => Status::new(Tone::Good, tr("diagnostics-word-available"), None),
        LayerShell::Missing => Status::new(
            Tone::Warning,
            tr("diagnostics-word-unavailable"),
            Some(tr("diagnostics-layer-missing").to_owned()),
        ),
        LayerShell::NotWayland => Status::new(
            Tone::Muted,
            tr("diagnostics-word-unavailable"),
            Some(tr("diagnostics-layer-x11").to_owned()),
        ),
        LayerShell::Unknown(why) => Status::new(
            Tone::Muted,
            tr("diagnostics-word-unknown"),
            Some(why.clone()),
        ),
    }
}

/// The display server GPUI runs on, as it names it: a fact, not a finding.
pub(crate) fn display(name: &str) -> Status {
    if name.is_empty() {
        return Status::new(Tone::Muted, tr("diagnostics-word-unknown"), None);
    }
    Status::new(Tone::Muted, &capitalised(name), None)
}

/// `text` with a capital first letter and a full stop.
pub(crate) fn sentence(text: &str) -> String {
    let text = capitalised(text.trim());
    if text.is_empty() || text.ends_with(['.', '!', '?', ')', ':']) {
        text
    } else {
        format!("{text}.")
    }
}

/// `text` with a capital first letter. A name a command goes by, such as
/// `claude`, stays as it is.
fn capitalised(text: &str) -> String {
    if text.starts_with("claude ") {
        return text.to_owned();
    }
    let mut chars = text.chars();
    chars
        .next()
        .map(char::to_uppercase)
        .into_iter()
        .flatten()
        .chain(chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use concierge_client::{
        AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, GrantAvailability, HarnessCheck,
        HarnessStatus, SignInMethod, SignInProgress, Support,
    };
    use concierge_core::Harness;

    use super::{
        LayerShell, Status, Tone, daemon, display, grant, harness_outdated, harness_signed_in,
        harness_version, layer_shell, not_installed, outdated, sign_in, signed_in, support,
        version,
    };
    use crate::model::status::Connection;

    fn check(status: ClaudeStatus) -> ClaudeCheck {
        ClaudeCheck {
            status,
            program: None,
            version: Some("2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: None,
            sign_in: None,
            fixes: concierge_client::Fixes::default(),
            restarting: false,
        }
    }

    fn status(tone: Tone, word: &str, reason: Option<&str>) -> Status {
        Status {
            tone,
            word: word.to_owned(),
            reason: reason.map(str::to_owned),
            command: None,
        }
    }

    #[test]
    fn what_works_is_good_and_says_no_more() {
        assert_eq!(
            daemon(&Connection::Ready),
            status(Tone::Good, "Running", None)
        );
        assert_eq!(
            signed_in(&check(ClaudeStatus::Ready)),
            status(Tone::Good, "Yes", None)
        );
        assert_eq!(
            grant(&GrantAvailability::Available),
            status(Tone::Good, "Available", None)
        );
        assert_eq!(
            layer_shell(&LayerShell::Available),
            status(Tone::Good, "Available", None)
        );
    }

    #[test]
    fn what_doesnt_work_warns_with_its_reason_as_a_sentence() {
        assert_eq!(
            support(&Support::Unavailable {
                reason: "bubblewrap isn't installed".to_owned()
            }),
            status(
                Tone::Warning,
                "Unavailable",
                Some("Bubblewrap isn't installed.")
            )
        );
        assert_eq!(
            signed_in(&check(ClaudeStatus::Missing)),
            status(Tone::Warning, "Unknown", Some("claude isn't installed."))
        );
        assert_eq!(
            daemon(&Connection::Failed {
                message: "the socket is gone".to_owned()
            }),
            status(Tone::Warning, "Not reachable", Some("The socket is gone."))
        );
    }

    #[test]
    fn claude_says_how_it_is_signed_in_without_the_account() {
        let mut ready = check(ClaudeStatus::Ready);
        ready.account = Some(ClaudeAccount {
            method: AuthMethod::ApiKey {
                source: Some("ANTHROPIC_API_KEY".to_owned()),
            },
            email: None,
            organization: None,
            subscription: None,
        });

        assert_eq!(
            signed_in(&ready),
            status(
                Tone::Good,
                "Yes",
                Some("With an API key from ANTHROPIC_API_KEY.")
            )
        );
        assert_eq!(
            signed_in(&check(ClaudeStatus::LoggedOut)).tone,
            Tone::Warning
        );
    }

    #[test]
    fn an_old_claude_warns_and_says_how_to_update() {
        let mut old = check(ClaudeStatus::Ready);
        assert_eq!(outdated(&old), None);
        assert_eq!(version(&old), "2.1.296");

        old.version = Some("2.1.250".to_owned());
        old.outdated = true;
        let warned = outdated(&old).unwrap();

        assert_eq!(warned.tone, Tone::Warning);
        assert_eq!(warned.word, "2.1.250");
        assert!(warned.reason.unwrap().contains("claude update"));
    }

    fn other(harness: Harness, status: HarnessStatus) -> HarnessCheck {
        HarnessCheck {
            harness,
            status,
            program: Some("/usr/bin/codex".into()),
            version: Some("0.163.0".to_owned()),
            oldest_supported: "0.163.0".to_owned(),
            outdated: false,
            sign_in: None,
            fixes: concierge_client::Fixes::default(),
            restarting: false,
        }
    }

    #[test]
    fn a_missing_codex_or_pi_is_a_fact_not_a_warning() {
        assert_eq!(
            not_installed(Harness::Pi),
            status(
                Tone::Muted,
                "Not installed",
                Some("Concierge picks up pi once it's on your PATH.")
            )
        );
    }

    #[test]
    fn codex_says_how_to_sign_in_and_pi_what_signed_in_means() {
        assert_eq!(
            harness_signed_in(&other(Harness::Codex, HarnessStatus::Ready)),
            status(Tone::Good, "Yes", None)
        );
        assert_eq!(
            harness_signed_in(&other(Harness::Codex, HarnessStatus::LoggedOut)),
            status(
                Tone::Warning,
                "No",
                Some("Sign in below, or run this in a terminal:")
            )
            .with_command("codex login")
        );
        assert_eq!(
            harness_signed_in(&other(Harness::Pi, HarnessStatus::Ready)),
            status(
                Tone::Good,
                "Yes",
                Some("It offers models from your providers.")
            )
        );
        assert_eq!(
            harness_signed_in(&other(
                Harness::Pi,
                HarnessStatus::Unknown {
                    message: "pi hasn't listed a model".to_owned()
                }
            ))
            .tone,
            Tone::Muted
        );
    }

    #[test]
    fn an_old_codex_warns_without_naming_claude() {
        let mut old = other(Harness::Codex, HarnessStatus::Ready);
        assert_eq!(harness_outdated(&old), None);
        assert_eq!(harness_version(&old), "0.163.0");

        old.version = Some("0.150.0".to_owned());
        old.outdated = true;
        let warned = harness_outdated(&old).unwrap();

        assert_eq!(warned.word, "0.150.0");
        assert_eq!(
            warned.reason.as_deref(),
            Some(
                "Older than 0.163.0, the oldest version Concierge supports. Update it the way \
                 you installed it."
            )
        );
    }

    #[test]
    fn a_sign_in_says_where_it_stands() {
        assert_eq!(
            sign_in(&SignInProgress::Waiting {
                method: SignInMethod::Console,
                lines: Vec::new(),
            }),
            status(
                Tone::Muted,
                "Waiting",
                Some("Signing in to the Anthropic Console in the browser.")
            )
        );
        assert_eq!(
            sign_in(&SignInProgress::Failed {
                method: SignInMethod::Subscription,
                message: "claude auth login exited with code 1".to_owned(),
                lines: Vec::new(),
            }),
            status(
                Tone::Warning,
                "Failed",
                Some("claude auth login exited with code 1.")
            )
        );
    }

    #[test]
    fn what_provides_a_working_feature_is_named_as_written() {
        assert_eq!(
            support(&Support::Available {
                detail: Some("bwrap 0.11.0".to_owned())
            }),
            status(Tone::Good, "Available", Some("bwrap 0.11.0"))
        );
    }

    #[test]
    fn a_fact_is_muted_and_capitalised() {
        assert_eq!(display("wayland"), status(Tone::Muted, "Wayland", None));
        assert_eq!(display(""), status(Tone::Muted, "Unknown", None));
        assert_eq!(layer_shell(&LayerShell::NotWayland).tone, Tone::Muted);
    }
}
