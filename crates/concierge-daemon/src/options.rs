//! What the user's `claude` offers the composer: its models and slash
//! commands, as Claude Code's `initialize` handshake lists them (ADR 0026).
//!
//! Each Task follows its own `claude` once one ran in this daemon. Until
//! then it shows the latest any `claude` reported, which the warm spare's
//! handshake usually supplies before the first message.

use concierge_claude::SessionOptions;
use concierge_core::Model;
use concierge_protocol::{ClaudeOptions, CommandOption, Failure, FailureKind, ModelOption};
use tokio::sync::watch;

/// The latest options any `claude` reported, for Tasks whose own hasn't
/// run yet.
#[derive(Debug)]
pub(crate) struct Offered {
    latest: watch::Sender<ClaudeOptions>,
}

impl Default for Offered {
    fn default() -> Self {
        Self {
            latest: watch::Sender::new(ClaudeOptions::default()),
        }
    }
}

impl Offered {
    /// Records what a `claude` reported. Watchers hear only of a change.
    pub(crate) fn report(&self, options: &ClaudeOptions) {
        self.latest.send_if_modified(|latest| {
            if latest == options {
                false
            } else {
                latest.clone_from(options);
                true
            }
        });
    }

    /// Hears of every later change.
    pub(crate) fn watch(&self) -> watch::Receiver<ClaudeOptions> {
        self.latest.subscribe()
    }
}

/// The model value Claude Code lists for its own pick. Picking it is
/// picking no model.
const DEFAULT_MODEL: &str = "default";

/// The model a client picked, as the Task keeps it: `None`, and Claude
/// Code's `default`, leave the pick to Claude Code.
pub(crate) fn chosen_model(model: Option<String>) -> Result<Option<Model>, Failure> {
    model
        .filter(|name| name != DEFAULT_MODEL)
        .map(|name| {
            Model::new(name)
                .map_err(|invalid| Failure::new(FailureKind::InvalidRequest, invalid.to_string()))
        })
        .transpose()
}

/// What a session offers, as clients see it.
pub(crate) fn from_session(options: &SessionOptions) -> ClaudeOptions {
    ClaudeOptions {
        models: options
            .models
            .iter()
            .map(|model| ModelOption {
                value: model.value.clone(),
                display_name: model.display_name.clone(),
                description: model.description.clone(),
            })
            .collect(),
        commands: options
            .commands
            .iter()
            .map(|command| CommandOption {
                name: command.name.clone(),
                description: command.description.clone(),
                argument_hint: command.argument_hint.clone(),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use concierge_protocol::{ClaudeOptions, FailureKind, ModelOption};

    use super::{Offered, chosen_model};

    fn with_model(value: &str) -> ClaudeOptions {
        ClaudeOptions {
            models: vec![ModelOption {
                value: value.to_owned(),
                display_name: String::new(),
                description: String::new(),
            }],
            commands: Vec::new(),
        }
    }

    #[test]
    fn watchers_hear_of_a_change_and_not_of_the_same_report_again() {
        let offered = Offered::default();
        let mut watcher = offered.watch();

        offered.report(&with_model("opus"));
        assert!(watcher.has_changed().unwrap());
        watcher.mark_unchanged();
        offered.report(&with_model("opus"));

        assert!(!watcher.has_changed().unwrap());
        assert_eq!(*offered.watch().borrow(), with_model("opus"));
    }

    #[test]
    fn picking_default_or_nothing_leaves_the_model_to_claude_code() {
        assert_eq!(chosen_model(None).unwrap(), None);
        assert_eq!(chosen_model(Some("default".to_owned())).unwrap(), None);
        assert_eq!(
            chosen_model(Some("opus".to_owned()))
                .unwrap()
                .unwrap()
                .as_str(),
            "opus"
        );
    }

    #[test]
    fn a_model_name_that_could_be_a_flag_is_refused() {
        let refused = chosen_model(Some("--bare".to_owned())).unwrap_err();

        assert_eq!(refused.kind, FailureKind::InvalidRequest);
    }
}
