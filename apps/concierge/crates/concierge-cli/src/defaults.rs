//! `concierge defaults`: what a new Task starts with when it names nothing
//! (ADR 0032, ADR 0040).

use std::fmt::Write as _;

use clap::{Args, Subcommand, ValueEnum};
use concierge_client::{Client, ModelOption, NewTaskDefaults};
use concierge_core::{ApprovalMode, Grant, ThinkingLevel};

use crate::automation::GrantName;
use crate::{CliError, Level, Switch, never_ask, out, render};

/// What to do with the defaults. Without a command, show them.
#[derive(Debug, Subcommand)]
pub(crate) enum DefaultsCommand {
    /// Change what new Tasks start with. Name what to change; the rest
    /// stays.
    Set(Changes),
}

/// What `defaults set` changes.
#[derive(Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag per Approval mode, `--yes` and `--no-grants`"
)]
pub(crate) struct Changes {
    /// The Access level new Tasks start at.
    #[arg(long, value_enum)]
    access: Option<Level>,
    /// New Tasks act without asking first, except before a permanent delete
    /// (Approval mode Auto).
    #[arg(long, conflicts_with_all = ["ask", "never_ask"])]
    auto: bool,
    /// New Tasks ask before each write, shell command and outbound action
    /// (Approval mode Ask).
    #[arg(long, conflicts_with = "never_ask")]
    ask: bool,
    /// New Tasks never ask, permanent deletes included (Approval mode Never
    /// ask). Asks you to confirm first.
    #[arg(long)]
    never_ask: bool,
    /// Confirm Never ask without being asked, as a script must.
    #[arg(long, requires = "never_ask")]
    yes: bool,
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
    /// The model new Tasks start on, as `claude` names it (such as `opus`),
    /// or `default` for Claude Code's own pick.
    #[arg(long, value_name = "MODEL")]
    model: Option<String>,
    /// How long Claude thinks in new Tasks, or `default` for Claude Code's
    /// own. A model that doesn't offer the level uses the closest one it
    /// does.
    #[arg(long, value_enum, value_name = "LEVEL")]
    thinking: Option<Thinking>,
}

/// A thinking level as `--thinking` takes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Thinking {
    /// Claude Code's default.
    Default,
    /// Quickest answers.
    Low,
    /// A balance of speed and depth.
    Medium,
    /// Thinks longer.
    High,
    /// Thinks longer still.
    Xhigh,
    /// Thinks the longest.
    Max,
}

impl Thinking {
    /// The level it stands for, `None` for Claude Code's default.
    const fn level(self) -> Option<ThinkingLevel> {
        match self {
            Self::Default => None,
            Self::Low => Some(ThinkingLevel::Low),
            Self::Medium => Some(ThinkingLevel::Medium),
            Self::High => Some(ThinkingLevel::High),
            Self::Xhigh => Some(ThinkingLevel::Xhigh),
            Self::Max => Some(ThinkingLevel::Max),
        }
    }
}

/// What the defaults show for Claude Code's own pick.
const CLAUDE_CODE_DEFAULT: &str = "Claude Code's default";

impl Changes {
    /// Whether it names nothing to change.
    const fn is_empty(&self) -> bool {
        self.access.is_none()
            && !self.auto
            && !self.ask
            && !self.never_ask
            && self.grants.is_empty()
            && !self.no_grants
            && self.follow_last.is_none()
            && self.model.is_none()
            && self.thinking.is_none()
    }

    /// The Approval mode a flag names, if one does.
    const fn requested_mode(&self) -> Option<ApprovalMode> {
        crate::flagged_mode(self.auto, self.ask, self.never_ask)
    }

    /// `current` with what this names changed.
    fn applied_to(&self, current: NewTaskDefaults) -> NewTaskDefaults {
        let approval_mode = self.requested_mode().unwrap_or(current.approval_mode);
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
            model: match self.model.as_deref() {
                None => current.model,
                Some("default") => None,
                Some(model) => Some(model.to_owned()),
            },
            thinking_level: self
                .thinking
                .map_or(current.thinking_level, Thinking::level),
            harness: current.harness,
            account: None,
        }
    }
}

/// Shows the defaults, or changes them and shows what was stored.
pub(crate) async fn defaults(
    client: &Client,
    command: Option<DefaultsCommand>,
) -> Result<(), CliError> {
    let answer = match command {
        None => client.new_task_defaults().await?,
        Some(DefaultsCommand::Set(changes)) => {
            if changes.is_empty() {
                return Err(CliError::Usage(
                    "name what to change: --access, --ask, --auto or --never-ask, --grant or --no-grants, \
                     --follow-last, --model, --thinking; `concierge defaults set --help` lists \
                     them"
                        .to_owned(),
                ));
            }
            if !never_ask::confirm(changes.requested_mode(), changes.yes)? {
                return Ok(());
            }
            let current = client.new_task_defaults().await?.defaults;
            client
                .set_new_task_defaults(changes.applied_to(current))
                .await?
        }
    };
    out(&table(&answer.defaults, &answer.models));
    Ok(())
}

/// The default model as `defaults` shows it: its name where `models`
/// offers it, and a warning where a known list doesn't.
fn model_line(model: Option<&str>, models: &[ModelOption]) -> String {
    let Some(model) = model else {
        return CLAUDE_CODE_DEFAULT.to_owned();
    };
    match models.iter().find(|option| option.value == model) {
        Some(option) if !option.display_name.is_empty() && option.display_name != model => {
            format!("{} ({model})", option.display_name)
        }
        Some(_) => model.to_owned(),
        None if models.is_empty() => model.to_owned(),
        None => format!(
            "{model}, which Claude Code no longer offers: new Tasks start on {CLAUDE_CODE_DEFAULT}"
        ),
    }
}

/// The defaults, one per line.
fn table(defaults: &NewTaskDefaults, models: &[ModelOption]) -> String {
    let mode = match defaults.approval_mode {
        ApprovalMode::Ask => "Ask",
        ApprovalMode::Auto => "Auto",
        ApprovalMode::NeverAsk => "Never ask",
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
    let model = model_line(defaults.model.as_deref(), models);
    let thinking = defaults
        .thinking_level
        .map_or_else(|| CLAUDE_CODE_DEFAULT.to_owned(), |level| level.to_string());
    let mut table = String::new();
    for (label, value) in [
        ("Access level", render::access_level(defaults.access)),
        ("Approval mode", mode),
        ("Grants", &grants),
        ("Model", &model),
        ("Thinking level", &thinking),
        ("Follows your last choice", follows),
    ] {
        // Writing to a String can't fail.
        let _infallible = writeln!(table, "{label:<26}{value}");
    }
    table
}

#[cfg(test)]
mod tests {
    use concierge_client::{ModelOption, NewTaskDefaults};
    use concierge_core::{AccessLevel, ApprovalMode, Grant, ThinkingLevel};

    use super::{Changes, Thinking, table};
    use crate::Level;
    use crate::Switch;
    use crate::automation::GrantName;

    fn current() -> NewTaskDefaults {
        NewTaskDefaults {
            access: AccessLevel::FolderAccess,
            approval_mode: ApprovalMode::Ask,
            grants: vec![Grant::BrowserControl],
            follow_last_choice: true,
            model: None,
            thinking_level: None,
            harness: None,
            account: None,
        }
    }

    fn offered(value: &str, display_name: &str) -> ModelOption {
        ModelOption {
            value: value.to_owned(),
            display_name: display_name.to_owned(),
            description: String::new(),
            thinking_levels: None,
            is_default: false,
            default_level: None,
        }
    }

    fn nothing() -> Changes {
        Changes {
            access: None,
            auto: false,
            ask: false,
            never_ask: false,
            yes: false,
            grants: Vec::new(),
            no_grants: false,
            follow_last: None,
            model: None,
            thinking: None,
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
    fn never_ask_sets_the_mode_and_is_named_in_the_table() {
        let never = Changes {
            never_ask: true,
            ..nothing()
        };

        assert!(!never.is_empty());
        let applied = never.applied_to(current());
        assert_eq!(applied.approval_mode, ApprovalMode::NeverAsk);
        assert!(table(&applied, &[]).contains(&format!("{:<26}Never ask\n", "Approval mode")));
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
    fn the_model_and_thinking_level_change_alone_and_default_clears_them() {
        let picked = Changes {
            model: Some("opus".to_owned()),
            thinking: Some(Thinking::Xhigh),
            ..nothing()
        };
        let cleared = Changes {
            model: Some("default".to_owned()),
            thinking: Some(Thinking::Default),
            ..nothing()
        };

        let applied = picked.applied_to(current());
        assert_eq!(
            applied,
            NewTaskDefaults {
                model: Some("opus".to_owned()),
                thinking_level: Some(ThinkingLevel::Xhigh),
                ..current()
            }
        );
        assert_eq!(cleared.applied_to(applied), current());
        assert!(!picked.is_empty() && !cleared.is_empty());
    }

    #[test]
    fn the_table_names_every_default() {
        assert_eq!(
            table(&current(), &[]),
            "Access level              Folder access\n\
             Approval mode             Ask\n\
             Grants                    Browser control\n\
             Model                     Claude Code's default\n\
             Thinking level            Claude Code's default\n\
             Follows your last choice  yes\n"
        );
        let bare = NewTaskDefaults {
            grants: Vec::new(),
            follow_last_choice: false,
            ..current()
        };
        assert!(table(&bare, &[]).contains("Grants                    none\n"));
        assert!(table(&bare, &[]).ends_with("Follows your last choice  no\n"));
    }

    #[test]
    fn the_table_names_the_model_as_offered_and_warns_when_it_is_gone() {
        let picked = NewTaskDefaults {
            model: Some("opus".to_owned()),
            thinking_level: Some(ThinkingLevel::Xhigh),
            ..current()
        };

        let listed = table(&picked, &[offered("opus", "Opus 5.5")]);
        let unknown = table(&picked, &[]);
        let gone = table(&picked, &[offered("fable", "Fable 5.1")]);

        assert!(listed.contains("Model                     Opus 5.5 (opus)\n"));
        assert!(listed.contains("Thinking level            Extra high\n"));
        assert!(unknown.contains("Model                     opus\n"));
        assert!(gone.contains(
            "opus, which Claude Code no longer offers: new Tasks start on Claude Code's default"
        ));
    }
}
