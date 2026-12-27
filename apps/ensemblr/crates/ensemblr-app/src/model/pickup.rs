//! Issue pickup's plain data (ADR 0275): the pane's rows, joined from what
//! the Base branch declares and what the picked file holds; the form's draft
//! and its problems; the next value of the file a change writes; and a run's
//! record grouped by reason. The checks are the ones the settings parser
//! makes, called here, so the form and the file can't disagree.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::{AutomationList, AutomationView, Failure, LeftOutReason, PickupIssue};
use ensemblr_core::AutomationName;
use ensemblr_core::DiagnosticCode;
use ensemblr_core::automation::declaration::{self, Action, Automation, Shown};
use ensemblr_core::automation::interval::{Span, SpanProblem};
use ensemblr_core::automation::pickup::{PickupLimit, PickupScope, PickupSettings};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::LinkTracker;

/// The most issues one reason of a run's record names.
pub(crate) const SHOWN_PER_REASON: usize = 20;

/// The interval a new pickup's form starts with.
const DEFAULT_EVERY: &str = "15m";

/// The keys of a block that differ between the Base branch and the picked
/// file, each with the file's value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Changes {
    pub(crate) issues: Option<String>,
    pub(crate) prompt: Option<String>,
    pub(crate) every: Option<Span>,
    pub(crate) max_active: Option<PickupLimit>,
    pub(crate) batch: Option<bool>,
}

/// How a row's block in the picked file stands against the Base branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    /// The two say the same, or there is no file to compare.
    Same,
    /// The file changes some keys.
    Changed(Changes),
    /// Only the file declares it.
    New,
    /// The file no longer declares it.
    Removed,
}

/// One pickup the pane lists.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row<'a> {
    pub(crate) name: AutomationName,
    /// What the row's text shows: the Base branch's block, or the file's for
    /// one that isn't merged.
    pub(crate) shown: &'a Automation,
    /// The file's block; `None` when it was removed there.
    pub(crate) edited: Option<&'a Automation>,
    pub(crate) edit: Edit,
    /// The daemon's view; `None` for a block that isn't merged.
    pub(crate) view: Option<&'a AutomationView>,
}

/// The Base branch's pickups: each block as the daemon declares it, with the
/// daemon's view of that same block.
pub(crate) type Merged<'a> = BTreeMap<AutomationName, (Automation, &'a AutomationView)>;

/// The pickups of `list`, by name. A command automation of the same name as a
/// block in a file is not one of them, so no row can borrow its state or
/// approve its command.
pub(crate) fn merged_blocks(list: &AutomationList) -> Merged<'_> {
    list.automations
        .iter()
        .filter(|view| matches!(view.action, Action::Pickup { .. }))
        .map(|view| {
            let automation = Automation {
                every: view.every,
                action: view.action.clone(),
            };
            (view.name, (automation, view))
        })
        .collect()
}

/// The pane's rows, by name: `merged`, from [`merged_blocks`], joined with
/// `edited`, the picked file's. With no file to compare (`None`), the rows are
/// the merged ones.
pub(crate) fn rows<'a>(merged: &'a Merged<'a>, edited: Option<&'a PickupSettings>) -> Vec<Row<'a>> {
    let mut names: Vec<AutomationName> = merged
        .keys()
        .chain(edited.into_iter().flat_map(|edited| edited.pickups.keys()))
        .copied()
        .collect();
    names.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    names.dedup();
    names
        .into_iter()
        .filter_map(|name| {
            let (base, view) = merged
                .get(&name)
                .map(|(block, view)| (block, *view))
                .unzip();
            let file = match edited {
                Some(edited) => edited.pickups.get(&name),
                None => base,
            };
            let shown = base.or(file)?;
            Some(Row {
                name,
                shown,
                edited: file,
                edit: edit(base, file),
                view,
            })
        })
        .collect()
}

/// How the file's block stands against the Base branch's.
fn edit(base: Option<&Automation>, file: Option<&Automation>) -> Edit {
    match (base, file) {
        (Some(base), Some(file)) if base == file => Edit::Same,
        (Some(base), Some(file)) => Edit::Changed(changes(base, file)),
        (Some(_), None) => Edit::Removed,
        (None, _) => Edit::New,
    }
}

/// The keys `file` changes of `base`.
fn changes(base: &Automation, file: &Automation) -> Changes {
    let (Some(was), Some(now)) = (Pickup::of(base), Pickup::of(file)) else {
        return Changes::default();
    };
    Changes {
        issues: (was.issues != now.issues).then(|| now.issues.to_owned()),
        prompt: (was.prompt != now.prompt).then(|| now.prompt.to_owned()),
        every: (base.every != file.every).then_some(file.every),
        max_active: (was.max_active != now.max_active).then_some(now.max_active),
        batch: (was.batch != now.batch).then_some(now.batch),
    }
}

/// A pickup block's keys, borrowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Pickup<'a> {
    pub(crate) issues: &'a str,
    pub(crate) prompt: &'a str,
    pub(crate) max_active: PickupLimit,
    pub(crate) batch: bool,
}

impl<'a> Pickup<'a> {
    /// `automation`'s pickup keys; `None` for a command.
    pub(crate) fn of(automation: &'a Automation) -> Option<Self> {
        match &automation.action {
            Action::Pickup {
                issues,
                prompt,
                max_active,
                batch,
            } => Some(Self {
                issues,
                prompt,
                max_active: *max_active,
                batch: *batch,
            }),
            Action::Command { .. } => None,
        }
    }
}

/// The scope the Base branch declares, when a merged pickup reports it.
pub(crate) fn merged_scope(list: &AutomationList) -> Option<&PickupScope> {
    list.automations
        .iter()
        .find_map(|view| view.pickup.as_ref().map(|status| &status.scope))
}

/// Whether the issues of `tracker` come from the links the user picked in the
/// app and not from the file's scope, which holds before any pickup is merged.
pub(crate) fn is_picked(list: &AutomationList, tracker: LinkTracker) -> bool {
    list.links
        .iter()
        .any(|links| links.picked && links.tracker == tracker)
}

/// `was` with the block `name` added or replaced.
pub(crate) fn with_pickup(
    was: &PickupSettings,
    name: AutomationName,
    automation: Automation,
) -> PickupSettings {
    let mut pickups = was.pickups.clone();
    pickups.insert(name, automation);
    PickupSettings {
        pickups,
        scope: was.scope.clone(),
    }
}

/// `was` without the block `name`.
pub(crate) fn without_pickup(was: &PickupSettings, name: AutomationName) -> PickupSettings {
    let mut pickups = was.pickups.clone();
    pickups.remove(&name);
    PickupSettings {
        pickups,
        scope: was.scope.clone(),
    }
}

/// A field of the form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Field {
    Name,
    Marker,
    Prompt,
    Every,
    AtMost,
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
    Every,
    EveryShort,
    AtMost,
}

/// What the form's fields hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) name: String,
    pub(crate) marker: String,
    pub(crate) prompt: String,
    pub(crate) every: String,
    pub(crate) at_most: String,
    pub(crate) batch: bool,
}

impl Draft {
    /// An Add form's fields.
    pub(crate) fn new() -> Self {
        Self {
            name: String::new(),
            marker: String::new(),
            prompt: String::new(),
            every: DEFAULT_EVERY.to_owned(),
            at_most: String::new(),
            batch: false,
        }
    }

    /// An Edit form's fields, filled from the block `name`. A limit left at
    /// its default is an empty field.
    pub(crate) fn of(name: AutomationName, automation: &Automation) -> Self {
        let Some(pickup) = Pickup::of(automation) else {
            return Self::new();
        };
        Self {
            name: name.to_string(),
            marker: pickup.issues.to_owned(),
            prompt: pickup.prompt.to_owned(),
            every: automation.every.to_string(),
            at_most: if pickup.max_active == PickupLimit::DEFAULT {
                String::new()
            } else {
                pickup.max_active.get().to_string()
            },
            batch: pickup.batch,
        }
    }

    /// What is wrong with `field`; `taken` holds the names another
    /// automation has.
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
            Field::Every => match Span::parse_every(self.every.trim()) {
                Ok(_) => None,
                Err(SpanProblem::TooShort) => Some(Problem::EveryShort),
                Err(_) => Some(Problem::Every),
            },
            Field::AtMost => self.limit().is_none().then_some(Problem::AtMost),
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

    /// The block the fields spell, once none has a problem.
    pub(crate) fn built(&self, taken: &BTreeSet<String>) -> Option<(AutomationName, Automation)> {
        let fields = [
            Field::Name,
            Field::Marker,
            Field::Prompt,
            Field::Every,
            Field::AtMost,
        ];
        if fields
            .into_iter()
            .any(|field| self.problem(field, taken).is_some())
        {
            return None;
        }
        let automation = Automation {
            every: Span::parse_every(self.every.trim()).ok()?,
            action: Action::Pickup {
                issues: declaration::ready_marker(&self.marker).ok()?,
                prompt: declaration::prompt(&self.prompt).ok()?,
                max_active: self.limit()?,
                batch: self.batch,
            },
        };
        Some((AutomationName::new(self.name.trim()).ok()?, automation))
    }
}

/// Whether writing `draft` changes what was approved of the merged block
/// `view`, so it turns off once merged: the merged pickup is on, and the
/// draft's marker or prompt isn't what it shows.
pub(crate) fn turns_off(draft: &Draft, view: Option<&AutomationView>) -> bool {
    let Some(view) =
        view.filter(|view| matches!(view.state, AutomationState::On | AutomationState::Failing))
    else {
        return false;
    };
    let (Ok(issues), Ok(prompt)) = (
        declaration::ready_marker(&draft.marker),
        declaration::prompt(&draft.prompt),
    ) else {
        return false;
    };
    let links = [0; 32];
    view.action.shown(links, None)
        != Shown::Pickup {
            issues,
            prompt,
            links,
            repository: None,
        }
}

/// The names a new block can't take: every automation the Base branch or the
/// picked file declares, a skipped block's included (`skipped`, its
/// diagnostics' paths). `editing` is the block being edited.
pub(crate) fn taken_names<'a>(
    list: Option<&AutomationList>,
    edited: &PickupSettings,
    skipped: impl IntoIterator<Item = &'a str>,
    editing: Option<AutomationName>,
) -> BTreeSet<String> {
    let merged = list
        .into_iter()
        .flat_map(|list| list.automations.iter())
        .map(|view| view.name.to_string());
    let file = edited.pickups.keys().map(ToString::to_string);
    let broken = skipped.into_iter().filter_map(skipped_name);
    let own = editing.map(|name| name.to_string());
    merged
        .chain(file)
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

/// Why a run left an issue out.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Why<'a> {
    Taken,
    OverLimit,
    NotCreated(&'a Failure),
    Interrupted,
}

/// The issues a run left out for one reason.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LeftGroup<'a> {
    pub(crate) why: Why<'a>,
    /// The first [`SHOWN_PER_REASON`] of them.
    pub(crate) issues: Vec<&'a PickupIssue>,
    /// How many more there are.
    pub(crate) more: usize,
}

/// The issues of `left_out` by reason: taken, over the limit, each failure,
/// then interrupted.
pub(crate) fn left_groups(left_out: &[ensemblr_client::LeftOut]) -> Vec<LeftGroup<'_>> {
    let mut found: Vec<(Why<'_>, Vec<&PickupIssue>)> = Vec::new();
    for left in left_out {
        let why = match &left.reason {
            LeftOutReason::Taken { .. } => Why::Taken,
            LeftOutReason::OverLimit => Why::OverLimit,
            LeftOutReason::NotCreated { failure } => Why::NotCreated(failure),
            LeftOutReason::Interrupted => Why::Interrupted,
        };
        match found.iter_mut().find(|(held, _)| *held == why) {
            Some((_, issues)) => issues.push(&left.issue),
            None => found.push((why, vec![&left.issue])),
        }
    }
    found.sort_by_key(|(why, _)| rank(why));
    found
        .into_iter()
        .map(|(why, mut issues)| {
            let more = issues.len().saturating_sub(SHOWN_PER_REASON);
            issues.truncate(SHOWN_PER_REASON);
            LeftGroup { why, issues, more }
        })
        .collect()
}

/// Where a reason's group goes.
const fn rank(why: &Why<'_>) -> u8 {
    match why {
        Why::Taken => 0,
        Why::OverLimit => 1,
        Why::NotCreated(_) => 2,
        Why::Interrupted => 3,
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::expect_used, reason = "literal snapshot fixtures are valid")
)]
pub(crate) mod testing {
    //! Fixtures the pickup tests and scenes share.

    use ensemblr_client::integrations::{LinkRow, LinkState};
    use ensemblr_client::{AutomationView, PickupLinks, PickupStatus};
    use ensemblr_core::automation::state::AutomationState;
    use ensemblr_core::integrations::{LinkKind, LinkTracker};

    use super::{Action, Automation, AutomationName, PickupLimit, PickupScope, Span};

    /// The name `text`; panics when it isn't one.
    pub(crate) fn name(text: &str) -> AutomationName {
        AutomationName::new(text).expect("a valid automation name")
    }

    /// The links `rows` of `tracker`, picked in the app.
    pub(crate) fn picked(tracker: LinkTracker, rows: Vec<LinkRow>) -> PickupLinks {
        PickupLinks {
            tracker,
            picked: true,
            rows: Some(rows),
        }
    }

    /// The link to the `kind` that `name` is the id and name of, in Acme and
    /// narrowed to `teams`.
    pub(crate) fn link(kind: LinkKind, name: &str, teams: &[&str]) -> LinkRow {
        LinkRow {
            kind,
            id: name.to_owned(),
            name: Some(name.to_owned()),
            key: String::new(),
            teams: teams.iter().map(|team| (*team).to_owned()).collect(),
            organizations: vec!["Acme".to_owned()],
            state: LinkState::Found,
        }
    }

    /// Eleven links with long names, a project narrowed to many teams among them.
    pub(crate) fn long_links() -> Vec<LinkRow> {
        let teams = [
            "ENG", "WEB", "API", "OPS", "DATA", "DOCS", "MOBILE", "DESIGN",
        ];
        let narrowed = link(
            LinkKind::Project,
            "Everything the website needs before the relaunch in the second quarter",
            &teams,
        );
        let team = |n| {
            let name = format!("Platform and developer experience working group {n}");
            link(LinkKind::Container, &name, &[])
        };
        std::iter::once(narrowed)
            .chain((1..=10).map(team))
            .collect()
    }

    /// A pickup block that runs every `every`, marked `issues`.
    pub(crate) fn pickup(issues: &str, prompt: &str, every: &str) -> Automation {
        Automation {
            every: Span::parse_every(every).expect("a valid interval"),
            action: Action::Pickup {
                issues: issues.to_owned(),
                prompt: prompt.to_owned(),
                max_active: PickupLimit::DEFAULT,
                batch: false,
            },
        }
    }

    /// The daemon's view of the pickup `block` under `text`, scoped to `scope`.
    pub(crate) fn view(
        text: &str,
        block: &Automation,
        state: AutomationState,
        scope: PickupScope,
    ) -> AutomationView {
        AutomationView {
            name: name(text),
            action: block.action.clone(),
            every: block.every,
            state,
            enabled_at: None,
            last_fired_at: None,
            next_due_at: None,
            latest: None,
            pickup: Some(PickupStatus {
                scope,
                limit: PickupLimit::DEFAULT,
                notices: Vec::new(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::LeftOut;
    use ensemblr_core::WorkspaceId;
    use ensemblr_core::automation::state::AutomationState;
    use ensemblr_core::integrations::IssueSource;

    use super::testing::{name, pickup, view};
    use super::*;
    use crate::model::automations::testing::list;

    /// The picked file holding `blocks`.
    fn file(blocks: &[(&str, Automation)]) -> PickupSettings {
        PickupSettings {
            pickups: blocks
                .iter()
                .map(|(text, block)| (name(text), block.clone()))
                .collect(),
            scope: PickupScope::default(),
        }
    }

    #[test]
    fn a_changed_block_shows_only_its_changed_keys() {
        let base = pickup("Ready", "/go", "15m");
        let held = list(
            vec![view(
                "build",
                &base,
                AutomationState::On,
                PickupScope::default(),
            )],
            false,
        );
        let merged = merged_blocks(&held);
        let edited = file(&[("build", pickup("Ready", "/go fast", "30m"))]);

        let rows = rows(&merged, Some(&edited));

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].shown, &base, "the text shown is the Base branch's");
        assert_eq!(
            rows[0].edit,
            Edit::Changed(Changes {
                issues: None,
                prompt: Some("/go fast".to_owned()),
                every: Some(Span::parse_every("30m").expect("a valid interval")),
                max_active: None,
                batch: None,
            })
        );
    }

    #[test]
    fn rows_say_what_is_only_in_the_file_and_what_it_removes() {
        let base = pickup("Ready", "/go", "15m");
        let held = list(
            vec![view(
                "build",
                &base,
                AutomationState::On,
                PickupScope::default(),
            )],
            false,
        );
        let merged = merged_blocks(&held);
        let edited = file(&[("audit", pickup("Todo", "/sort", "1h"))]);

        let joined = rows(&merged, Some(&edited));

        let edits: Vec<(String, &Edit)> = joined
            .iter()
            .map(|row| (row.name.to_string(), &row.edit))
            .collect();
        assert_eq!(
            edits,
            [
                ("audit".to_owned(), &Edit::New),
                ("build".to_owned(), &Edit::Removed)
            ]
        );
        assert!(joined[0].view.is_none());
        assert_eq!(rows(&merged, None)[0].edit, Edit::Same);
        assert_eq!(joined[0].name, name("audit"), "rows go by name, not length");
    }

    #[test]
    fn a_new_block_cannot_be_turned_on() {
        let held = list(Vec::new(), false);
        let merged = merged_blocks(&held);
        let edited = file(&[("build", pickup("Ready", "/go", "15m"))]);

        let rows = rows(&merged, Some(&edited));

        assert_eq!(rows[0].edit, Edit::New);
        assert!(rows[0].view.is_none(), "there is nothing to enable");
    }

    #[test]
    fn a_goal_command_is_a_problem_of_its_own() {
        let problem = |prompt: &str| {
            let draft = Draft {
                prompt: prompt.to_owned(),
                ..Draft::new()
            };
            draft.problem(Field::Prompt, &BTreeSet::new())
        };

        assert_eq!(problem("/goal ship it"), Some(Problem::Goal));
        assert_eq!(problem("  "), Some(Problem::Prompt));
        assert_eq!(problem("/goals"), None);
    }

    #[test]
    fn only_a_change_of_what_is_on_turns_it_off() {
        let block = pickup("Ready", "/go", "15m");
        let on = view("build", &block, AutomationState::On, PickupScope::default());
        let off = view(
            "build",
            &block,
            AutomationState::Off,
            PickupScope::default(),
        );
        let draft = |marker: &str, prompt: &str, every: &str| Draft {
            marker: marker.to_owned(),
            prompt: prompt.to_owned(),
            every: every.to_owned(),
            ..Draft::of(name("build"), &block)
        };

        assert!(turns_off(&draft("Ready", "/go fast", "15m"), Some(&on)));
        assert!(!turns_off(&draft(" Ready ", "/go", "1h"), Some(&on)));
        assert!(!turns_off(&draft("Ready", "/go fast", "15m"), Some(&off)));
        assert!(!turns_off(&draft("Ready", "/go fast", "15m"), None));
    }

    #[test]
    fn the_form_and_the_parser_refuse_the_same_texts() {
        let good = Draft {
            name: "build".to_owned(),
            marker: "Ready".to_owned(),
            prompt: "/go".to_owned(),
            every: "15m".to_owned(),
            at_most: String::new(),
            batch: false,
        };
        let taken = BTreeSet::new();
        let cases: &[(&str, &str, &str, &str, &str)] = &[
            ("build", "Ready", "/go", "15m", ""),
            ("build", "  ", "/go", "15m", ""),
            ("build", "Ready", "\n", "15m", ""),
            ("build", "Ready", "/go", "59s", ""),
            ("build", "Ready", "/go", "0m", ""),
            ("build", "Ready", "/go", "1d", ""),
            ("build", "Ready", "/go", "15m", "0"),
            ("build", "Ready", "/go", "15m", "11"),
            ("build", "Ready", "/go", "15m", "10"),
            ("-bad name-", "Ready", "/go", "15m", ""),
        ];
        for (text, marker, prompt, every, at_most) in cases {
            let draft = Draft {
                name: (*text).to_owned(),
                marker: (*marker).to_owned(),
                prompt: (*prompt).to_owned(),
                every: (*every).to_owned(),
                at_most: (*at_most).to_owned(),
                batch: false,
            };
            let limit = if at_most.is_empty() {
                String::new()
            } else {
                format!("max_active = {at_most}\n")
            };
            let toml = format!(
                "[automations.\"{text}\"]\nissues = {marker:?}\nprompt = {prompt:?}\nevery = \"{every}\"\n{limit}"
            );
            let parsed = ensemblr_core::settings::parse(&toml);
            let kept = !PickupSettings::of(&parsed.settings).pickups.is_empty()
                && parsed.diagnostics.is_empty();
            assert_eq!(draft.built(&taken).is_some(), kept, "{toml}");
        }
        assert!(good.built(&taken).is_some());
    }

    #[test]
    fn each_field_says_its_own_problem() {
        let draft = Draft {
            every: "30s".to_owned(),
            at_most: "many".to_owned(),
            ..Draft::new()
        };
        let taken = BTreeSet::new();

        assert_eq!(draft.problem(Field::Name, &taken), Some(Problem::Name));
        assert_eq!(draft.problem(Field::Marker, &taken), Some(Problem::Marker));
        assert_eq!(draft.problem(Field::Prompt, &taken), Some(Problem::Prompt));
        assert_eq!(
            draft.problem(Field::Every, &taken),
            Some(Problem::EveryShort)
        );
        assert_eq!(draft.problem(Field::AtMost, &taken), Some(Problem::AtMost));
    }

    #[test]
    fn a_name_taken_by_a_command_is_refused() {
        let held = list(
            vec![crate::model::automations::testing::view(
                "audit",
                "just audit",
                AutomationState::Off,
            )],
            false,
        );
        let edited = file(&[("build", pickup("Ready", "/go", "15m"))]);
        let taken = taken_names(
            Some(&held),
            &edited,
            ["$.automations.broken.every", "$.scripts.run"],
            None,
        );
        let draft = |text: &str| Draft {
            name: text.to_owned(),
            ..Draft::new()
        };

        for text in ["audit", "build", "broken"] {
            assert_eq!(
                draft(text).problem(Field::Name, &taken),
                Some(Problem::NameTaken),
                "{text}"
            );
        }
        assert_eq!(draft("fresh").problem(Field::Name, &taken), None);
        let editing = taken_names(Some(&held), &edited, [], Some(name("build")));
        assert!(!editing.contains("build"));
    }

    #[test]
    fn an_edit_form_round_trips_the_block_it_opened() {
        let block = pickup("Ready", "/go", "1h");
        let draft = Draft::of(name("build"), &block);

        assert_eq!(draft.at_most, "", "the default is an empty field");
        assert_eq!(draft.built(&BTreeSet::new()), Some((name("build"), block)));
    }

    #[test]
    fn left_out_issues_are_grouped_by_reason() {
        let issue = |number: u32| PickupIssue {
            source: IssueSource::Linear,
            identifier: format!("WEB-{number}"),
            url: format!("https://linear.app/acme/issue/WEB-{number}"),
        };
        let left = |number, reason| LeftOut {
            issue: issue(number),
            reason,
        };
        let taken = || LeftOutReason::Taken {
            workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
        };
        let mut all: Vec<LeftOut> = vec![left(1, LeftOutReason::OverLimit)];
        all.extend((2..=25).map(|number| left(number, taken())));
        all.push(left(26, LeftOutReason::Interrupted));

        let groups = left_groups(&all);

        let why: Vec<&Why<'_>> = groups.iter().map(|group| &group.why).collect();
        assert_eq!(why, [&Why::Taken, &Why::OverLimit, &Why::Interrupted]);
        assert_eq!(groups[0].issues.len(), SHOWN_PER_REASON);
        assert_eq!(groups[0].more, 4);
        assert_eq!(groups[1].more, 0);
    }

    #[test]
    fn a_form_keeps_batch_and_a_change_of_it_is_named() {
        let base = pickup("Ready", "/go", "15m");
        let mut batched = base.clone();
        if let Action::Pickup { batch, .. } = &mut batched.action {
            *batch = true;
        }
        let draft = Draft::of(name("build"), &batched);

        assert!(draft.batch);
        assert_eq!(
            draft.built(&BTreeSet::new()),
            Some((name("build"), batched.clone()))
        );
        assert_eq!(changes(&base, &batched).batch, Some(true));
        assert_eq!(changes(&batched, &base).batch, Some(false));
        assert_eq!(changes(&base, &base).batch, None);
    }
}
