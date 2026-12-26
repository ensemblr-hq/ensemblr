//! Repository → Actions: the six `[prompts]`, each the shared text
//! read-only and the user's own over it (phase 15 §1.10, Builder A; Q8:
//! the user's own text wins, for them only, and clearing it falls back to
//! the shared one). A field saves when it loses the keyboard; Enter adds a
//! line.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;

use ensemblr_client::settings::{RepoKey, RepoSettingsView};
use ensemblr_core::layers::prompts::PromptKey;
use ensemblr_core::layers::{PersonalSetting, Provenance};
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::settings_parts::{group, note, section};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, v_flex};

use super::{column, follow, key_row, last_failure, loaded, row_state, source, workspace_branch};
use crate::model::settings::repo::{KeyRow, row, text_value};
use crate::state::repo_settings::RepoSettings;
use crate::strings::repo_settings as words;
use crate::ui::settings::row::{Badge, RowState};
use crate::ui::setup::{PillTone, pill as status_pill};

/// How many lines a prompt's field shows at least, and grows to.
const ROWS: (usize, usize) = (3, 10);

/// The saved text a pane last put in each of its fields. A write the daemon
/// refused leaves the saved text as it was, so it mustn't replace what was
/// typed: only a saved text that changed does.
#[derive(Debug)]
pub(super) struct Given<K>(BTreeMap<K, String>);

impl<K> Default for Given<K> {
    /// Nothing given yet.
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<K: Ord> Given<K> {
    /// Whether the saved text `saved` differs from what the field at `key`
    /// was last given, recording it as given.
    pub(super) fn changed(&mut self, key: K, saved: &str) -> bool {
        if self.0.get(&key).is_some_and(|given| given == saved) {
            return false;
        }
        self.0.insert(key, saved.to_owned());
        true
    }

    /// Forgets what was given, for fields that now show another file.
    pub(super) fn clear(&mut self) {
        self.0.clear();
    }
}

/// The pane.
pub(in super::super) struct ActionsPane {
    state: Entity<RepoSettings>,
    fields: BTreeMap<PromptKey, Entity<TextareaState>>,
    given: Given<PromptKey>,
    _subscriptions: Vec<Subscription>,
}

impl ActionsPane {
    /// The pane over `state`, a field per prompt in `window`.
    pub(in super::super) fn new(
        state: Entity<RepoSettings>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let mut subscriptions = vec![
            follow(&state, cx),
            cx.observe_in(&state, window, |this, _, window, cx| this.sync(window, cx)),
        ];
        let mut fields = BTreeMap::new();
        for key in PromptKey::ALL {
            let field = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .placeholder_following(window, cx, || words::YOURS_PLACEHOLDER)
                    .auto_grow(ROWS.0, ROWS.1)
            });
            subscriptions.push(cx.subscribe_in(
                &field,
                window,
                move |this, _, event: &InputEvent, _, cx| {
                    if matches!(event, InputEvent::Blur) {
                        this.commit(key, cx);
                    }
                },
            ));
            fields.insert(key, field);
        }
        let mut pane = Self {
            state,
            fields,
            given: Given::default(),
            _subscriptions: subscriptions,
        };
        pane.sync(window, cx);
        pane
    }

    /// Puts the user's own texts in the fields the user isn't typing in,
    /// those saved since the last time.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(view) = self.state.read(cx).view().cloned() else {
            return;
        };
        for (key, field) in &self.fields {
            let yours = row(&view, RepoKey::Prompt(*key)).personal_text();
            let typing = field.read(cx).focus_handle(cx).is_focused(window);
            if !typing
                && self.given.changed(*key, &yours)
                && field.read(cx).value() != yours.as_str()
            {
                field.update(cx, |field, cx| field.set_value(yours, window, cx));
            }
        }
    }

    /// Keeps `key`'s field as the user's own text, unless it is kept
    /// already; a blank one clears it.
    fn commit(&self, key: PromptKey, cx: &mut Context<'_, Self>) {
        let Some(field) = self.fields.get(&key) else {
            return;
        };
        let text = text_value(&field.read(cx).value());
        let kept = self
            .state
            .read(cx)
            .view()
            .map(|view| text_value(&row(view, RepoKey::Prompt(key)).personal_text()));
        if kept.as_ref() == Some(&text) {
            return;
        }
        let setting = match key {
            PromptKey::CodeReview => PersonalSetting::PromptCodeReview(text),
            PromptKey::CreatePr => PersonalSetting::PromptCreatePr(text),
            PromptKey::FixErrors => PersonalSetting::PromptFixErrors(text),
            PromptKey::ResolveConflicts => PersonalSetting::PromptResolveConflicts(text),
            PromptKey::BranchRename => PersonalSetting::PromptBranchRename(text),
            PromptKey::General => PersonalSetting::PromptGeneral(text),
        };
        self.state
            .update(cx, |state, cx| state.set_personal(setting, cx));
    }

    fn prompt(
        &self,
        view: &RepoSettingsView,
        key: PromptKey,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let pending = self.state.read(cx).pending();
        let shown = row(view, RepoKey::Prompt(key));
        let (label, description) = words::prompt(key);
        let field = self.fields.get(&key).map(|field| {
            v_flex()
                .gap_1()
                .child(note(words::YOURS_LABEL, cx))
                .child(Textarea::new(field))
                .into_any_element()
        });
        let below = v_flex()
            .gap_2()
            .child(shared(&shown, cx))
            .children(field)
            .children(
                (shown.personal.is_some() && shown.fallback.is_some())
                    .then(|| note(words::YOURS_WINS, cx)),
            )
            .into_any_element();
        // The chip names whose text applies, in this pane's words.
        let state = row_state(&shown, pending);
        let chip = state.badge.map(|badge| {
            let words = match badge {
                Badge::Personal => words::YOURS_LABEL.get(),
                Badge::SettingsToml => words::FROM_SETTINGS_TOML.get(),
                other => crate::strings::settings_rows::badge(other),
            };
            status_pill(PillTone::Neutral, words, cx)
        });
        key_row(
            label,
            description,
            div().children(chip).into_any_element(),
            &RowState {
                badge: None,
                ..state
            },
            Some(below),
            cx,
        )
    }
}

/// The shared text a prompt falls back to: the committed one, else a
/// config.json one, read-only.
fn shared(shown: &KeyRow, cx: &gpui::App) -> AnyElement {
    let Some(layer) = shown.fallback.as_ref() else {
        return note(words::NO_SHARED, cx).into_any_element();
    };
    let heading = if layer.provenance == Provenance::Committed {
        words::SHARED.get().to_owned()
    } else {
        words::shared_from(layer.provenance)
    };
    v_flex()
        .gap_1()
        .child(note(heading, cx))
        .child(
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(cx.theme().muted)
                .text_body()
                .text_color(cx.theme().foreground)
                .child(layer.value.as_str().unwrap_or_default().to_owned()),
        )
        .into_any_element()
}

impl Render for ActionsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = match loaded(state, cx) {
            Ok(view) => view.clone(),
            Err(empty) => return column(vec![empty]),
        };
        let workspace = workspace_branch(state, view.workspace, cx);
        let mut sections = vec![source(&view, workspace.as_deref(), cx)];
        sections.extend(last_failure(state, cx));
        let rows = PromptKey::ALL
            .into_iter()
            .map(|key| self.prompt(&view, key, cx))
            .collect();
        sections.push(
            section(
                words::PROMPTS.get(),
                Some(words::ACTIONS_LINE.get()),
                group(rows, cx),
                cx,
            )
            .into_any_element(),
        );
        column(sections)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::layers::prompts::PromptKey;
    use gpui::{AppContext as _, TestAppContext};

    use super::super::scripts::tests::{focus, on_settings, refusing_writes};
    use super::ActionsPane;
    use crate::model::settings::Pane;
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::wait_until;
    use crate::state::repo_settings::RepoSettings;

    #[gpui::test]
    fn a_refused_write_keeps_what_was_typed(cx: &mut TestAppContext) {
        let fake = refusing_writes();
        let (app, _runtime) = on_settings(&fake, 1, Pane::RepoActions, cx);
        let state = cx.new(|cx| RepoSettings::new(app, Some(project_id(1)), cx));
        let (pane, cx) = cx.add_window_view(|window, cx| ActionsPane::new(state, window, cx));
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                let state = pane.state.read(cx);
                state.view().is_some() && !state.pending()
            })
        });
        let (prompt, other) = pane.read_with(cx, |pane, _| {
            (
                pane.fields[&PromptKey::CodeReview].clone(),
                pane.fields[&PromptKey::CreatePr].clone(),
            )
        });

        focus(&prompt, cx);
        cx.simulate_input("be strict");
        focus(&other, cx);
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                let state = pane.state.read(cx);
                !state.pending() && state.failure().is_some()
            })
        });
        cx.run_until_parked();

        prompt.read_with(cx, |prompt, _| assert_eq!(prompt.value(), "be strict"));
    }
}
