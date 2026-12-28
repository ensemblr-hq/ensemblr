//! The Repository panes (phase 15 §1.10, Builder A): each key's value in
//! effect and its source over the user's own override and, in a
//! disclosure, every layer; writes go to the Personal table, or to a live Workspace's
//! `settings.toml` the user names, never the Project's checkout. `secrets`
//! hosts phase 14's body. This module holds what the panes share: the
//! state each is built on, the empty, loading and refused states, a key's
//! row and the pickers.

pub(super) mod actions;
mod automations;
mod environment;
pub(crate) mod git;
mod issues;
mod machines;
mod pickup;
mod scripts;
mod secrets;
mod security;
mod settings_file;

pub(crate) use secrets::trailing_notice;

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::WorkspaceId;
use ensemblr_core::layers::Provenance;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{alert, alert_of, note, note_with_code, with_code};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::pane::PaneContext;
use super::row::{Badge, RowState};
use crate::model::settings::Pane;
use crate::model::settings::repo::{KeyRow, Target, targets};
use crate::state::automations::Automations;
use crate::state::repo_settings::RepoSettings;
use crate::strings::repo_settings as words;

/// The Repository pane `pane`.
pub(super) fn pane(
    pane: Pane,
    context: &PaneContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    if pane == Pane::RepoSecrets {
        return secrets::pane(context, window, cx);
    }
    let (app, project) = (context.app.clone(), context.project);
    if pane == Pane::RepoIssues {
        return cx
            .new(|cx| issues::IssuesPane::new(app, project, cx))
            .into();
    }
    let state = cx.new(|cx| RepoSettings::new(app, project, cx));
    view(pane, state, window, cx)
}

/// The Repository pane `pane` over `state`.
fn view(pane: Pane, state: Entity<RepoSettings>, window: &mut Window, cx: &mut App) -> AnyView {
    match pane {
        Pane::RepoGit => cx.new(|cx| git::GitPane::new(state, window, cx)).into(),
        Pane::RepoScripts => scripts_page(state, window, cx),
        Pane::RepoSettingsFile => cx
            .new(|cx| settings_file::SettingsFilePane::new(state, cx))
            .into(),
        Pane::RepoActions => cx
            .new(|cx| actions::ActionsPane::new(state, window, cx))
            .into(),
        Pane::RepoSecurity => cx.new(|cx| security::SecurityPane::new(state, cx)).into(),
        _ => cx
            .new(|cx| environment::EnvironmentPane::new(state, window, cx))
            .into(),
    }
}

/// The Scripts page: the scripts pane, Where automations run and the
/// Project's Automations, which read the automation checkout of the Machine
/// that runs them, not a Workspace's file.
fn scripts_page(state: Entity<RepoSettings>, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, project) = {
        let settings = state.read(cx);
        (settings.app().clone(), settings.project())
    };
    let scripts = cx.new(|cx| scripts::ScriptsPane::new(state.clone(), window, cx));
    let shared = cx.new(|cx| Automations::new(app.clone(), project, cx));
    let machines = cx.new(|cx| machines::MachinesSection::new(app, shared.clone(), cx));
    let pickup = cx.new(|cx| pickup::PickupSection::new(state, shared.clone(), cx));
    let automations = cx.new(|cx| automations::AutomationsSection::new(shared.clone(), cx));
    cx.new(|cx| {
        cx.observe(&shared, |_, _, cx| cx.notify()).detach();
        ScriptsPage {
            runner: shared,
            scripts,
            machines,
            pickup,
            automations,
        }
    })
    .into()
}

/// The Scripts page's parts, one over the other.
struct ScriptsPage {
    /// What the sections below share, whose alerts the page says once.
    runner: Entity<Automations>,
    scripts: Entity<scripts::ScriptsPane>,
    machines: Entity<machines::MachinesSection>,
    pickup: Entity<pickup::PickupSection>,
    automations: Entity<automations::AutomationsSection>,
}

impl gpui::Render for ScriptsPage {
    /// The scripts pane, then where automations run, what the runner refused,
    /// Issue pickup and the Automations section.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl gpui::IntoElement {
        let notices = automations::notices(self.runner.read(cx), cx);
        let mut parts = vec![
            self.scripts.clone().into_any_element(),
            self.machines.clone().into_any_element(),
        ];
        parts.extend(notices);
        parts.push(self.pickup.clone().into_any_element());
        parts.push(self.automations.clone().into_any_element());
        column(parts)
    }
}

/// The settings `state` shows, or what the pane shows in their place: no
/// Project picked, still reading, or the read refused.
fn loaded<'a>(state: &'a RepoSettings, cx: &App) -> Result<&'a RepoSettingsView, AnyElement> {
    if state.project().is_none() {
        return Err(empty(words::NO_PROJECT.get(), cx));
    }
    // A view of another Workspace, kept from before the pick, is not this one's.
    let view = state.view().filter(|view| {
        state
            .workspace()
            .is_none_or(|picked| view.workspace == Some(picked))
    });
    match (view, state.failure()) {
        (Some(view), _) => Ok(view),
        (None, Some(failure)) => Err(refused(failure, cx)),
        (None, None) => Err(empty(words::LOADING.get(), cx)),
    }
}

/// One quiet sentence where the rows would be.
fn empty(text: &'static str, cx: &App) -> AnyElement {
    div()
        .px_4()
        .py_3()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(cx.theme().input)
        .child(note(text, cx))
        .into_any_element()
}

/// An empty pane: its title, why it is empty, and the way out.
fn empty_with_action(
    title: &'static str,
    text: &'static str,
    action: AnyElement,
    cx: &App,
) -> AnyElement {
    v_flex()
        .gap_2()
        .px_4()
        .py_4()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(cx.theme().input)
        .child(
            div()
                .text_body()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title),
        )
        .child(note_with_code(text, cx))
        .child(action)
        .into_any_element()
}

/// What the daemon refused, over the rows.
fn refused(text: &str, cx: &App) -> AnyElement {
    alert(IconName::CircleX, cx.theme().danger, text.to_owned(), cx)
}

/// The line over a pane, on the cards' text column: which of `view`'s files its
/// values come from, or, with no file, where they come from instead, and the
/// file's state when it isn't plain. `branch` is the Workspace's it is read on.
fn source(view: &RepoSettingsView, branch: Option<&str>, cx: &App) -> AnyElement {
    let line = match view.file {
        RepoFile::Missing => note_with_code(words::NO_FILE.get(), cx),
        _ => note_with_code(&words::reading(branch), cx),
    };
    let file = match view.file {
        RepoFile::Parsed | RepoFile::Missing => None,
        RepoFile::Unparseable { line, column } => Some(unparseable(line, column, cx)),
    };
    v_flex()
        .px(gpui::px(ensemblr_ui::space::CARD))
        .gap_2()
        .child(line)
        .children(file)
        .into_any_element()
}

/// That the settings file doesn't parse at `line` and `column`.
fn unparseable(line: u32, column: u32, cx: &App) -> AnyElement {
    alert_of(
        IconName::TriangleAlert,
        cx.theme().warning,
        with_code(&words::unparseable(line, column), cx.theme().foreground, cx),
        cx,
    )
}

/// The refusal of the last write, if there was one, over the rows.
fn last_failure(state: &RepoSettings, cx: &App) -> Option<AnyElement> {
    state.failure().map(|failure| refused(failure, cx))
}

/// A layer's badge on its row.
const fn badge(provenance: Provenance) -> Option<Badge> {
    match provenance {
        Provenance::WorktreeInclude => Some(Badge::WorktreeInclude),
        Provenance::Committed => Some(Badge::SettingsToml),
        Provenance::Personal => Some(Badge::Personal),
        Provenance::UserRule | Provenance::UserDefault => Some(Badge::UserDefault),
        Provenance::BuiltIn => None,
    }
}

/// A row's state: its value's badge, and whether a change is on its way.
fn row_state(row: &KeyRow, pending: bool) -> RowState {
    RowState {
        // Beside the user's own field, a badge naming another layer would
        // read as that field's source: the line under it says what applies.
        badge: row
            .effective
            .as_ref()
            .filter(|_| !row.shadowed)
            .and_then(|effective| badge(effective.provenance)),
        off: None,
        problem: None,
        pending,
        elsewhere: false,
    }
}

/// The state of a row whose summary, under it, says where its value comes
/// from ([`below`]): no badge beside its control, so the row reads as one
/// value in effect rather than as fragments to put together.
fn summarised_state(pending: bool) -> RowState {
    RowState {
        pending,
        ..RowState::default()
    }
}

/// A key's summary: the value in effect and the place it comes from.
fn summary(row: &KeyRow) -> Option<String> {
    let effective = row.effective.as_ref()?;
    Some(words::in_effect(
        &words::shown(row.key, &effective.value),
        effective.provenance,
    ))
}

/// A layered key's control, `width` wide: what is in effect and where it
/// comes from, right over `field`, labelled `label` for what it writes, so a
/// value that doesn't win never reads as the one in use.
///
/// With nothing in effect the field stands alone, with nothing to override.
fn layered_control(
    row: &KeyRow,
    label: Msg,
    field: AnyElement,
    width: f32,
    cx: &App,
) -> AnyElement {
    let Some(summary) = summary(row) else {
        return field;
    };
    v_flex()
        .w(gpui::px(width))
        .max_w_full()
        .gap_1()
        .child(note_with_code(&summary, cx))
        .child(
            div()
                .pt_1()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(field)
        .into_any_element()
}

/// What a key's row says under it when several places set it: the
/// disclosure and, opened, every layer, the one in effect marked.
fn below(row: &KeyRow, open: bool, toggle: AnyElement, cx: &App) -> Option<AnyElement> {
    if row.layers.len() < 2 {
        return None;
    }
    let shown = |value: &serde_json::Value| words::shown(row.key, value);
    let winner = row.effective.as_ref().map(|effective| effective.provenance);
    let layers = open.then(|| {
        v_flex()
            .gap_1()
            .pl_3()
            .children(row.layers.iter().map(|layer| {
                let winning = Some(layer.provenance) == winner;
                note_with_code(
                    &words::layer_line(layer.provenance, &shown(&layer.value), winning),
                    cx,
                )
            }))
    });
    Some(
        v_flex()
            .items_start()
            .gap_1()
            .child(toggle)
            .children(layers)
            .into_any_element(),
    )
}

/// The text button that opens or closes a row's layers.
fn layers_button(id: impl Into<ElementId>, row: &KeyRow, open: bool) -> Button {
    Button::new(id)
        .ghost()
        .dense()
        .icon(if open {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .label(words::layers_toggle(row.layers.len(), open))
}

/// A key's row: `label` and `description` beside `control`, its badge,
/// and under it what `below` says.
fn key_row(
    label: &'static str,
    description: &'static str,
    control: AnyElement,
    state: &RowState,
    below: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    super::row::setting_row_over(label, Some(description.into()), control, state, below, cx)
}

/// The workspace picker: `targets`, `chosen` checked.
fn target_picker(
    id: &'static str,
    targets: &[Target],
    chosen: Option<WorkspaceId>,
    disabled: bool,
    choose: impl Fn(WorkspaceId, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let shown: SharedString = targets
        .iter()
        .find(|target| Some(target.id) == chosen)
        .map_or_else(
            || SharedString::from(words::CHOOSE_WORKSPACE),
            |target| target.name.clone().into(),
        );
    let picks = targets
        .iter()
        .map(|target| Pick {
            label: target.name.clone().into(),
            detail: words::on_branch_short(&target.branch).into(),
            checked: Some(target.id) == chosen,
        })
        .collect();
    // The chosen Workspace's whole branch, which the menu may cut.
    let branch = targets
        .iter()
        .find(|target| Some(target.id) == chosen)
        .map(|target| words::on_branch(&target.branch));
    let ids: Vec<WorkspaceId> = targets.iter().map(|target| target.id).collect();
    let picker = picker(id, shown, disabled, picks, move |index, window, cx| {
        if let Some(id) = ids.get(index) {
            choose(*id, window, cx);
        }
    });
    match branch {
        Some(branch) => div()
            .id(SharedString::from(format!("{id}-branch")))
            .tip(branch)
            .child(picker)
            .into_any_element(),
        None => picker.into_any_element(),
    }
}

/// The Project's live Workspaces, from the app's summaries.
fn live_targets(state: &RepoSettings, cx: &App) -> Vec<Target> {
    state.project().map_or_else(Vec::new, |project| {
        targets(state.app().read(cx).store().workspaces(), project)
    })
}

/// A Workspace's branch, from the app's summaries.
fn workspace_branch(
    state: &RepoSettings,
    workspace: Option<WorkspaceId>,
    cx: &App,
) -> Option<String> {
    let workspace = workspace?;
    state
        .app()
        .read(cx)
        .store()
        .workspace(workspace)
        .map(|summary| summary.branch.as_str().to_owned())
}

/// `input` as a row's control `width` wide, no wider than the row
/// (Concierge's Account pane).
fn field(input: impl gpui::IntoElement, width: f32) -> AnyElement {
    div()
        .w(gpui::px(width))
        .max_w_full()
        .child(input)
        .into_any_element()
}

/// A pane's column: its sections one over another.
fn column(sections: Vec<AnyElement>) -> AnyElement {
    v_flex().gap_6().children(sections).into_any_element()
}

/// A button sat on the left of its row, at its own width.
fn on_left(button: impl gpui::IntoElement) -> AnyElement {
    h_flex().child(button).into_any_element()
}

/// The tri-state picker of a switch the user may leave to the layers
/// below: follow them, on or off. `chosen` is the user's own value.
fn switch_picker(
    id: &'static str,
    fallback: Option<bool>,
    chosen: Option<bool>,
    committed: bool,
    disabled: bool,
    choose: impl Fn(Option<bool>, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let (follow, follow_line) = words::follow(fallback);
    let word = |on| {
        if committed {
            words::committed_switch(on)
        } else {
            words::switch(on)
        }
    };
    let (on, on_line) = word(true);
    let (off, off_line) = word(false);
    let shown: SharedString = match chosen {
        None => follow.clone().into(),
        Some(true) => on.into(),
        Some(false) => off.into(),
    };
    let picks = vec![
        Pick {
            label: follow.into(),
            detail: follow_line.into(),
            checked: chosen.is_none(),
        },
        Pick {
            label: on.into(),
            detail: on_line.into(),
            checked: chosen == Some(true),
        },
        Pick {
            label: off.into(),
            detail: off_line.into(),
            checked: chosen == Some(false),
        },
    ];
    picker(id, shown, disabled, picks, move |index, window, cx| {
        let value = match index {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        choose(value, window, cx);
    })
    .into_any_element()
}

/// Notifies `cx`'s view whenever `state` changes.
fn follow<V: 'static>(state: &Entity<RepoSettings>, cx: &mut Context<'_, V>) -> gpui::Subscription {
    cx.observe(state, |_, _, cx| cx.notify())
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::{LayerValue, RepoKey};
    use ensemblr_core::layers::Provenance;
    use serde_json::json;

    use super::summary;
    use crate::model::settings::repo::KeyRow;
    use crate::strings::repo_settings as words;

    fn layer(provenance: Provenance, value: &str) -> LayerValue {
        LayerValue {
            provenance,
            value: json!(value),
        }
    }

    fn branch_from(layers: Vec<LayerValue>) -> KeyRow {
        KeyRow {
            key: RepoKey::BranchFrom,
            effective: layers.first().cloned(),
            personal: None,
            shadowed: false,
            fallback: None,
            layers,
        }
    }

    #[test]
    fn a_key_set_in_several_places_leads_with_its_value_and_source() {
        let row = branch_from(vec![
            layer(Provenance::Committed, "master"),
            layer(Provenance::Personal, "develop"),
        ]);

        assert_eq!(
            summary(&row).as_deref(),
            Some("In effect: `master` · settings.toml")
        );
        assert_eq!(
            words::layer_line(Provenance::Committed, "`master`", true),
            "settings.toml: `master`, in effect"
        );
    }

    #[test]
    fn a_winning_override_and_the_default_name_themselves() {
        let yours = branch_from(vec![layer(Provenance::Personal, "upstream")]);
        let default = branch_from(vec![layer(Provenance::BuiltIn, "main")]);

        assert_eq!(
            summary(&yours).as_deref(),
            Some("In effect: `upstream` · your override")
        );
        assert_eq!(
            summary(&default).as_deref(),
            Some("In effect: `main` · default")
        );
    }
}
