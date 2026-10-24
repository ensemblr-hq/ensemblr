//! A setting's row (phase 15 §1.1, §3.3, Builder C): Concierge's row from
//! `ensemblr_ui::settings_parts`, with the badge that says where its value
//! comes from, its control off and why (managed, inert, the file doesn't
//! parse), the failure under it, and a spinner after 300 ms while a change
//! is on its way. Every pane builds its rows with [`setting_row`], the
//! Repository panes (A) too.

use ensemblr_ui::settings_parts;
use gpui::{AnyElement, App, IntoElement as _, SharedString};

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

/// Why a row's control is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Off {
    /// The managed layer locks it.
    Locked,
    /// Nothing in this version reads it.
    Inert,
    /// `config.json` doesn't parse, so nothing can be saved.
    Unparseable,
    /// Ensemblr isn't connected to its daemon.
    Disconnected,
    /// Another row turns it on: the custom prefix needs its source to be
    /// custom.
    NeedsAnother,
}

/// A row's state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct RowState {
    /// Its badge.
    pub(crate) badge: Option<Badge>,
    /// Why its control is off.
    pub(crate) off: Option<Off>,
    /// What went wrong with it: an ignored value, a refused change.
    pub(crate) problem: Option<SharedString>,
    /// A change is on its way.
    pub(crate) pending: bool,
}

/// One setting's row: `label` and `description` beside `control`, as
/// `state` says.
pub(crate) fn setting_row(
    label: impl Into<SharedString>,
    description: Option<SharedString>,
    control: AnyElement,
    state: &RowState,
    cx: &App,
) -> AnyElement {
    let below = state
        .problem
        .clone()
        .map(|problem| settings_parts::note(problem, cx).into_any_element());
    settings_parts::dimmable_row(label, description, control, below, state.off.is_none(), cx)
}
