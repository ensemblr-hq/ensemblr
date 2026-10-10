//! `concierge defaults`: what a new Task starts with when it names nothing
//! (ADR 0032, ADR 0040).

use std::fmt::Write as _;

use clap::{Args, Subcommand};
use concierge_client::{Client, NewTaskDefaults};
use concierge_core::{ApprovalMode, Grant};

use crate::automation::GrantName;
use crate::{CliError, Level, Switch, out, render};

/// What to do with the defaults. Without a command, show them.
#[derive(Debug, Subcommand)]
pub(crate) enum DefaultsCommand {
    /// Change what new Tasks start with. Name what to change; the rest
    /// stays.
    Set(Changes),
}

/// What `defaults set` changes.
#[derive(Debug, Args)]
pub(crate) struct Changes {
    /// The Access level new Tasks start at.
    #[arg(long, value_enum)]
    access: Option<Level>,
    /// New Tasks act without asking first (Approval mode Auto).
    #[arg(long, conflicts_with = "ask")]
    auto: bool,
    /// New Tasks ask before each write, shell command and outbound action
    /// (Approval mode Ask).
    #[arg(long)]
    ask: bool,
    /// Switch a Grant on for new Tasks, replacing the Grants they start
    /// with now. Repeat it for more. The Access level must permit it:
    /// Browser control needs Folder access or higher, Computer use needs
    /// Full access.
    #[arg(long = "grant", value_enum)]
    grants: Vec<GrantName>,
    /// New Tasks start with no Grants.
    #[arg(long, conflicts_with = "grants")]
    no_grants: bool,
    /// Whether switching a Task's Access level or Approval mode makes it
    /// the default for new Tasks too.
    #[arg(long, value_enum, value_name = "STATE")]
    follow_last: Option<Switch>,
}

impl Changes {
    /// Whether it names nothing to change.
    const fn is_empty(&self) -> bool {
        self.access.is_none()
            && !self.auto
            && !self.ask
            && self.grants.is_empty()
            && !self.no_grants
            && self.follow_last.is_none()
    }

    /// `current` with what this names changed.
    fn applied_to(&self, current: NewTaskDefaults) -> NewTaskDefaults {
        let approval_mode = match (self.auto, self.ask) {
            (true, _) => ApprovalMode::Auto,
            (false, true) => ApprovalMode::Ask,
            (false, false) => current.approval_mode,
        };
        let grants = if self.no_grants {
            Vec::new()
        } else if self.grants.is_empty() {
            current.grants
        } else {
            self.grants.iter().copied().map(Grant::from).collect()
        };
        NewTaskDefaults {
            access: self.access.map_or(current.access, Into::into),
            approval_mode,
            grants,
            follow_last_choice: self
                .follow_last
                .map_or(current.follow_last_choice, |state| {
                    matches!(state, Switch::On)
                }),
        }
    }
}

/// Shows the defaults, or changes them and shows what was stored.
pub(crate) async fn defaults(
    client: &Client,
    command: Option<DefaultsCommand>,
) -> Result<(), CliError> {
    let stored = match command {
        None => client.new_task_defaults().await?,
        Some(DefaultsCommand::Set(changes)) => {
            if changes.is_empty() {
                return Err(CliError::Usage(
                    "name what to change: --access, --ask or --auto, --grant or --no-grants, \
                     --follow-last; `concierge defaults set --help` lists them"
                        .to_owned(),
                ));
            }
            let current = client.new_task_defaults().await?;
            client
                .set_new_task_defaults(changes.applied_to(current))
                .await?
        }
    };
    out(&table(&stored));
    Ok(())
}

/// The four defaults, one per line.
fn table(defaults: &NewTaskDefaults) -> String {
    let mode = match defaults.approval_mode {
        ApprovalMode::Ask => "Ask",
        ApprovalMode::Auto => "Auto",
    };
    let grants = if defaults.grants.is_empty() {
        "none".to_owned()
    } else {
        defaults
            .grants
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    };
    let follows = if defaults.follow_last_choice {
        "yes"
    } else {
        "no"
    };
    let mut table = String::new();
    for (label, value) in [
        ("Access level", render::access_level(defaults.access)),
        ("Approval mode", mode),
        ("Grants", &grants),
        ("Follows your last choice", follows),
    ] {
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{label:<26}{value}");
    }
    table
}

#[cfg(test)]
mod tests {
    use concierge_client::NewTaskDefaults;
    use concierge_core::{AccessLevel, ApprovalMode, Grant};

    use super::{Changes, table};
    use crate::Level;
    use crate::Switch;
    use crate::automation::GrantName;

    fn current() -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::FolderAccess,
            approval_mode: ApprovalMode::Ask,
            grants: vec![Grant::BrowserControl],
            follow_last_choice: true,
        }
    }

    fn nothing() -> Changes {
        Changes {
            access: None,
            auto: false,
            ask: false,
            grants: Vec::new(),
            no_grants: false,
            follow_last: None,
        }
    }

    #[test]
    fn naming_nothing_changes_nothing_and_is_noticed() {
        assert!(nothing().is_empty());
        assert_eq!(nothing().applied_to(current()), current());
    }

    #[test]
    fn each_flag_changes_only_its_own_default() {
        let access = Changes {
            access: Some(Level::Home),
            ..nothing()
        };
        let auto = Changes {
            auto: true,
            ..nothing()
        };
        let follow = Changes {
            follow_last: Some(Switch::Off),
            ..nothing()
        };

        assert_eq!(
            access.applied_to(current()),
            NewTaskDefaults {
                access: AccessLevel::HomeAccess,
                ..current()
            }
        );
        assert_eq!(
            auto.applied_to(current()),
            NewTaskDefaults {
                approval_mode: ApprovalMode::Auto,
                ..current()
            }
        );
        assert_eq!(
            follow.applied_to(current()),
            NewTaskDefaults {
                follow_last_choice: false,
                ..current()
            }
        );
        assert!(!access.is_empty() && !auto.is_empty() && !follow.is_empty());
    }

    #[test]
    fn ask_switches_auto_back() {
        let ask = Changes {
            ask: true,
            ..nothing()
        };
        let auto_now = NewTaskDefaults {
            approval_mode: ApprovalMode::Auto,
            ..current()
        };

        assert_eq!(ask.applied_to(auto_now).approval_mode, ApprovalMode::Ask);
    }

    #[test]
    fn grants_named_replace_the_current_ones_and_no_grants_clears_them() {
        let named = Changes {
            grants: vec![GrantName::ComputerUse],
            ..nothing()
        };
        let none = Changes {
            no_grants: true,
            ..nothing()
        };

        assert_eq!(named.applied_to(current()).grants, [Grant::ComputerUse]);
        assert_eq!(none.applied_to(current()).grants, Vec::<Grant>::new());
        assert!(!none.is_empty());
    }

    #[test]
    fn the_table_names_the_four_defaults() {
        assert_eq!(
            table(&current()),
            "Access level              Folder access\n\
             Approval mode             Ask\n\
             Grants                    Browser control\n\
             Follows your last choice  yes\n"
        );
        let bare = NewTaskDefaults {
            grants: Vec::new(),
            follow_last_choice: false,
            ..current()
        };
        assert!(table(&bare).contains("Grants                    none\n"));
        assert!(table(&bare).ends_with("Follows your last choice  no\n"));
    }
}
