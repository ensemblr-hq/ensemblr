//! Desktop notifications for permission requests and Questions nobody is
//! watching.
//!
//! The daemon has no toolkit, so on Linux it calls the freedesktop
//! notification interface on the session bus with systemd's `busctl`.
//! macOS gets its own notifier in phase 13; until then it only logs.

use std::fmt;

use concierge_core::TaskId;

/// A permission request or Questions that wait with no client subscribed
/// to their Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The Task that waits.
    pub task: TaskId,
    /// The Task's title, when it has one.
    pub title: Option<String>,
    /// What the Task waits for.
    pub need: Need,
    /// What Claude wants: the tool and the file it writes, or the question
    /// it asks.
    pub action: String,
}

/// What a Task waits for the user to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Approve or refuse a tool call.
    Approval,
    /// Answer Claude's Questions.
    Answer,
}

impl Notice {
    /// The notification's headline.
    #[must_use]
    pub fn summary(&self) -> String {
        let headline = match self.need {
            Need::Approval => "Claude needs your approval",
            Need::Answer => "Claude has a question",
        };
        match &self.title {
            Some(title) => format!("{headline} in “{title}”"),
            None => headline.to_owned(),
        }
    }

    /// The notification's body.
    #[must_use]
    pub fn body(&self) -> String {
        format!(
            "{}\nAnswer in Concierge, or run `concierge attach {}`.",
            self.action, self.task
        )
    }
}

/// Raises notifications. It must not block: the Task's actor calls it.
pub trait Notifier: Send + Sync + fmt::Debug {
    /// Tells the user `notice` waits for them.
    fn user_needed(&self, notice: Notice);
}

/// A notifier that raises nothing, for tests and headless machines.
#[derive(Debug, Clone, Copy, Default)]
pub struct SilentNotifier;

impl Notifier for SilentNotifier {
    fn user_needed(&self, notice: Notice) {
        tracing::debug!(task = %notice.task, need = ?notice.need, "the user is needed; notifications are off");
    }
}

pub use desktop::DesktopNotifier;

#[cfg(target_os = "linux")]
mod desktop {
    use std::ffi::OsString;
    use std::io::ErrorKind;
    use std::process::Stdio;
    use std::time::Duration;

    use tokio::process::Command;
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    use super::{Notice, Notifier};

    /// Where to look for `busctl` when it isn't on the `PATH`.
    const BUSCTL: [&str; 4] = [
        "busctl",
        "/run/current-system/sw/bin/busctl",
        "/usr/bin/busctl",
        "/bin/busctl",
    ];

    /// How long the notification server gets to answer.
    const NOTIFY_TIMEOUT: Duration = Duration::from_secs(5);

    /// Raises notifications through `org.freedesktop.Notifications` on the
    /// session bus, from a task of its own so a slow or missing
    /// notification server never holds up a Task.
    ///
    /// It makes the D-Bus call with systemd's `busctl`, which every system
    /// that runs the daemon as a systemd user unit has, so the daemon links
    /// no D-Bus library and no toolkit.
    #[derive(Debug, Clone)]
    pub struct DesktopNotifier {
        notices: mpsc::UnboundedSender<Notice>,
    }

    impl DesktopNotifier {
        /// Starts the notifier's task. Call it inside a tokio runtime.
        #[must_use]
        #[expect(
            clippy::new_without_default,
            reason = "it starts a task, which a Default shouldn't"
        )]
        pub fn new() -> Self {
            let (notices, received) = mpsc::unbounded_channel();
            tokio::spawn(deliver(received));
            Self { notices }
        }
    }

    impl Notifier for DesktopNotifier {
        fn user_needed(&self, notice: Notice) {
            if self.notices.send(notice).is_err() {
                tracing::warn!("the notifier has stopped; no notification raised");
            }
        }
    }

    async fn deliver(mut notices: mpsc::UnboundedReceiver<Notice>) {
        while let Some(notice) = notices.recv().await {
            if let Err(reason) = notify(&notice).await {
                tracing::warn!(%reason, "couldn't raise a notification");
            }
        }
    }

    async fn notify(notice: &Notice) -> Result<(), String> {
        let arguments = notify_arguments(notice);
        for program in BUSCTL {
            let mut command = Command::new(program);
            command
                .args(&arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .kill_on_drop(true);
            let output = match timeout(NOTIFY_TIMEOUT, command.output()).await {
                Ok(Ok(output)) => output,
                Ok(Err(error)) if error.kind() == ErrorKind::NotFound => continue,
                Ok(Err(error)) => return Err(format!("couldn't run {program}: {error}")),
                Err(_) => return Err("the notification server didn't answer in time".to_owned()),
            };
            if output.status.success() {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("busctl failed: {}", stderr.trim()));
        }
        Err("busctl isn't installed".to_owned())
    }

    /// `busctl`'s arguments for the `Notify` call: app name, no notification
    /// to replace, no icon, summary, body, no actions, normal urgency, and
    /// the server's own timeout.
    pub(super) fn notify_arguments(notice: &Notice) -> Vec<OsString> {
        [
            "--user",
            // Everything after this is positional, so `-1` and a body that
            // starts with a dash stay values.
            "--",
            "call",
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
            "Notify",
            "susssasa{sv}i",
            "Concierge",
            "0",
            "",
        ]
        .into_iter()
        .map(OsString::from)
        .chain([notice.summary().into(), notice.body().into()])
        .chain(["0", "1", "urgency", "y", "1", "-1"].map(OsString::from))
        .collect()
    }
}

#[cfg(not(target_os = "linux"))]
mod desktop {
    use super::{Notice, Notifier};

    /// Logs instead of notifying until phase 13 brings macOS notifications.
    #[derive(Debug, Clone, Default)]
    pub struct DesktopNotifier;

    impl DesktopNotifier {
        /// A notifier that only logs.
        #[must_use]
        pub const fn new() -> Self {
            Self
        }
    }

    impl Notifier for DesktopNotifier {
        fn user_needed(&self, notice: Notice) {
            tracing::info!(task = %notice.task, need = ?notice.need, "a Task waits for the user");
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::TaskId;

    use super::{Need, Notice};

    #[test]
    fn a_notice_names_the_task_and_how_to_answer() {
        let task: TaskId = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        let notice = Notice {
            task,
            title: Some("Tidy the invoices".to_owned()),
            need: Need::Approval,
            action: "Write /home/user/invoices/2026.csv".to_owned(),
        };

        assert_eq!(
            notice.summary(),
            "Claude needs your approval in “Tidy the invoices”"
        );
        assert!(
            notice
                .body()
                .starts_with("Write /home/user/invoices/2026.csv\n")
        );
        assert!(notice.body().contains(&format!("concierge attach {task}")));
    }

    #[test]
    fn a_question_says_claude_has_one() {
        let notice = Notice {
            task: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            title: Some("Plan the trip".to_owned()),
            need: Need::Answer,
            action: "Which city first?".to_owned(),
        };

        assert_eq!(notice.summary(), "Claude has a question in “Plan the trip”");
        assert!(notice.body().starts_with("Which city first?\n"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_notify_call_passes_every_value_as_a_value() {
        let notice = Notice {
            task: "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap(),
            title: None,
            need: Need::Approval,
            action: "-rf: a description that starts with a dash".to_owned(),
        };

        let arguments = super::desktop::notify_arguments(&notice);
        let arguments: Vec<&str> = arguments.iter().map(|a| a.to_str().unwrap()).collect();

        assert_eq!(arguments[..3], ["--user", "--", "call"]);
        assert_eq!(arguments[7], "susssasa{sv}i");
        // One argument per value in the signature, and the dict's count.
        assert_eq!(arguments.len(), 8 + 5 + 1 + 4 + 1);
        assert_eq!(arguments[11], "Claude needs your approval");
        assert!(arguments[12].starts_with("-rf: "));
        assert_eq!(arguments.last(), Some(&"-1"));
    }
}
