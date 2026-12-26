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

/// The app and daemon the Repository panes' write tests run on.
#[cfg(test)]
pub(super) mod harness {
    use std::sync::Mutex;

    use ensemblr_client::settings::{RepoFile, RepoSettingsView};
    use ensemblr_core::paths::Places;
    use ensemblr_core::settings::Scripts;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use serde_json::{Value, json};

    use crate::model::View;
    use crate::model::settings::{Pane, Route};
    use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

    /// `value` as it goes on the wire.
    fn to_json<T: serde::Serialize>(value: T) -> Value {
        serde_json::to_value(value).expect("it serialises")
    }

    /// A daemon with Workspace 1 of Project 1, whose settings file starts
    /// empty. Unless `writable`, it refuses every write of that file or of
    /// the user's own settings.
    pub(in super::super) fn settings_daemon(writable: bool) -> FakeDaemon {
        let file = Mutex::new(Scripts::default());
        FakeDaemon::start(move |request| {
            let mut file = file.lock().expect("no test thread panicked holding it");
            match request["type"].as_str() {
                Some("subscribe_workspaces") => subscribed(
                    &json!([to_json(project(1, "concierge"))]),
                    &json!([to_json(workspace(1, 1, "scripts"))]),
                ),
                Some("read_repo_settings") => json!({"ok": {
                    "type": "repo_settings",
                    "view": to_json(RepoSettingsView {
                        project: project_id(1),
                        workspace: Some(workspace_id(1)),
                        path: "/code/api/.ensemblr/settings.toml".into(),
                        file: RepoFile::Parsed,
                        keys: Vec::new(),
                        scripts: file.clone(),
                        infisical: None,
                        diagnostics: Vec::new(),
                        stranded: false,
                    }),
                }}),
                Some("write_scripts") if writable => {
                    *file = serde_json::from_value(request["scripts"].clone()).expect("scripts");
                    json!({"ok": {
                        "type": "workspace",
                        "summary": to_json(workspace(1, 1, "scripts")),
                        "notices": [],
                    }})
                }
                Some("write_scripts" | "set_personal_setting") => {
                    json!({"err": {"code": "unsupported"}})
                }
                _ => done(),
            }
        })
    }

    /// An app on `fake`, on Settings' `pane` for Project 1, once the Project
    /// is known, with the runtime its client runs on.
    pub(in super::super) fn on_settings(
        fake: &FakeDaemon,
        pane: Pane,
        cx: &mut TestAppContext,
    ) -> (Entity<AppState>, tokio::runtime::Runtime) {
        FakeDaemon::allow(cx);
        let dir = std::env::temp_dir().join("ensemblr-app-test-repo-writes");
        let places = Places {
            root: dir.join("root"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            socket: fake.socket().to_path_buf(),
        };
        let runtime = runtime::start().expect("the runtime starts");
        let io = Io::new(runtime.handle().clone());
        let app = cx.new(|cx| AppState::connect(&io, places, cx));
        wait_until(cx, |cx| {
            app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
        });
        cx.update(ensemblr_ui::theme::init);
        let route = Route {
            pane,
            project: Some(project_id(1)),
        };
        app.update(cx, |app, cx| app.show(View::Settings(route), cx));
        (app, runtime)
    }

    /// Focuses `field`, which leaves whichever had the focus: an active
    /// window tells the fields as it draws.
    pub(in super::super) fn focus<T: gpui::Focusable>(
        field: &Entity<T>,
        cx: &mut VisualTestContext,
    ) {
        cx.update(|window, cx| {
            window.activate_window();
            field.read(cx).focus_handle(cx).focus(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::layers::prompts::PromptKey;
    use gpui::{AppContext as _, TestAppContext};

    use super::ActionsPane;
    use super::harness::{focus, on_settings, settings_daemon};
    use crate::model::settings::Pane;
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::wait_until;
    use crate::state::repo_settings::RepoSettings;

    #[gpui::test]
    fn a_refused_write_keeps_what_was_typed(cx: &mut TestAppContext) {
        let fake = settings_daemon(false);
        let (app, _runtime) = on_settings(&fake, Pane::RepoActions, cx);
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
