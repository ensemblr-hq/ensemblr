//! The Add and Edit dialog's fields, their problems, and the change a written
//! dialog or a removal makes to a `settings.toml`. The checks are the ones the
//! settings parser makes, called here, so the form and the file can't
//! disagree.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::{AutomationList, AutomationView};
use ensemblr_core::AutomationName;
use ensemblr_core::DiagnosticCode;
use ensemblr_core::automation::declaration::{self, Action, Automation, Shown};
use ensemblr_core::automation::interval::{Span, SpanProblem};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;

/// The interval a new pickup's form starts with.
const PICKUP_EVERY: &str = "15m";

/// The interval a new scheduled command's form starts with.
const COMMAND_EVERY: &str = "24h";

/// Which dialog: an Issue pickup's, or a scheduled command's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Pickup,
    Command,
}

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Field {
    Name,
    Marker,
    Prompt,
    Command,
    Every,
    AtMost,
    Timeout,
}

impl Kind {
    /// The fields the dialog shows, in the order it shows them.
    pub(crate) const fn fields(self) -> &'static [Field] {
        match self {
            Self::Pickup => &[
                Field::Name,
                Field::Marker,
                Field::Prompt,
                Field::Every,
                Field::AtMost,
            ],
            Self::Command => &[Field::Name, Field::Command, Field::Every, Field::Timeout],
        }
    }
}

/// What is wrong with a field's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    Name,
    NameTaken,
    Marker,
    Prompt,
    /// The prompt has text the file's parser refuses: a `/goal` command,
    /// which only the user may send.
    Goal,
    Command,
    Every,
    EveryShort,
    AtMost,
    Timeout,
}

/// What the form's fields hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) marker: String,
    pub(crate) prompt: String,
    pub(crate) command: String,
    pub(crate) every: String,
    pub(crate) at_most: String,
    pub(crate) timeout: String,
    pub(crate) batch: bool,
    /// What the block being edited runs; `None` for a new one.
    pub(crate) opened: Option<Action>,
}

/// `now`, trimmed, or `opened` byte for byte when a text field shows the same:
/// a field drops carriage returns, and the user sees no white space around it.
fn unless_untouched(now: &str, opened: Option<&str>) -> String {
    let seen = |text: &str| text.trim().replace('\r', "");
    match opened {
        Some(opened) if seen(opened) == seen(now) => opened.to_owned(),
        _ => now.trim().to_owned(),
    }
}

impl Draft {
    /// An Add form's fields for a `kind`.
    pub(crate) fn new(kind: Kind) -> Self {
        let every = match kind {
            Kind::Pickup => PICKUP_EVERY,
            Kind::Command => COMMAND_EVERY,
        };
        Self {
            kind,
            name: String::new(),
            marker: String::new(),
            prompt: String::new(),
            command: String::new(),
            every: every.to_owned(),
            at_most: String::new(),
            timeout: Span::DEFAULT_TIMEOUT.to_string(),
            batch: false,
            opened: None,
        }
    }

    /// An Edit form's fields, filled from the block `name`. A pickup limit left
    /// at its default is an empty field.
    pub(crate) fn of(name: AutomationName, automation: &Automation) -> Self {
        let filled = Self {
            name: name.to_string(),
            every: automation.every.to_string(),
            opened: Some(automation.action.clone()),
            ..Self::new(match automation.action {
                Action::Pickup { .. } => Kind::Pickup,
                Action::Command { .. } => Kind::Command,
            })
        };
        match &automation.action {
            Action::Pickup {
                issues,
                prompt,
                max_active,
                batch,
            } => Self {
                marker: issues.clone(),
                prompt: prompt.clone(),
                at_most: if *max_active == PickupLimit::DEFAULT {
                    String::new()
                } else {
                    max_active.get().to_string()
                },
                batch: *batch,
                ..filled
            },
            Action::Command { command, timeout } => Self {
                command: command.clone(),
                timeout: timeout.to_string(),
                ..filled
            },
        }
    }

    /// What is wrong with `field`; `taken` holds the names another automation
    /// has.
    pub(crate) fn problem(&self, field: Field, taken: &BTreeSet<String>) -> Option<Problem> {
        match field {
            Field::Name => match AutomationName::new(self.name.trim()) {
                Err(_) => Some(Problem::Name),
                Ok(name) => taken
                    .contains(&name.to_string())
                    .then_some(Problem::NameTaken),
            },
            Field::Marker => declaration::ready_marker(&self.marker)
                .err()
                .map(|_| Problem::Marker),
            Field::Prompt => declaration::prompt(&self.prompt)
                .err()
                .map(|refused| match refused {
                    DiagnosticCode::InvalidValue => Problem::Goal,
                    _ => Problem::Prompt,
                }),
            Field::Command => self.command.trim().is_empty().then_some(Problem::Command),
            Field::Every => match Span::parse_every(self.every.trim()) {
                Ok(_) => None,
                Err(SpanProblem::TooShort) => Some(Problem::EveryShort),
                Err(_) => Some(Problem::Every),
            },
            Field::AtMost => self.limit().is_none().then_some(Problem::AtMost),
            Field::Timeout => Span::parse(self.timeout.trim())
                .is_err()
                .then_some(Problem::Timeout),
        }
    }

    /// The limit the At most field spells; an empty one is the default.
    fn limit(&self) -> Option<PickupLimit> {
        let text = self.at_most.trim();
        if text.is_empty() {
            return Some(PickupLimit::DEFAULT);
        }
        text.parse().ok().and_then(PickupLimit::new)
    }

    /// The command to write.
    fn command_text(&self) -> String {
        let opened = match &self.opened {
            Some(Action::Command { command, .. }) => Some(command.as_str()),
            _ => None,
        };
        unless_untouched(&self.command, opened)
    }

    /// The prompt to write.
    fn prompt_text(&self) -> String {
        let opened = match &self.opened {
            Some(Action::Pickup { prompt, .. }) => Some(prompt.as_str()),
            _ => None,
        };
        unless_untouched(&self.prompt, opened)
    }

    /// The block the fields spell, once none has a problem.
    pub(crate) fn built(&self, taken: &BTreeSet<String>) -> Option<(AutomationName, Automation)> {
        if self
            .kind
            .fields()
            .iter()
            .any(|field| self.problem(*field, taken).is_some())
        {
            return None;
        }
        let action = match self.kind {
            Kind::Pickup => Action::Pickup {
                issues: declaration::ready_marker(&self.marker).ok()?,
                prompt: declaration::prompt(&self.prompt_text()).ok()?,
                max_active: self.limit()?,
                batch: self.batch,
            },
            Kind::Command => Action::Command {
                command: self.command_text(),
                timeout: Span::parse(self.timeout.trim()).ok()?,
            },
        };
        let automation = Automation {
            every: Span::parse_every(self.every.trim()).ok()?,
            action,
        };
        Some((AutomationName::new(self.name.trim()).ok()?, automation))
    }
}

/// Whether writing `draft` changes what was approved of the merged block
/// `view`, so it turns off once merged: the merged automation is on, and the
/// draft's command, or its marker or prompt, isn't what it shows.
pub(crate) fn turns_off(draft: &Draft, view: Option<&AutomationView>) -> bool {
    let Some(view) =
        view.filter(|view| matches!(view.state, AutomationState::On | AutomationState::Failing))
    else {
        return false;
    };
    let links = [0; 32];
    let written = match draft.kind {
        Kind::Pickup => {
            let (Ok(issues), Ok(prompt)) = (
                declaration::ready_marker(&draft.marker),
                declaration::prompt(&draft.prompt_text()),
            ) else {
                return false;
            };
            Shown::Pickup {
                issues,
                prompt,
                links,
                repository: None,
            }
        }
        Kind::Command => Shown::Command {
            command: draft.command_text(),
        },
    };
    view.action.shown(links, None) != written
}

/// The names a new block can't take: every automation the Base branch or the
/// file declares, a skipped block's included (`skipped`, its diagnostics'
/// paths). `editing` is the block being edited.
pub(crate) fn taken_names<'a>(
    list: Option<&AutomationList>,
    file: &BTreeMap<AutomationName, Automation>,
    skipped: impl IntoIterator<Item = &'a str>,
    editing: Option<AutomationName>,
) -> BTreeSet<String> {
    let merged = list
        .into_iter()
        .flat_map(|list| list.automations.iter())
        .map(|view| view.name.to_string());
    let declared = file.keys().map(ToString::to_string);
    let broken = skipped.into_iter().filter_map(skipped_name);
    let own = editing.map(|name| name.to_string());
    merged
        .chain(declared)
        .chain(broken)
        .filter(|name| own.as_ref() != Some(name))
        .collect()
}

/// The automation a diagnostic's `path`, such as `$.automations.build.every`,
/// is about.
pub(crate) fn skipped_name(path: &str) -> Option<String> {
    let rest = path.strip_prefix("$.automations.")?;
    rest.split('.').next().map(str::to_owned)
}

/// One change a dialog or a removal makes to a file's automations.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Change {
    pub(crate) name: AutomationName,
    /// The block to write; `None` removes it.
    pub(crate) block: Option<Automation>,
    /// The block the name holds in the file the change is applied to; `None`
    /// is a file that doesn't declare it.
    pub(crate) expected: Option<Automation>,
}

impl Change {
    /// The automations `was` holds with this change applied; `None` when the
    /// name no longer holds what the change was made against.
    pub(crate) fn applied(
        &self,
        was: &BTreeMap<AutomationName, Automation>,
    ) -> Option<BTreeMap<AutomationName, Automation>> {
        if self.expected.as_ref() != was.get(&self.name) {
            return None;
        }
        let mut next = was.clone();
        match &self.block {
            Some(block) => next.insert(self.name, block.clone()),
            None => next.remove(&self.name),
        };
        Some(next)
    }
}

#[cfg(test)]
mod tests;
