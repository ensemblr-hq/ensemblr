//! A pane's rows from the config snapshot, as plain data (phase 15,
//! Builder C): each [`RowModel`] with its value, badge, lock, inert mark,
//! diagnostic and the row that enables it, and why its control is off.

use ensemblr_client::settings::{ConfigDiagnostic, ConfigSnapshot, FileState};
use ensemblr_core::config::copy::app_only;
use ensemblr_core::config::resolve::Source;
use ensemblr_core::config::spec::{INERT, SettingId};
use serde_json::Value;

/// Where a value comes from, as its badge says; the built-in value has
/// none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Badge {
    /// `config.json`.
    Config,
    /// The managed layer: locked.
    Locked,
    /// The committed `.ensemblr/settings.toml`.
    SettingsToml,
    /// The user's own value for this Project, on this Machine.
    Personal,
    /// `config.json`'s `repositoryDefaults`, `repositoryRules` or `app.git`.
    UserDefault,
    /// A `.worktreeinclude`.
    WorktreeInclude,
    /// `ENSEMBLR_NEXT_ROOT` or `ENSEMBLR_NEXT_DIRS`.
    Environment,
}

/// Why a row's control is off, the first that holds in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Off {
    /// `config.json` doesn't parse, so nothing can be saved.
    Unparseable,
    /// Ensemblr isn't connected to its daemon.
    Disconnected,
    /// The managed layer locks it.
    Locked,
    /// Nothing in this version reads it.
    Inert,
    /// Another row turns it on: the custom prefix needs its source to be
    /// custom.
    NeedsAnother,
    /// Settings edits another Environment, and only the app on that Machine
    /// reads this one.
    AppOnly,
}

/// A change on its way, as the config model holds it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Pending {
    /// The value it sets; `None` removes the key.
    pub(crate) value: Option<Value>,
    /// It has waited long enough to show a spinner.
    pub(crate) slow: bool,
}

/// What a pane's rows are made from.
pub(crate) struct Facts<'a> {
    /// The config.
    pub(crate) snapshot: &'a ConfigSnapshot,
    /// Changes can be saved: the app is connected.
    pub(crate) connected: bool,
    /// A setting's change on its way.
    pub(crate) pending: &'a dyn Fn(SettingId) -> Option<Pending>,
    /// The config is another Environment's, not this computer's.
    pub(crate) elsewhere: bool,
}

/// One setting's row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowModel {
    /// Which.
    pub(crate) id: SettingId,
    /// The value it shows: the change on its way, else the daemon's.
    pub(crate) value: Value,
    /// Where the value comes from.
    pub(crate) badge: Option<Badge>,
    /// The managed layer locks it.
    pub(crate) locked: bool,
    /// Nothing in this version reads it.
    pub(crate) inert: bool,
    /// The value the file has that was ignored, and why.
    pub(crate) diagnostic: Option<ConfigDiagnostic>,
    /// The row that turns this one on, while it is off.
    pub(crate) enabled_by: Option<SettingId>,
    /// A change has waited long enough for a spinner.
    pub(crate) pending: bool,
    /// Why its control is off.
    pub(crate) off: Option<Off>,
}

impl RowModel {
    /// Its value as text, for a choice or a field.
    pub(crate) fn text(&self) -> Option<&str> {
        self.value.as_str()
    }

    /// Its value as a switch's.
    pub(crate) fn on(&self) -> bool {
        self.value.as_bool().unwrap_or(false)
    }
}

/// Whether a value turns another row on.
type Enables = fn(&Value) -> bool;

/// The row `id` turns `of` on through, and the value that does.
fn enabler(of: SettingId) -> Option<(SettingId, Enables)> {
    match of {
        SettingId::BranchPrefixCustom => Some((SettingId::BranchPrefixSource, |value| {
            value.as_str() == Some("custom")
        })),
        SettingId::QueueConcurrency
        | SettingId::QueueNiceness
        | SettingId::QueueExtraPatterns
        | SettingId::QueueExemptPatterns => Some((SettingId::QueueEnabled, |value| {
            value.as_bool() == Some(true)
        })),
        _ => None,
    }
}

/// `id`'s value now: the change on its way, else the daemon's, else its
/// default.
fn value_of(id: SettingId, facts: &Facts<'_>) -> (Value, Option<Badge>, bool) {
    let resolved = facts
        .snapshot
        .values
        .iter()
        .find(|resolved| resolved.id == id);
    let locked = resolved.is_some_and(|resolved| resolved.locked);
    let default = || id.spec().map_or(Value::Null, |spec| (spec.default)());
    if let Some(pending) = (facts.pending)(id) {
        let badge = pending.value.is_some().then_some(Badge::Config);
        return (pending.value.unwrap_or_else(default), badge, locked);
    }
    match resolved {
        Some(resolved) => {
            let badge = match resolved.source {
                Source::Managed => Some(Badge::Locked),
                Source::Config | Source::LegacyUi => Some(Badge::Config),
                Source::BuiltIn => None,
            };
            (resolved.value.clone(), badge, locked)
        }
        None => (default(), None, false),
    }
}

/// `id`'s row.
pub(crate) fn row(id: SettingId, facts: &Facts<'_>) -> RowModel {
    let (value, badge, locked) = value_of(id, facts);
    let inert = INERT.contains(&id);
    let enabled_by = enabler(id).and_then(|(by, enables)| {
        let (value, _, _) = value_of(by, facts);
        (!enables(&value)).then_some(by)
    });
    let unparseable = matches!(facts.snapshot.file, FileState::Unparseable { .. });
    let off = if unparseable {
        Some(Off::Unparseable)
    } else if !facts.connected {
        Some(Off::Disconnected)
    } else if facts.elsewhere && app_only(id) {
        Some(Off::AppOnly)
    } else if locked {
        Some(Off::Locked)
    } else if inert {
        Some(Off::Inert)
    } else {
        enabled_by.map(|_| Off::NeedsAnother)
    };
    RowModel {
        id,
        diagnostic: facts
            .snapshot
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.setting == Some(id))
            .cloned(),
        pending: (facts.pending)(id).is_some_and(|pending| pending.slow),
        value,
        badge,
        locked,
        inert,
        enabled_by,
        off,
    }
}

/// Every row `pane` shows, group by group.
#[cfg(test)]
pub(crate) fn rows(pane: super::Pane, facts: &Facts<'_>) -> Vec<RowModel> {
    super::panes::groups(pane)
        .iter()
        .flat_map(|group| group.settings)
        .map(|id| row(*id, facts))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ensemblr_client::settings::{ConfigDiagnostic, ConfigSnapshot, FileState};
    use ensemblr_core::config::resolve::{Resolved, Source};
    use ensemblr_core::config::spec::{INERT, SettingId};
    use ensemblr_core::root::{RootInfo, RootSource};
    use ensemblr_core::{Diagnostic, DiagnosticCode, Severity};
    use serde_json::{Value, json};

    use super::{Badge, Facts, Off, Pending, row, rows};
    use crate::model::settings::Pane;

    fn snapshot(values: Vec<Resolved>) -> ConfigSnapshot {
        ConfigSnapshot {
            revision: 1,
            path: PathBuf::from("/tmp/config.json"),
            file: FileState::Parsed,
            last_good_at_ms: Some(0),
            values,
            diagnostics: Vec::new(),
            root: RootInfo {
                path: PathBuf::from("/home/me/Ensemblr-next"),
                source: RootSource::Default,
            },
        }
    }

    fn resolved(id: SettingId, value: Value, source: Source, locked: bool) -> Resolved {
        Resolved {
            id,
            value,
            source,
            locked,
        }
    }

    fn none(_: SettingId) -> Option<Pending> {
        None
    }

    fn facts(snapshot: &ConfigSnapshot) -> Facts<'_> {
        Facts {
            snapshot,
            connected: true,
            pending: &none,
            elsewhere: false,
        }
    }

    #[test]
    fn another_environments_app_only_row_is_greyed_and_its_agent_rows_are_not() {
        let snapshot = snapshot(Vec::new());
        let elsewhere = Facts {
            elsewhere: true,
            ..facts(&snapshot)
        };
        assert_eq!(
            row(SettingId::SendShortcut, &elsewhere).off,
            Some(Off::AppOnly)
        );
        assert_eq!(row(SettingId::DefaultModel, &elsewhere).off, None);
        assert_eq!(row(SettingId::SendShortcut, &facts(&snapshot)).off, None);
    }

    #[test]
    fn a_locked_row_is_disabled_and_says_why() {
        let snapshot = snapshot(vec![resolved(
            SettingId::SendShortcut,
            json!("mod+enter"),
            Source::Managed,
            true,
        )]);
        let row = row(SettingId::SendShortcut, &facts(&snapshot));
        assert_eq!(row.off, Some(Off::Locked));
        assert_eq!(row.badge, Some(Badge::Locked));
        assert_eq!(row.value, json!("mod+enter"));
        assert_eq!(
            crate::strings::settings_rows::off(Off::Locked),
            "Your organisation manages this setting."
        );
    }

    #[test]
    fn inert_settings_are_listed() {
        let snapshot = snapshot(Vec::new());
        let inert: Vec<SettingId> = SettingId::ALL
            .iter()
            .filter(|id| row(**id, &facts(&snapshot)).off == Some(Off::Inert))
            .copied()
            .collect();
        // The list is the honest one: each of these has no consumer yet.
        assert_eq!(inert, INERT);
        assert_eq!(inert, [SettingId::Language, SettingId::AutomaticUpdates]);
    }

    #[test]
    fn a_value_from_the_file_has_a_badge_and_the_default_none() {
        let snapshot = snapshot(vec![
            resolved(SettingId::Theme, json!("dark"), Source::Config, false),
            resolved(
                SettingId::CodeTheme,
                json!("catppuccin-mocha"),
                Source::BuiltIn,
                false,
            ),
        ]);
        assert_eq!(
            row(SettingId::Theme, &facts(&snapshot)).badge,
            Some(Badge::Config)
        );
        assert_eq!(row(SettingId::CodeTheme, &facts(&snapshot)).badge, None);
    }

    #[test]
    fn a_change_on_its_way_shows_before_the_daemon_confirms_it() {
        let snapshot = snapshot(vec![resolved(
            SettingId::Theme,
            json!("system"),
            Source::BuiltIn,
            false,
        )]);
        let pending = |id: SettingId| {
            (id == SettingId::Theme).then(|| Pending {
                value: Some(json!("dark")),
                slow: true,
            })
        };
        let facts = Facts {
            snapshot: &snapshot,
            connected: true,
            pending: &pending,
            elsewhere: false,
        };
        let row = row(SettingId::Theme, &facts);
        assert_eq!(row.value, json!("dark"));
        assert!(row.pending);
        assert_eq!(row.badge, Some(Badge::Config));
    }

    #[test]
    fn the_custom_prefix_needs_its_source_to_be_custom() {
        let mut snapshot = snapshot(vec![resolved(
            SettingId::BranchPrefixSource,
            json!("github-username"),
            Source::BuiltIn,
            false,
        )]);
        let off = row(SettingId::BranchPrefixCustom, &facts(&snapshot));
        assert_eq!(off.off, Some(Off::NeedsAnother));
        assert_eq!(off.enabled_by, Some(SettingId::BranchPrefixSource));
        snapshot.values = vec![resolved(
            SettingId::BranchPrefixSource,
            json!("custom"),
            Source::Config,
            false,
        )];
        assert_eq!(
            row(SettingId::BranchPrefixCustom, &facts(&snapshot)).off,
            None
        );
    }

    #[test]
    fn an_unparseable_file_turns_every_control_off() {
        let mut snapshot = snapshot(Vec::new());
        snapshot.file = FileState::Unparseable {
            line: 12,
            column: 4,
        };
        for row in rows(Pane::General, &facts(&snapshot)) {
            assert_eq!(row.off, Some(Off::Unparseable), "{:?}", row.id);
        }
    }

    #[test]
    fn a_field_keeps_the_diagnostic_of_the_value_it_ignored() {
        let mut snapshot = snapshot(Vec::new());
        snapshot.diagnostics = vec![ConfigDiagnostic {
            setting: Some(SettingId::Theme),
            found: Some(json!("blue")),
            diagnostic: Diagnostic {
                severity: Severity::Warning,
                path: "app.appearance.theme".to_owned(),
                code: DiagnosticCode::InvalidValue,
            },
        }];
        let theme = row(SettingId::Theme, &facts(&snapshot));
        assert_eq!(
            theme.diagnostic.and_then(|diagnostic| diagnostic.found),
            Some(json!("blue"))
        );
    }
}
