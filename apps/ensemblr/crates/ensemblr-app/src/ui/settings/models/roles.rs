//! Delegation (Models → Delegation): the form's rows, then Roles, one row
//! per advisory role with its models as chips, each with a remove button,
//! and a picker that adds one more from the models the Harnesses list,
//! hidden ones left out. Every change writes the whole
//! `app.models.roleAssignments` array (`model::settings::roles`).

use std::collections::BTreeSet;

use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::grouped_picker;
use ensemblr_ui::settings_parts::{group, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};
use serde_json::Value;

use super::super::row::form::problem_note;
use super::super::row::{RowState, heading, setting_row_over};
use super::{ModelsPane, display_name};
use crate::model::settings::Pane;
use crate::model::settings::panes::{GroupId, settings_of};
use crate::model::settings::roles::{self, Assigned, Role};
use crate::state::config::ConfigModel;
use crate::strings::settings_rows as rows;
use crate::strings::settings_rows::models::LOADING;
use crate::strings::settings_rows::roles as words;
use crate::ui::model_picks::{Offer, mark, model_picks};

/// The setting the roles write.
const ID: SettingId = SettingId::RoleAssignments;

impl ModelsPane {
    /// The Delegation section: its settings as the form draws them, then
    /// Roles.
    pub(super) fn delegation(&self, window: &Window, cx: &App) -> AnyElement {
        let id = GroupId::Delegation;
        let settings = settings_of(Pane::Models, id);
        let body = v_flex()
            .gap_4()
            .child(self.form.body(settings, Vec::new(), window, cx))
            .child(self.roles(cx));
        section(rows::group(id), rows::group_line(id), body, cx).into_any_element()
    }

    /// Roles: its heading, a row per role in a box, and what went wrong
    /// with the last change.
    fn roles(&self, cx: &App) -> AnyElement {
        let Some(row) = self.form.row(ID, cx) else {
            return div().into_any_element();
        };
        let state = self.form.state(&row, cx);
        let config = self.config().read(cx);
        let loaded = config.catalogue().is_some();
        let catalogue = config.catalogue().cloned().unwrap_or_default();
        let hidden = self.hidden(cx);
        // Each role's row says only why it's off; the badge, the spinner and
        // the problem are Roles' own, on its heading and under its box.
        let each = RowState {
            off: state.off,
            ..RowState::default()
        };
        let lines = Role::ALL
            .into_iter()
            .map(|role| {
                let assigned = roles::assigned(&row.value, role);
                let add = self.add(role, &assigned, &catalogue, &hidden, loaded, &each);
                let chips = (!assigned.is_empty()).then(|| {
                    h_flex()
                        .flex_wrap()
                        .gap_1()
                        .children(
                            assigned
                                .iter()
                                .map(|model| self.chip(role, model, &catalogue, &each, cx)),
                        )
                        .into_any_element()
                });
                setting_row_over(
                    words::name(role),
                    Some(words::line(role).into()),
                    add,
                    &each,
                    chips,
                    cx,
                )
            })
            .collect();
        let head = heading(rows::label(ID), rows::description(ID), false, &state, cx);
        v_flex()
            .gap_2()
            .child(head)
            .child(group(lines, cx))
            .when_some(state.problem, |block, problem| {
                block.child(problem_note(problem, cx))
            })
            .into_any_element()
    }

    /// The picker that gives `role` one more model: the listed ones its
    /// Harness has a runtime for, not hidden, not `assigned` already.
    fn add(
        &self,
        role: Role,
        assigned: &[Assigned],
        catalogue: &Catalogue,
        hidden: &BTreeSet<String>,
        loaded: bool,
        state: &RowState,
    ) -> AnyElement {
        let listed = |entry: &ModelEntry| {
            roles::runtime(entry.harness).is_some_and(|runtime| {
                !hidden.contains(&entry.id)
                    && !assigned
                        .iter()
                        .any(|model| model.model == entry.id && model.runtime == runtime)
            })
        };
        let picks = model_picks(
            catalogue,
            &Offer {
                current: None,
                none: None,
                listed: &listed,
                held: &|_| None,
            },
        );
        // By the picker's index: the runtime and the model it adds.
        let models: Vec<Option<(&'static str, String)>> = picks
            .models
            .iter()
            .map(|entry| {
                let entry = entry.as_ref()?;
                Some((roles::runtime(entry.harness)?, entry.id.clone()))
            })
            .collect();
        let empty = models.is_empty();
        let config = self.config().clone();
        let picker = grouped_picker(
            SharedString::from(format!("role-add-{}", role.word())),
            words::ADD,
            state.off.is_some() || empty,
            picks.groups,
            move |index, _, cx| {
                if let Some(Some((runtime, model))) = models.get(index) {
                    let (runtime, model) = (*runtime, model.clone());
                    write(&config, cx, move |current| {
                        roles::with_role(current, runtime, &model, role)
                    });
                }
            },
        );
        if !empty {
            return picker.into_any_element();
        }
        // Nothing to add: the picker says why when the pointer rests on it.
        div()
            .id(SharedString::from(format!("role-add-why-{}", role.word())))
            .child(picker)
            .tip(if loaded { words::ALL_ADDED } else { LOADING })
            .into_any_element()
    }

    /// One of `role`'s models: its Harness's mark, its name, and the button
    /// that takes it off the role. A model the Harnesses no longer list
    /// keeps its chip, by id, until it is taken off.
    fn chip(
        &self,
        role: Role,
        model: &Assigned,
        catalogue: &Catalogue,
        state: &RowState,
        cx: &App,
    ) -> AnyElement {
        let name = display_name(catalogue, &model.model);
        let config = self.config().clone();
        let (runtime, id) = (model.runtime.clone(), model.model.clone());
        let remove = Button::new(ElementId::Name(
            format!("role-remove-{}-{runtime}-{id}", role.word()).into(),
        ))
        .ghost()
        .dense()
        .icon(IconName::Close)
        .tip(words::remove(&name))
        .disabled(state.off.is_some())
        .on_click(move |_, _, cx| {
            let (runtime, id) = (runtime.clone(), id.clone());
            write(&config, cx, move |current| {
                roles::without_role(current, &runtime, &id, role)
            });
        });
        h_flex()
            .flex_none()
            .gap_1()
            .pl_2()
            .rounded(cx.theme().radius * 0.5)
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().secondary)
            .text_small()
            .text_color(cx.theme().secondary_foreground)
            .children(
                roles::harness(&model.runtime).map(|harness| mark(harness).icon().size(px(12.))),
            )
            .child(name)
            .child(remove)
            .into_any_element()
    }
}

/// Writes the roles `edit` makes of the array as it is now, the change on
/// its way included.
fn write(config: &Entity<ConfigModel>, cx: &mut App, edit: impl FnOnce(&Value) -> Value) {
    config.update(cx, |config, cx| {
        let current = config.value(ID).unwrap_or(Value::Null);
        config.set(ID, Some(edit(&current)), cx);
    });
}
