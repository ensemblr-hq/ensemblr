//! Repository → Git: the branch, prefix, remote, archive, merge and push
//! keys and the files to copy, Personal over the user's defaults and under
//! the committed file (phase 15 §1.10, Builder A). A field saves on Enter
//! or when it loses the keyboard; a switch the user may leave to the
//! layers below is a picker of three; Branch from is a picker of the
//! Project's branches under the default, which leaves it to those layers.

use std::collections::{BTreeMap, BTreeSet};

use ensemblr_client::settings::{RepoKey, RepoSettingsView};
use ensemblr_core::layers::PersonalSetting;
use ensemblr_lang::Msg;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{group, section};
use gpui::{
    AnyElement, AppContext as _, Context, ElementId, Entity, Focusable as _, IntoElement, Render,
    SharedString, Subscription, Window,
};
use gpui::{ParentElement as _, Styled as _};
use gpui_component::input::{Input, InputEvent, InputState};

use super::actions::Drafts;
use super::{
    below, column, follow, key_row, last_failure, layered_control, layers_button, loaded, source,
    summarised_state, switch_picker, workspace_branch,
};
use crate::model::branch_picker;
use crate::model::settings::forge_row::{self, ForgeRow};
use crate::model::settings::repo::{KeyRow, patterns, row, text_value};
use crate::state::repo_settings::RepoSettings;
use crate::strings::repo_settings as words;

/// The keys a text field edits.
const TEXT_KEYS: [RepoKey; 3] = [
    RepoKey::BranchPrefix,
    RepoKey::RemoteOrigin,
    RepoKey::FilesToCopy,
];

/// The pane's sections, each with its keys.
const SECTIONS: [(Msg, &[RepoKey]); 4] = [
    (
        words::BRANCHES,
        &[
            RepoKey::BranchFrom,
            RepoKey::BranchPrefix,
            RepoKey::RemoteOrigin,
        ],
    ),
    (
        words::ARCHIVE_AND_MERGE,
        &[
            RepoKey::DeleteLocalBranchOnArchive,
            RepoKey::ArchiveAfterMerge,
            RepoKey::UpdateBaseAfterMerge,
        ],
    ),
    (
        words::UPSTREAM,
        &[RepoKey::SetUpstreamOnPush, RepoKey::ShowUpstreamIssues],
    ),
    (words::NEW_WORKSPACES, &[RepoKey::FilesToCopy]),
];

/// Whether `typed`, in `key`'s field, says what `saved` does: the same
/// patterns for the files to copy, the same text trimmed otherwise.
fn says(key: RepoKey, typed: &str, saved: &str) -> bool {
    if key == RepoKey::FilesToCopy {
        patterns(typed) == patterns(saved)
    } else {
        text_value(typed) == text_value(saved)
    }
}

/// The pane.
pub(in super::super) struct GitPane {
    state: Entity<RepoSettings>,
    fields: BTreeMap<RepoKey, Entity<InputState>>,
    drafts: Drafts<RepoKey>,
    /// The rows whose layers are open.
    open: BTreeSet<RepoKey>,
    _subscriptions: Vec<Subscription>,
}

impl GitPane {
    /// The pane over `state`, a text field per text key in `window`.
    pub(in super::super) fn new(
        state: Entity<RepoSettings>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut subscriptions = vec![follow(&state, cx)];
        subscriptions.push(cx.observe_in(&state, window, |this, _, window, cx| {
            this.sync(window, cx);
        }));
        subscriptions.push(ensemblr_ui::language::observe_in(window, cx, Self::sync));
        let mut fields = BTreeMap::new();
        for key in TEXT_KEYS {
            let field = cx.new(|cx| InputState::new(window, cx));
            subscriptions.push(cx.subscribe_in(
                &field,
                window,
                move |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => this.drafts.typed(key),
                    InputEvent::PressEnter { .. } | InputEvent::Blur => this.commit(key, cx),
                    InputEvent::Focus => {}
                },
            ));
            fields.insert(key, field);
        }
        let mut pane = Self {
            state,
            fields,
            drafts: Drafts::default(),
            open: BTreeSet::new(),
            _subscriptions: subscriptions,
        };
        pane.sync(window, cx);
        pane
    }

    /// Puts the user's own saved values in the fields of `window` that hold
    /// no unsaved edit and that the user isn't typing in, and what each falls
    /// back to as its empty text.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(view) = self.state.read(cx).view().cloned() else {
            return;
        };
        let pending = self.state.read(cx).pending();
        for (key, field) in &self.fields {
            let shown = row(&view, *key);
            let fallback = shown
                .fallback
                .as_ref()
                .map(|layer| words::value(*key, &layer.value));
            let typing = field.read(cx).focus_handle(cx).is_focused(window);
            let saved = shown.personal_text();
            let landed = !pending && says(*key, &field.read(cx).value(), &saved);
            let fill = !self.drafts.unsaved(key, landed) && !typing;
            field.update(cx, |field, cx| {
                field.set_placeholder(words::falls_back_to(fallback.as_deref()), window, cx);
                if fill && field.value() != saved.as_str() {
                    field.set_value(saved, window, cx);
                }
            });
        }
    }

    /// Keeps what was typed in `key`'s field as the user's own value, unless
    /// it is what's kept already.
    fn commit(&mut self, key: RepoKey, cx: &mut Context<'_, Self>) {
        let Some(field) = self.fields.get(&key) else {
            return;
        };
        let text = field.read(cx).value().to_string();
        let state = self.state.read(cx);
        let kept = state.view().map(|view| row(view, key).personal_text());
        let landed = !state.pending() && kept.is_some_and(|kept| says(key, &text, &kept));
        if !self.drafts.unsaved(&key, landed) {
            return;
        }
        let setting = match key {
            RepoKey::BranchPrefix => PersonalSetting::BranchPrefix(text_value(&text)),
            RepoKey::RemoteOrigin => PersonalSetting::RemoteOrigin(text_value(&text)),
            _ => PersonalSetting::FileIncludeGlobs(patterns(&text)),
        };
        self.state
            .update(cx, |state, cx| state.set_personal(setting, cx));
    }

    /// The forge row: what is in effect and from where, over the picker of
    /// the user's own choice.
    fn forge_row(&self, row: ForgeRow, cx: &Context<'_, Self>) -> AnyElement {
        let pending = self.state.read(cx).pending();
        let (effective, provenance) = row.effective();
        let summary = words::in_effect(words::forge_choice(effective).0, provenance);
        let picks: Vec<Pick> = forge_row::CHOICES
            .iter()
            .map(|choice| {
                let (label, line) = words::forge_choice(*choice);
                Pick {
                    label: label.into(),
                    detail: line.into(),
                    checked: row.personal.unwrap_or_default() == *choice,
                }
            })
            .collect();
        let shown = words::forge_choice(row.personal.unwrap_or_default()).0;
        let state = self.state.clone();
        let control = picker(
            "git-forge",
            SharedString::from(shown),
            pending,
            picks,
            move |index, _, cx| {
                let Some(choice) = forge_row::CHOICES.get(index).copied() else {
                    return;
                };
                let kept = (choice != ensemblr_core::forge::ForgeSetting::Auto).then_some(choice);
                state.update(cx, |state, cx| {
                    state.set_personal(PersonalSetting::Forge(kept), cx);
                });
            },
        )
        .into_any_element();
        let (label, description) = words::forge_row();
        let control = gpui_component::v_flex()
            .gap_1()
            .child(ensemblr_ui::settings_parts::note_with_code(&summary, cx))
            .child(control)
            .into_any_element();
        key_row(
            label,
            description,
            control,
            &summarised_state(pending),
            None,
            cx,
        )
    }

    /// The control of `key`'s row.
    fn control(&self, shown: &KeyRow, pending: bool, cx: &Context<'_, Self>) -> AnyElement {
        if shown.key == RepoKey::BranchFrom {
            return self.branch_from(shown, pending, cx);
        }
        if let Some(field) = self.fields.get(&shown.key) {
            // Each field writes its own key, so another's write in flight
            // never holds it: Tab from a field it just saved into the next
            // one keeps every keystroke.
            return super::field(Input::new(field).dense(), FIELD_WIDTH);
        }
        let state = self.state.clone();
        let key = shown.key;
        switch_picker(
            switch_id(key),
            shown.fallback_flag(),
            shown.personal.as_ref().and_then(serde_json::Value::as_bool),
            false,
            pending,
            move |chosen, _, cx| {
                let setting = switch_setting(key, chosen);
                state.update(cx, |state, cx| state.set_personal(setting, cx));
            },
        )
    }

    /// Branch from's picker: the default first, which leaves it to the
    /// layers below and names what they give, then the Project's branches,
    /// the user's own one checked.
    fn branch_from(&self, shown: &KeyRow, pending: bool, cx: &Context<'_, Self>) -> AnyElement {
        let chosen = shown
            .personal
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .filter(|chosen| !chosen.is_empty())
            .map(str::to_owned);
        let fallback = shown
            .fallback
            .as_ref()
            .map(|layer| words::value(RepoKey::BranchFrom, &layer.value));
        let names =
            branch_picker::branch_from_names(self.state.read(cx).branches(), chosen.as_deref());
        let (default, default_line) = words::branch_from_default(fallback.as_deref());
        let picks = std::iter::once(Pick {
            label: default.clone().into(),
            detail: default_line.into(),
            checked: chosen.is_none(),
        })
        .chain(names.iter().map(|name| Pick {
            label: name.clone().into(),
            detail: SharedString::default(),
            checked: chosen.as_deref() == Some(name.as_str()),
        }))
        .collect();
        let label: SharedString = chosen.unwrap_or(default).into();
        let state = self.state.clone();
        picker(
            "git-branch-from",
            label,
            pending,
            picks,
            move |index, _, cx| {
                // The first item is the default: no value of the user's own.
                let branch = index.checked_sub(1).and_then(|at| names.get(at).cloned());
                let setting = PersonalSetting::BranchFrom(branch);
                state.update(cx, |state, cx| state.set_personal(setting, cx));
            },
        )
        .into_any_element()
    }

    fn key(&self, view: &RepoSettingsView, key: RepoKey, cx: &Context<'_, Self>) -> AnyElement {
        let pending = self.state.read(cx).pending();
        let shown = row(view, key);
        let open = self.open.contains(&key);
        let toggle = layers_button(
            ElementId::Name(format!("git-layers-{key:?}").into()),
            &shown,
            open,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.open.remove(&key) {
                this.open.insert(key);
            }
            cx.notify();
        }))
        .into_any_element();
        let (label, description) = words::git_key(key);
        key_row(
            label,
            description,
            layered_control(
                &shown,
                words::YOUR_OVERRIDE,
                self.control(&shown, pending, cx),
                FIELD_WIDTH,
                cx,
            ),
            &summarised_state(pending),
            below(&shown, open, toggle, cx),
            cx,
        )
    }
}

/// How wide a text field is: as wide as the pickers under it.
const FIELD_WIDTH: f32 = ensemblr_ui::settings_parts::CONTROL_WIDTH;

/// A switch picker's element id.
const fn switch_id(key: RepoKey) -> &'static str {
    match key {
        RepoKey::DeleteLocalBranchOnArchive => "git-delete-on-archive",
        RepoKey::ArchiveAfterMerge => "git-archive-after-merge",
        RepoKey::UpdateBaseAfterMerge => "git-update-base",
        RepoKey::SetUpstreamOnPush => "git-set-upstream",
        _ => "git-upstream-issues",
    }
}

/// The personal setting a switch picker writes.
const fn switch_setting(key: RepoKey, chosen: Option<bool>) -> PersonalSetting {
    match key {
        RepoKey::DeleteLocalBranchOnArchive => PersonalSetting::DeleteLocalBranchOnArchive(chosen),
        RepoKey::ArchiveAfterMerge => PersonalSetting::ArchiveAfterMerge(chosen),
        RepoKey::UpdateBaseAfterMerge => PersonalSetting::UpdateBaseAfterMerge(chosen),
        RepoKey::SetUpstreamOnPush => PersonalSetting::SetUpstreamOnPush(chosen),
        _ => PersonalSetting::ShowUpstreamIssues(chosen),
    }
}

impl Render for GitPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = match loaded(state, cx) {
            Ok(view) => view.clone(),
            Err(empty) => return column(vec![empty]),
        };
        let workspace = workspace_branch(state, view.workspace, cx);
        let mut sections = vec![source(&view, workspace.as_deref(), cx)];
        sections.extend(last_failure(state, cx));
        sections.extend(SECTIONS.iter().map(|(title, keys)| {
            let rows = keys.iter().map(|key| self.key(&view, *key, cx)).collect();
            section(title.get(), None, group(rows, cx), cx).into_any_element()
        }));
        let rows = vec![self.forge_row(ForgeRow::of_view(&view), cx)];
        sections.push(section(words::FORGE.get(), None, group(rows, cx), cx).into_any_element());
        column(sections)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::RepoKey;
    use gpui::{AppContext as _, TestAppContext};

    use super::super::actions::harness::{focus, on_settings, settings_daemon};
    use super::GitPane;
    use crate::model::settings::Pane;
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::wait_until;
    use crate::state::repo_settings::RepoSettings;

    #[gpui::test]
    fn a_refused_write_keeps_what_was_typed(cx: &mut TestAppContext) {
        let fake = settings_daemon(false);
        let (app, _runtime) = on_settings(&fake, Pane::RepoGit, 1, cx);
        let state = cx.new(|cx| RepoSettings::new(app, Some(project_id(1)), cx));
        let (pane, cx) = cx.add_window_view(|window, cx| GitPane::new(state, window, cx));
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                let state = pane.state.read(cx);
                state.view().is_some() && !state.pending()
            })
        });
        let (prefix, other) = pane.read_with(cx, |pane, _| {
            (
                pane.fields[&RepoKey::BranchPrefix].clone(),
                pane.fields[&RepoKey::RemoteOrigin].clone(),
            )
        });

        focus(&prefix, cx);
        cx.simulate_input("ada/");
        focus(&other, cx);
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                let state = pane.state.read(cx);
                !state.pending() && state.failure().is_some()
            })
        });
        cx.run_until_parked();

        prefix.read_with(cx, |prefix, _| assert_eq!(prefix.value(), "ada/"));
    }
}
