//! Issue pickup's pure rules (ADR 0275): the limit, what a repository scopes,
//! when a label or status is the ready marker, which page a Session is sent,
//! the order issues are started in, and what Settings edits of a file.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::DateTime;
use serde::{Deserialize, Serialize};

use super::AutomationName;
use super::declaration::{Action, Automation};
use crate::Tracker;
use crate::integrations::KaneoProjectClaim;
use crate::settings::RepoSettings;

/// The most Sessions of one Project that pickup keeps at work, 1 to 10.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct PickupLimit(u8);

impl PickupLimit {
    /// The smallest limit.
    pub const MIN: u8 = 1;
    /// The largest limit.
    pub const MAX: u8 = 10;
    /// The limit of a block that sets no `max_active`.
    pub const DEFAULT: Self = Self(2);

    /// The limit `value` spells; `None` outside 1 to 10.
    #[must_use]
    pub const fn new(value: u8) -> Option<Self> {
        if value >= Self::MIN && value <= Self::MAX {
            Some(Self(value))
        } else {
            None
        }
    }

    /// The limit as a number.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for PickupLimit {
    type Error = String;

    /// The limit `value` spells.
    ///
    /// # Errors
    ///
    /// A message naming the range, for a `value` outside it.
    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value).ok_or_else(|| format!("a limit is from {} to {}", Self::MIN, Self::MAX))
    }
}

impl From<PickupLimit> for u8 {
    /// The limit as a number.
    fn from(limit: PickupLimit) -> Self {
        limit.get()
    }
}

/// Which tracker containers a repository's pickup is scoped to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupScope {
    /// `[linear] teams`: keys or ids.
    pub linear_teams: Vec<String>,
    /// `[linear] projects`: names or ids.
    pub linear_projects: Vec<String>,
    /// `[kaneo] projects`: keys or ids.
    pub kaneo_projects: Vec<KaneoProjectClaim>,
}

impl PickupScope {
    /// The scope `settings` declares.
    #[must_use]
    pub fn of(settings: &RepoSettings) -> Self {
        Self {
            linear_teams: settings.linear_teams.clone().unwrap_or_default(),
            linear_projects: settings.linear_projects.clone().unwrap_or_default(),
            kaneo_projects: settings.kaneo_projects.clone(),
        }
    }
}

/// What the Issue pickup pane edits of a settings file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupSettings {
    /// The blocks whose action is a pickup.
    pub pickups: BTreeMap<AutomationName, Automation>,
    /// The three scope lists.
    pub scope: PickupScope,
}

impl PickupSettings {
    /// What the pane edits of `settings`.
    #[must_use]
    pub fn of(settings: &RepoSettings) -> Self {
        Self {
            pickups: settings
                .automations
                .iter()
                .filter(|(_, automation)| matches!(automation.action, Action::Pickup { .. }))
                .map(|(name, automation)| (*name, automation.clone()))
                .collect(),
            scope: PickupScope::of(settings),
        }
    }
}

/// Whether the label or status `name` is the ready marker `marker`: the same
/// text once both are trimmed and lowercased.
#[must_use]
pub fn marks(marker: &str, name: &str) -> bool {
    marker.trim().to_lowercase() == name.trim().to_lowercase()
}

/// The page a picked-up Session is sent: `url`, but a Linear issue's cut
/// after its identifier, so the title's slug stays out of the message.
#[must_use]
pub fn page<'a>(tracker: &Tracker, url: &'a str) -> Cow<'a, str> {
    if !matches!(tracker, Tracker::Linear(_)) {
        return Cow::Borrowed(url);
    }
    let end = url.find("/issue/").and_then(|at| {
        let identifier = at + "/issue/".len();
        url.get(identifier..)?
            .find(['/', '?', '#'])
            .map(|end| identifier + end)
    });
    Cow::Borrowed(end.and_then(|end| url.get(..end)).unwrap_or(url))
}

/// The order pickup starts two issues in, each a priority and an update time:
/// priority 1 to 4 before 0, then the oldest time. A time that isn't RFC 3339
/// sorts last.
#[must_use]
pub fn order(a: (u8, &str), b: (u8, &str)) -> Ordering {
    let key = |(priority, updated_at): (u8, &str)| {
        let time = DateTime::parse_from_rfc3339(updated_at)
            .ok()
            .map(|time| time.timestamp_micros());
        let priority = if priority == 0 { u8::MAX } else { priority };
        (priority, time.is_none(), time)
    };
    key(a).cmp(&key(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::interval::Span;

    #[test]
    fn a_limit_is_from_one_to_ten() {
        assert_eq!(PickupLimit::new(0), None);
        assert_eq!(PickupLimit::new(1).map(PickupLimit::get), Some(1));
        assert_eq!(PickupLimit::new(10).map(PickupLimit::get), Some(10));
        assert_eq!(PickupLimit::new(11), None);
        assert!(serde_json::from_str::<PickupLimit>("11").is_err());
        assert_eq!(
            serde_json::to_string(&PickupLimit::DEFAULT).ok().as_deref(),
            Some("2")
        );
    }

    #[test]
    fn a_marker_matches_without_regard_to_case_or_edges() {
        assert!(marks("Ready for agent", " ready FOR Agent "));
        assert!(marks("ÜBERPRÜFT", "überprüft"));
        assert!(!marks("Ready", "Ready for agent"));
    }

    #[test]
    fn only_a_linear_page_is_cut_after_its_identifier() {
        let linear: Tracker = serde_json::from_value(serde_json::json!({
            "kind": "linear",
            "organization": "org",
            "issue": "issue",
            "identifier": "ENG-1",
            "team": "team",
        }))
        .unwrap_or(Tracker::Other);
        assert!(matches!(linear, Tracker::Linear(_)));
        let url = "https://linear.app/acme/issue/ENG-1/a-secret-title";
        assert_eq!(page(&linear, url), "https://linear.app/acme/issue/ENG-1");
        assert_eq!(
            page(&linear, "https://linear.app/acme/issue/ENG-1"),
            "https://linear.app/acme/issue/ENG-1"
        );
        assert_eq!(page(&Tracker::Other, url), url);
    }

    #[test]
    fn issues_start_by_priority_then_age() {
        let early = "2026-01-01T00:00:00Z";
        let later = "2026-01-01T00:00:00.500Z";
        let mut issues = [
            (0, early),
            (4, early),
            (1, "not a time"),
            (1, later),
            (1, early),
        ];
        issues.sort_by(|a, b| order(*a, *b));
        assert_eq!(
            issues,
            [
                (1, early),
                (1, later),
                (1, "not a time"),
                (4, early),
                (0, early),
            ]
        );
    }

    #[test]
    fn the_pane_edits_only_the_pickups_and_the_scope() {
        let name = |text| AutomationName::new(text).unwrap_or_else(|error| panic!("{error}"));
        let automation = |action| Automation {
            every: Span::DEFAULT_TIMEOUT,
            action,
        };
        let pickup = automation(Action::Pickup {
            issues: "Ready".to_owned(),
            prompt: "go".to_owned(),
            max_active: PickupLimit::DEFAULT,
        });
        let settings = RepoSettings {
            linear_teams: Some(vec!["WEB".to_owned()]),
            automations: BTreeMap::from([
                (name("build"), pickup.clone()),
                (
                    name("audit"),
                    automation(Action::Command {
                        command: "true".to_owned(),
                        timeout: Span::DEFAULT_TIMEOUT,
                    }),
                ),
            ]),
            ..RepoSettings::default()
        };

        let edited = PickupSettings::of(&settings);

        assert_eq!(edited.pickups, BTreeMap::from([(name("build"), pickup)]));
        assert_eq!(edited.scope.linear_teams, ["WEB"]);
        assert_eq!(edited.scope.linear_projects, Vec::<String>::new());
    }
}
