//! Desktop notifications for permission requests and Questions nobody is
//! watching.
//!
//! The daemon has no toolkit, so on Linux it calls the freedesktop
//! notification interface on the session bus itself, and a click on a
//! notification opens its Task in the Linux UI (ADR 0049). macOS gets its
//! own notifier in phase 13; until then it only logs.

use std::fmt;

use concierge_core::{Harness, TaskId};

/// A permission request or Questions that wait with no client subscribed
/// to their Task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The Task that waits.
    pub task: TaskId,
    /// The Task's title, when it has one.
    pub title: Option<String>,
    /// What the Task runs on, whose agent the headline names.
    pub harness: Harness,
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
        let agent = self.harness.agent();
        let headline = match self.need {
            Need::Approval => format!("{agent} needs your approval"),
            Need::Answer => format!("{agent} has a question"),
        };
        match &self.title {
            Some(title) => format!("{headline} in “{title}”"),
            None => headline,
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

#[cfg(not(target_os = "linux"))]
pub use desktop::DesktopNotifier;
#[cfg(target_os = "linux")]
pub use freedesktop::DesktopNotifier;

#[cfg(target_os = "linux")]
mod freedesktop;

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
    use concierge_core::{Harness, TaskId};

    use super::{Need, Notice};

    #[test]
    fn a_notice_names_the_task_and_how_to_answer() {
        let task: TaskId = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        let notice = Notice {
            task,
            title: Some("Tidy the invoices".to_owned()),
            harness: Harness::ClaudeCode,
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
            harness: Harness::Codex,
            need: Need::Answer,
            action: "Which city first?".to_owned(),
        };

        assert_eq!(notice.summary(), "Codex has a question in “Plan the trip”");
        assert!(notice.body().starts_with("Which city first?\n"));
    }
}
