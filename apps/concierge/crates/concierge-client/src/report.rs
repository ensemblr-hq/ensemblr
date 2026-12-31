//! The diagnostics report, as sections of labelled rows and as the plain
//! text "Copy diagnostics" puts on the clipboard (ADR 0040).
//!
//! The daemon's part is built here from [`Diagnostics`], once, so the Linux
//! UI, the Mac app and `concierge diagnostics` print the same lines. Each of
//! them adds what only it knows (its own version and build, how it was
//! installed, the desktop's shortcut portal) as sections of its own.
//!
//! [`Report::to_text`] masks anything that looks like a credential, label
//! and value alike. Keep what a UI adds short of what [`redact`] takes for a
//! secret: show a git commit as its first 12 characters, not all 40.

mod redact;
mod units;

use std::path::Path;

use concierge_protocol::{
    ClaudeCheck, ClaudeStatus, Diagnostics, Fixes, GrantAvailability, GrantStatus, HarnessCheck,
    HarnessStatus, InstallProgress, LogSink, SignInMethod, SignInProgress, StorageKind,
    StorageUsage, Support,
};

use crate::claude::{how_signed_in, sign_in_target, version_text};
use crate::harness;

pub use redact::redact;
pub use units::{human_bytes, human_duration};

/// A titled report: sections of labelled rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    title: String,
    sections: Vec<Section>,
}

/// One part of a report, such as "Daemon" or "Storage".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// What the section is about.
    pub title: String,
    /// Its rows, in the order they are shown.
    pub rows: Vec<Row>,
}

/// One labelled value in a [`Section`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What the value is.
    pub label: String,
    /// The value, in words a person can read.
    pub value: String,
}

impl Report {
    /// An empty report under `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            sections: Vec::new(),
        }
    }

    /// Adds `section` after the ones already there.
    pub fn push(&mut self, section: Section) {
        self.sections.push(section);
    }

    /// Adds every one of `sections`, in order.
    pub fn extend(&mut self, sections: impl IntoIterator<Item = Section>) {
        self.sections.extend(sections);
    }

    /// The report as plain text for a bug report: the title, then for each
    /// section a blank line, its title and its `Label: value` lines. Every
    /// label and value passes through [`redact`].
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = redact(&self.title);
        text.push('\n');
        for section in &self.sections {
            text.push('\n');
            text.push_str(&redact(&section.title));
            text.push('\n');
            for row in &section.rows {
                text.push_str(&redact(&row.label));
                text.push_str(": ");
                text.push_str(&redact(&row.value));
                text.push('\n');
            }
        }
        text
    }
}

impl Section {
    /// A section with no rows yet.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            rows: Vec::new(),
        }
    }

    /// This section with one more row.
    #[must_use]
    pub fn row(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.rows.push(Row {
            label: label.into(),
            value: value.into(),
        });
        self
    }
}

/// The daemon's part of the report: "Daemon", "Claude Code", "Codex", "Pi",
/// "Environment", "This machine" and "Storage". `now_ms` is the present, in
/// milliseconds since the Unix epoch, from which the daemon's uptime is
/// read.
#[must_use]
pub fn daemon_sections(diagnostics: &Diagnostics, now_ms: u64) -> Vec<Section> {
    let mut sections = vec![
        daemon_section(diagnostics, now_ms),
        claude_section(diagnostics),
    ];
    sections.extend(diagnostics.harnesses.iter().map(harness_section));
    sections.extend([
        environment_section(diagnostics),
        machine_section(diagnostics),
        storage_section(diagnostics),
    ]);
    sections
}

fn daemon_section(diagnostics: &Diagnostics, now_ms: u64) -> Section {
    Section::new("Daemon")
        .row("Version", diagnostics.version.as_str())
        .row("Process", format!("pid {}", diagnostics.pid))
        .row(
            "Running for",
            human_duration(now_ms.saturating_sub(diagnostics.started)),
        )
        .row("Socket", path_text(&diagnostics.socket))
        .row("Log", log_text(&diagnostics.log))
}

fn claude_section(diagnostics: &Diagnostics) -> Section {
    let claude = &diagnostics.claude;
    let program = claude
        .program
        .as_deref()
        .map_or_else(|| "not found".to_owned(), path_text);
    let section = Section::new("Claude Code")
        .row(
            "Program",
            if claude.restarting {
                format!("{program} (found since the daemon started; it restarts to use it)")
            } else {
                program
            },
        )
        .row(
            "Version",
            version_text(claude).unwrap_or_else(|| "unknown".to_owned()),
        )
        .row("Signed in", signed_in_text(claude));
    let section = match &claude.sign_in {
        Some(progress) => section.row("Sign-in", sign_in_text(progress)),
        None => section,
    };
    with_install(section, &claude.fixes)
}

/// `section` with the Install the daemon started, if one runs or failed.
fn with_install(section: Section, fixes: &Fixes) -> Section {
    match &fixes.install {
        Some(progress) => section.row("Install", install_text(progress)),
        None => section,
    }
}

fn install_text(progress: &InstallProgress) -> String {
    match progress {
        InstallProgress::Running { .. } => "running".to_owned(),
        InstallProgress::Failed { message, .. } => format!("failed: {message}"),
    }
}

/// Builds the report section for another Harness from `check`: one line
/// when this Machine doesn't have it, otherwise the lines Claude Code gets.
fn harness_section(check: &HarnessCheck) -> Section {
    let section = Section::new(check.harness.to_string());
    let Some(program) = check.program.as_deref() else {
        let program = if check.restarting {
            "found since the daemon started; it restarts to use it"
        } else {
            "not installed"
        };
        return with_install(section.row("Program", program), &check.fixes);
    };
    let section = section
        .row(
            "Program",
            if check.restarting {
                format!(
                    "{} (found since the daemon started; it restarts to use it)",
                    path_text(program)
                )
            } else {
                path_text(program)
            },
        )
        .row(
            "Version",
            harness::version_text(check).unwrap_or_else(|| "unknown".to_owned()),
        )
        .row("Signed in", harness_signed_in_text(check));
    let section = match &check.sign_in {
        Some(progress) => section.row("Sign-in", sign_in_text(progress)),
        None => section,
    };
    with_install(section, &check.fixes)
}

fn harness_signed_in_text(check: &HarnessCheck) -> String {
    match &check.status {
        HarnessStatus::Ready => "yes".to_owned(),
        HarnessStatus::LoggedOut => {
            format!("no ({})", harness::sign_in_step(check.harness))
        }
        HarnessStatus::Missing => {
            format!("unknown ({} isn't installed)", check.harness.program())
        }
        HarnessStatus::Unknown { message } => format!("unknown ({message})"),
    }
}

fn environment_section(diagnostics: &Diagnostics) -> Section {
    Section::new("Environment").row(
        "Login shell PATH",
        diagnostics
            .path
            .as_deref()
            .unwrap_or("the daemon's own (no login shell PATH found)"),
    )
}

fn machine_section(diagnostics: &Diagnostics) -> Section {
    diagnostics.grants.iter().fold(
        Section::new("This machine").row("Sandbox", support_text(&diagnostics.sandbox)),
        |section, status| section.row(status.grant.to_string(), grant_text(status)),
    )
}

fn storage_section(diagnostics: &Diagnostics) -> Section {
    diagnostics
        .storage
        .iter()
        .fold(Section::new("Storage"), |section, usage| {
            section.row(storage_label(usage.kind), storage_text(usage))
        })
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn log_text(log: &LogSink) -> String {
    match log {
        LogSink::Journal { identifier } => format!("journalctl --user -t {identifier}"),
        LogSink::File { path } => path_text(path),
        LogSink::Stderr => "standard error".to_owned(),
    }
}

fn signed_in_text(claude: &ClaudeCheck) -> String {
    match &claude.status {
        ClaudeStatus::Ready => claude.account.as_ref().map_or_else(
            || "yes".to_owned(),
            |account| format!("yes, with {}", how_signed_in(account)),
        ),
        ClaudeStatus::LoggedOut => {
            "no (sign in from Concierge, or run `claude auth login`)".to_owned()
        }
        ClaudeStatus::Missing => "unknown (claude isn't installed)".to_owned(),
        ClaudeStatus::Unknown { message } => format!("unknown ({message})"),
    }
}

/// Summarises `progress` for a shareable report without its sign-in code or page.
fn sign_in_text(progress: &SignInProgress) -> String {
    match progress {
        SignInProgress::Waiting { code: Some(_), .. } => "waiting for sign-in".to_owned(),
        SignInProgress::Waiting {
            method: SignInMethod::DeviceCode,
            ..
        } => "waiting for a code".to_owned(),
        SignInProgress::Waiting { method, .. } => {
            format!("waiting for the browser, to {}", sign_in_target(*method))
        }
        SignInProgress::Failed { message, .. } => format!("failed: {message}"),
    }
}

fn support_text(support: &Support) -> String {
    match support {
        Support::Available { detail: None } => "available".to_owned(),
        Support::Available {
            detail: Some(detail),
        } => format!("available ({detail})"),
        Support::Unavailable { reason } => format!("unavailable ({reason})"),
    }
}

fn grant_text(status: &GrantStatus) -> String {
    match &status.availability {
        GrantAvailability::Available => "available".to_owned(),
        GrantAvailability::Unavailable { reason } => format!("unavailable ({reason})"),
    }
}

const fn storage_label(kind: StorageKind) -> &'static str {
    match kind {
        StorageKind::Database => "Database",
        StorageKind::Projects => "Projects",
        StorageKind::Scratch => "Scratch",
    }
}

fn storage_text(usage: &StorageUsage) -> String {
    let size = usage
        .bytes
        .map_or_else(|| "couldn't measure".to_owned(), human_bytes);
    format!("{} ({size})", usage.path.display())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_core::{Grant, Harness};
    use concierge_protocol::{
        AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Diagnostics, GrantAvailability,
        GrantStatus, HarnessCheck, HarnessStatus, LogSink, SignInMethod, SignInProgress,
        StorageKind, StorageUsage, Support,
    };

    use super::{Report, Section, daemon_sections};

    const STARTED: u64 = 1_760_000_000_000;

    fn diagnostics() -> Diagnostics {
        Diagnostics {
            version: "0.1.0".to_owned(),
            pid: 4242,
            started: STARTED,
            socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
            log: LogSink::Journal {
                identifier: "concierge-daemon".to_owned(),
            },
            claude: ClaudeCheck {
                status: ClaudeStatus::Ready,
                program: Some(PathBuf::from("/home/u/.local/bin/claude")),
                version: Some("2.1.0".to_owned()),
                oldest_supported: "2.1.290".to_owned(),
                outdated: true,
                account: Some(ClaudeAccount {
                    method: AuthMethod::ClaudeAi,
                    email: None,
                    organization: None,
                    subscription: Some("pro".to_owned()),
                }),
                sign_in: None,
                fixes: concierge_protocol::Fixes::default(),
                restarting: false,
            },
            harnesses: vec![
                HarnessCheck {
                    harness: Harness::Codex,
                    status: HarnessStatus::Ready,
                    program: Some(PathBuf::from("/home/u/.local/bin/codex")),
                    version: Some("0.163.0".to_owned()),
                    oldest_supported: "0.163.0".to_owned(),
                    outdated: false,
                    sign_in: None,
                    fixes: concierge_protocol::Fixes::default(),
                    restarting: false,
                },
                HarnessCheck {
                    harness: Harness::Pi,
                    status: HarnessStatus::Missing,
                    program: None,
                    version: None,
                    oldest_supported: "1.3.0".to_owned(),
                    outdated: false,
                    sign_in: None,
                    fixes: concierge_protocol::Fixes::default(),
                    restarting: false,
                },
            ],
            path: Some("/home/u/.local/bin:/usr/bin".to_owned()),
            sandbox: Support::Available {
                detail: Some("/usr/bin/bwrap".to_owned()),
            },
            grants: vec![
                GrantStatus {
                    grant: Grant::BrowserControl,
                    availability: GrantAvailability::Available,
                },
                GrantStatus {
                    grant: Grant::ComputerUse,
                    availability: GrantAvailability::Unavailable {
                        reason: "no remote desktop portal".to_owned(),
                    },
                },
            ],
            storage: vec![
                StorageUsage {
                    kind: StorageKind::Database,
                    path: PathBuf::from("/home/u/.local/share/concierge/concierge.db"),
                    bytes: Some(1_400_000),
                },
                StorageUsage {
                    kind: StorageKind::Scratch,
                    path: PathBuf::from("/home/u/.local/share/concierge/scratch"),
                    bytes: None,
                },
            ],
        }
    }

    fn row<'a>(sections: &'a [Section], section: &str, label: &str) -> &'a str {
        sections
            .iter()
            .find(|s| s.title == section)
            .and_then(|s| s.rows.iter().find(|r| r.label == label))
            .map_or_else(
                || panic!("no row {label} in {section}"),
                |r| r.value.as_str(),
            )
    }

    #[test]
    fn the_daemon_sections_come_in_a_fixed_order() {
        let sections = daemon_sections(&diagnostics(), STARTED);
        let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Daemon",
                "Claude Code",
                "Codex",
                "Pi",
                "Environment",
                "This machine",
                "Storage"
            ]
        );
    }

    #[test]
    fn the_daemon_section_says_how_long_it_has_run_and_where_the_log_is() {
        let sections = daemon_sections(&diagnostics(), STARTED + 7_500_000);
        assert_eq!(row(&sections, "Daemon", "Version"), "0.1.0");
        assert_eq!(row(&sections, "Daemon", "Process"), "pid 4242");
        assert_eq!(row(&sections, "Daemon", "Running for"), "2 h 5 min");
        assert_eq!(
            row(&sections, "Daemon", "Socket"),
            "/run/user/1000/concierge/daemon.sock"
        );
        assert_eq!(
            row(&sections, "Daemon", "Log"),
            "journalctl --user -t concierge-daemon"
        );
    }

    #[test]
    fn a_clock_that_runs_behind_the_start_reads_as_no_time() {
        let sections = daemon_sections(&diagnostics(), STARTED - 5_000);
        assert_eq!(row(&sections, "Daemon", "Running for"), "0 s");
    }

    #[test]
    fn a_daemon_that_logs_to_standard_error_says_so() {
        let mut diagnostics = diagnostics();
        diagnostics.log = LogSink::Stderr;
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(row(&sections, "Daemon", "Log"), "standard error");
    }

    #[test]
    fn a_daemon_that_logs_to_a_file_names_it() {
        let mut diagnostics = diagnostics();
        diagnostics.log = LogSink::File {
            path: "/Users/u/Library/Logs/Concierge/daemon.log".into(),
        };
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(
            row(&sections, "Daemon", "Log"),
            "/Users/u/Library/Logs/Concierge/daemon.log"
        );
    }

    #[test]
    fn claude_code_says_whether_it_is_signed_in_and_why_not() {
        let mut diagnostics = diagnostics();
        let signed_in = |d: &Diagnostics| {
            row(&daemon_sections(d, STARTED), "Claude Code", "Signed in").to_owned()
        };
        assert_eq!(signed_in(&diagnostics), "yes, with Claude Pro");
        diagnostics.claude.account = None;
        assert_eq!(signed_in(&diagnostics), "yes");
        diagnostics.claude.status = ClaudeStatus::LoggedOut;
        assert!(signed_in(&diagnostics).starts_with("no"));
        diagnostics.claude.status = ClaudeStatus::Unknown {
            message: "claude timed out".to_owned(),
        };
        assert_eq!(signed_in(&diagnostics), "unknown (claude timed out)");
    }

    #[test]
    fn a_missing_claude_has_no_program_or_version() {
        let mut diagnostics = diagnostics();
        diagnostics.claude = ClaudeCheck {
            status: ClaudeStatus::Missing,
            program: None,
            version: None,
            outdated: false,
            account: None,
            ..diagnostics.claude
        };
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(row(&sections, "Claude Code", "Program"), "not found");
        assert_eq!(row(&sections, "Claude Code", "Version"), "unknown");
        assert!(row(&sections, "Claude Code", "Signed in").starts_with("unknown"));
    }

    #[test]
    fn copied_diagnostics_omit_pending_sign_in_codes_and_pages() {
        let progress = SignInProgress::Waiting {
            method: SignInMethod::DeviceCode,
            lines: Vec::new(),
            code: Some(concierge_protocol::SignInCode {
                code: "ABCD-EFGH".to_owned(),
                url: "https://example.test/verify-device".to_owned(),
            }),
        };
        let original = diagnostics();
        let diagnostics = Diagnostics {
            claude: ClaudeCheck {
                sign_in: Some(progress.clone()),
                ..original.claude
            },
            harnesses: [Harness::Codex, Harness::Muse]
                .into_iter()
                .map(|harness| HarnessCheck {
                    harness,
                    program: Some(PathBuf::from("/usr/bin/harness")),
                    sign_in: Some(progress.clone()),
                    ..original.harnesses[0].clone()
                })
                .collect(),
            ..original
        };
        let mut report = Report::new("Diagnostics");
        report.extend(daemon_sections(&diagnostics, STARTED));
        let text = report.to_text();
        assert!(!text.contains("ABCD-EFGH"), "{text}");
        assert!(
            !text.contains("https://example.test/verify-device"),
            "{text}"
        );
        for harness in ["Claude Code", "Codex", "Muse Code"] {
            assert_eq!(
                row(&daemon_sections(&diagnostics, STARTED), harness, "Sign-in"),
                "waiting for sign-in"
            );
        }
    }

    #[test]
    fn an_outdated_claude_and_a_failed_sign_in_say_so() {
        let mut diagnostics = diagnostics();
        diagnostics.claude.status = ClaudeStatus::LoggedOut;
        diagnostics.claude.sign_in = Some(SignInProgress::Failed {
            method: SignInMethod::Console,
            message: "claude auth login exited with code 1.".to_owned(),
            why: None,
            lines: Vec::new(),
        });
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(
            row(&sections, "Claude Code", "Version"),
            "2.1.0, older than 2.1.290"
        );
        assert_eq!(
            row(&sections, "Claude Code", "Sign-in"),
            "failed: claude auth login exited with code 1."
        );
    }

    #[test]
    fn codex_and_pi_each_get_a_section_and_a_missing_one_says_it_isnt_installed() {
        let mut diagnostics = diagnostics();
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(
            row(&sections, "Codex", "Program"),
            "/home/u/.local/bin/codex"
        );
        assert_eq!(row(&sections, "Codex", "Version"), "0.163.0");
        assert_eq!(row(&sections, "Codex", "Signed in"), "yes");
        let pi = sections.iter().find(|s| s.title == "Pi").unwrap();
        assert_eq!(pi.rows.len(), 1);
        assert_eq!(row(&sections, "Pi", "Program"), "not installed");

        diagnostics.harnesses[0].status = HarnessStatus::LoggedOut;
        diagnostics.harnesses[0].version = Some("0.150.0".to_owned());
        diagnostics.harnesses[0].outdated = true;
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(
            row(&sections, "Codex", "Signed in"),
            "no (run codex login in a terminal)"
        );
        assert_eq!(
            row(&sections, "Codex", "Version"),
            "0.150.0, older than 0.163.0"
        );
    }

    #[test]
    fn pi_without_a_model_says_why_it_may_not_be_signed_in() {
        let mut diagnostics = diagnostics();
        diagnostics.harnesses[1] = HarnessCheck {
            status: HarnessStatus::Unknown {
                message: "Pi hasn't listed a model besides Anthropic's".to_owned(),
            },
            program: Some(PathBuf::from("/home/u/.local/bin/pi")),
            version: Some("1.3.0".to_owned()),
            ..diagnostics.harnesses[1].clone()
        };
        let sections = daemon_sections(&diagnostics, STARTED);
        assert_eq!(
            row(&sections, "Pi", "Signed in"),
            "unknown (Pi hasn't listed a model besides Anthropic's)"
        );
    }

    #[test]
    fn the_environment_section_carries_only_the_path() {
        let sections = daemon_sections(&diagnostics(), STARTED);
        let environment = sections.iter().find(|s| s.title == "Environment").unwrap();
        assert_eq!(environment.rows.len(), 1);
        assert_eq!(environment.rows[0].value, "/home/u/.local/bin:/usr/bin");
    }

    #[test]
    fn this_machine_lists_the_sandbox_and_each_grant() {
        let sections = daemon_sections(&diagnostics(), STARTED);
        assert_eq!(
            row(&sections, "This machine", "Sandbox"),
            "available (/usr/bin/bwrap)"
        );
        assert_eq!(
            row(&sections, "This machine", "Browser control"),
            "available"
        );
        assert_eq!(
            row(&sections, "This machine", "Computer use"),
            "unavailable (no remote desktop portal)"
        );
    }

    #[test]
    fn storage_shows_each_place_with_its_size_or_that_it_could_not_be_measured() {
        let sections = daemon_sections(&diagnostics(), STARTED);
        assert_eq!(
            row(&sections, "Storage", "Database"),
            "/home/u/.local/share/concierge/concierge.db (1.4 MB)"
        );
        assert_eq!(
            row(&sections, "Storage", "Scratch"),
            "/home/u/.local/share/concierge/scratch (couldn't measure)"
        );
    }

    #[test]
    fn the_text_is_a_title_then_blank_line_separated_sections_of_label_value_lines() {
        let mut report = Report::new("Concierge diagnostics");
        report.push(Section::new("CLI").row("Version", "0.1.0"));
        report.push(Section::new("Empty"));
        assert_eq!(
            report.to_text(),
            "Concierge diagnostics\n\nCLI\nVersion: 0.1.0\n\nEmpty\n"
        );
    }

    #[test]
    fn a_full_report_reads_top_to_bottom() {
        let mut report = Report::new("Concierge diagnostics");
        report.push(Section::new("CLI").row("Version", "0.1.0"));
        report.extend(daemon_sections(&diagnostics(), STARTED + 45_000));
        let text = report.to_text();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Concierge diagnostics");
        assert!(lines.contains(&"Running for: 45 s"));
        assert!(lines.contains(&"Computer use: unavailable (no remote desktop portal)"));
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn a_key_anywhere_in_a_report_does_not_survive_to_the_text() {
        // A made-up key, put together here so no scanner takes it for one.
        let key = ["sk", "ant-api03-AbCdEfGh1234567890_xyzQRSTUV"].join("-");
        let mut diagnostics = diagnostics();
        diagnostics.path = Some(format!("/usr/bin:/opt/bin?token={key}"));
        diagnostics.claude.status = ClaudeStatus::Unknown {
            message: format!("failed with Bearer {key}"),
        };
        let mut report = Report::new("Concierge diagnostics");
        report.push(Section::new("CLI").row(format!("label {key}"), "0.1.0"));
        report.extend(daemon_sections(&diagnostics, STARTED));

        let text = report.to_text();

        assert!(!text.contains("AbCdEfGh1234567890"), "{text}");
        assert!(text.contains("[redacted]"));
        assert!(text.contains("/usr/bin"));
    }

    #[test]
    fn an_install_the_daemon_runs_or_ended_says_so() {
        let mut diagnostics = diagnostics();
        diagnostics.claude.fixes.install = Some(concierge_protocol::InstallProgress::Running {
            way: concierge_protocol::InstallWay::Vendor,
            lines: Vec::new(),
        });
        diagnostics.harnesses[0].fixes.install =
            Some(concierge_protocol::InstallProgress::Failed {
                way: concierge_protocol::InstallWay::Vendor,
                message: "The installer failed (exit code 22).".to_owned(),
                lines: Vec::new(),
                command: String::new(),
            });

        let sections = daemon_sections(&diagnostics, STARTED);

        assert_eq!(row(&sections, "Claude Code", "Install"), "running");
        assert_eq!(
            row(&sections, "Codex", "Install"),
            "failed: The installer failed (exit code 22)."
        );
    }
}
