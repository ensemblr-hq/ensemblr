//! Repository → Environment: the variables this Project's agents, run
//! scripts and terminals get, each from the highest layer that sets it,
//! and the user's own, Personal, edited as `NAME=value` lines (phase 15
//! §1.10, Builder A). Secret values belong in phase 14's store, never
//! here, and the names Infisical resolves arrive with it.

use ensemblr_core::layers::PersonalSetting;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::settings_parts::{alert, code, group, note, section};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div,
};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::actions::Drafts;
use super::{column, follow, last_failure, loaded, source, workspace_branch};
use crate::model::settings::repo::{
    Variable, parse_variables, variable_lines, variables, variables_text,
};
use crate::state::repo_settings::RepoSettings;
use crate::strings::repo_settings as words;

/// How many lines the field shows at least, and grows to.
const ROWS: (usize, usize) = (4, 14);

/// How wide a variable's name column is.
const NAME_WIDTH: f32 = 180.;

/// The pane.
pub(in super::super) struct EnvironmentPane {
    state: Entity<RepoSettings>,
    field: Entity<TextareaState>,
    /// Whether the field holds text that isn't saved yet.
    drafts: Drafts<()>,
    /// The line of the field that isn't `NAME=value`, from the last save.
    bad_line: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EnvironmentPane {
    /// The pane over `state`, its field in `window` of `cx`.
    pub(in super::super) fn new(
        state: Entity<RepoSettings>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, || words::VARIABLES_PLACEHOLDER)
                .auto_grow(ROWS.0, ROWS.1)
        });
        let subscriptions = vec![
            follow(&state, cx),
            cx.observe_in(&state, window, |this, _, window, cx| this.sync(window, cx)),
            cx.subscribe_in(
                &field,
                window,
                |this, _, event: &InputEvent, _, cx| match event {
                    InputEvent::Change => this.drafts.typed(()),
                    InputEvent::Blur => this.commit(cx),
                    _ => {}
                },
            ),
        ];
        let mut pane = Self {
            state,
            field,
            drafts: Drafts::default(),
            bad_line: None,
            _subscriptions: subscriptions,
        };
        pane.sync(window, cx);
        pane
    }

    /// Whether the field's text is what is saved, read in `cx`: `saved` says
    /// the same variables, and no request is on its way.
    fn landed(&self, saved: Option<&str>, cx: &gpui::App) -> bool {
        let typed = parse_variables(&self.field.read(cx).value());
        !self.state.read(cx).pending()
            && typed.is_ok_and(|names| {
                Some(variable_lines(names.unwrap_or_default()).as_str()) == saved
            })
    }

    /// Puts the user's own variables in the field of `window`, unless it holds
    /// an unsaved edit or the user is typing in it. `cx` is the pane's.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(text) = self.state.read(cx).view().map(variables_text) else {
            return;
        };
        let landed = self.landed(Some(&text), cx);
        let draft = self.drafts.unsaved(&(), landed);
        let typing = self.field.read(cx).focus_handle(cx).is_focused(window);
        if !draft && !typing && self.field.read(cx).value() != text.as_str() {
            self.field
                .update(cx, |field, cx| field.set_value(text, window, cx));
        }
    }

    /// Keeps the field's variables as the user's own, through `cx`, unless a
    /// line isn't one or they are kept already.
    fn commit(&mut self, cx: &mut Context<'_, Self>) {
        let parsed = parse_variables(&self.field.read(cx).value());
        self.bad_line = parsed.as_ref().err().copied();
        cx.notify();
        let Ok(variables) = parsed else {
            return;
        };
        let kept = self.state.read(cx).view().map(variables_text);
        let landed = self.landed(kept.as_deref(), cx);
        if !self.drafts.unsaved(&(), landed) {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.set_personal(PersonalSetting::EnvironmentVariables(variables), cx);
        });
    }
}

/// One variable in effect: its name, its value, where it comes from.
fn variable(variable: &Variable, cx: &gpui::App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_x_4()
        .gap_y_1()
        .px_4()
        .py_2()
        .child(
            div()
                .w(gpui::px(NAME_WIDTH))
                .flex_none()
                .truncate()
                .child(code(variable.name.clone(), cx).text_color(cx.theme().foreground)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(code(variable.value.clone(), cx)),
        )
        .child(note(
            words::variable_source(variable.source, variable.shadowed),
            cx,
        ))
        .into_any_element()
}

impl Render for EnvironmentPane {
    /// The variables in effect, then the user's own to edit. Variables are
    /// code, so the field is in the mono, where names and values line up.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let view = match loaded(state, cx) {
            Ok(view) => view,
            Err(empty) => return column(vec![empty]),
        };
        let found = variables(view);
        let in_effect = if found.is_empty() {
            super::empty(words::NO_VARIABLES.get(), cx)
        } else {
            group(found.iter().map(|found| variable(found, cx)).collect(), cx).into_any_element()
        };
        let problem = self.bad_line.map(|line| {
            alert(
                IconName::CircleX,
                cx.theme().danger,
                words::bad_variable(line),
                cx,
            )
        });
        let yours = v_flex()
            .gap_2()
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(Textarea::new(&self.field)),
            )
            .children(problem);
        let workspace = workspace_branch(state, view.workspace, cx);
        let mut sections = vec![source(view, workspace.as_deref(), cx)];
        sections.extend(last_failure(state, cx));
        sections.push(
            section(
                words::IN_EFFECT.get(),
                Some(words::IN_EFFECT_LINE.get()),
                in_effect,
                cx,
            )
            .into_any_element(),
        );
        sections.push(
            section(words::YOURS.get(), Some(words::YOURS_LINE.get()), yours, cx)
                .into_any_element(),
        );
        column(sections)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use ensemblr_client::settings::{LayerValue, RepoKey, RepoKeyView};
    use ensemblr_core::layers::Provenance;
    use ensemblr_core::settings::Scripts;
    use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};
    use serde_json::json;

    use super::super::actions::harness::{focus, on_settings, read_answer, settings_daemon};
    use super::EnvironmentPane;
    use crate::model::settings::Pane;
    use crate::model::workspaces::testing::project_id;
    use crate::state::fake_daemon::{FakeDaemon, done, gate, wait_until};
    use crate::state::repo_settings::RepoSettings;

    /// A daemon that takes one write of the user's variables, after which they
    /// read `A=1`, and refuses the next. It calls `hold` before it answers the
    /// read that follows the first write.
    fn one_write_daemon(hold: impl Fn() + Send + Sync + 'static) -> FakeDaemon {
        let writes = AtomicU32::new(0);
        let reads = AtomicU32::new(0);
        FakeDaemon::start(move |request| {
            let saved = (writes.load(Ordering::SeqCst) > 0).then(|| {
                let layer = LayerValue {
                    provenance: Provenance::Personal,
                    value: json!({"A": "1"}),
                };
                RepoKeyView {
                    key: RepoKey::EnvironmentVariables,
                    effective: Some(layer.clone()),
                    layers: vec![layer],
                }
            });
            if request["type"] == "read_repo_settings" && reads.fetch_add(1, Ordering::SeqCst) == 1
            {
                hold();
            }
            let keys = saved.into_iter().collect();
            if let Some(answer) = read_answer(request, keys, &Scripts::default()) {
                return answer;
            }
            if request["type"] != "set_personal_setting" {
                return done();
            }
            if writes.fetch_add(1, Ordering::SeqCst) == 0 {
                done()
            } else {
                json!({"err": {"code": "unsupported"}})
            }
        })
    }

    /// The pane on `fake`'s Project, once its settings are read, in a window of
    /// `cx`. Returns the runtime its client runs on, the pane and the window.
    fn open<'a>(
        fake: &FakeDaemon,
        cx: &'a mut TestAppContext,
    ) -> (
        tokio::runtime::Runtime,
        Entity<EnvironmentPane>,
        &'a mut VisualTestContext,
    ) {
        let (app, runtime) = on_settings(fake, Pane::RepoEnvironment, 1, cx);
        let state = cx.new(|cx| RepoSettings::new(app, Some(project_id(1)), cx));
        let (pane, cx) = cx.add_window_view(|window, cx| EnvironmentPane::new(state, window, cx));
        wait_until(cx, |cx| idle(&pane, cx));
        (runtime, pane, cx)
    }

    /// Whether `pane`'s settings are read and none is on its way, in `cx`.
    fn idle(pane: &Entity<EnvironmentPane>, cx: &TestAppContext) -> bool {
        pane.read_with(cx, |pane, cx| {
            let state = pane.state.read(cx);
            state.view().is_some() && !state.pending()
        })
    }

    /// Takes the keyboard off `pane`'s field, which saves it, in `cx`.
    fn leave(pane: &Entity<EnvironmentPane>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            window.blur(cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        let field = pane.read_with(cx, |pane, _| pane.field.clone());
        assert!(!cx.update(|window, cx| field.read(cx).focus_handle(cx).is_focused(window)));
    }

    /// Saves a variable, types another while the read after that save is held,
    /// and has the second save refused: the newer text stays. With `left_first`
    /// the field is left before the held read answers, else after.
    fn types_over_a_held_read(left_first: bool, cx: &mut TestAppContext) {
        let (release, hold) = gate();
        let fake = one_write_daemon(hold);
        let (_runtime, pane, cx) = open(&fake, cx);
        let field = pane.read_with(cx, |pane, _| pane.field.clone());

        focus(&field, cx);
        cx.simulate_input("A=1");
        leave(&pane, cx);
        wait_until(cx, |_| fake.requests("read_repo_settings").len() == 2);
        focus(&field, cx);
        cx.simulate_input("2");
        if left_first {
            leave(&pane, cx);
        }
        release.send(()).expect("the daemon holds the read");
        if !left_first {
            wait_until(cx, |cx| idle(&pane, cx));
            leave(&pane, cx);
        }
        wait_until(cx, |cx| {
            fake.requests("set_personal_setting").len() == 2 && idle(&pane, cx)
        });
        cx.run_until_parked();

        field.read_with(cx, |field, _| assert_eq!(field.value(), "A=12"));
    }

    #[gpui::test]
    fn a_read_that_arrives_while_typing_keeps_a_refused_edit(cx: &mut TestAppContext) {
        types_over_a_held_read(false, cx);
    }

    #[gpui::test]
    fn a_read_that_arrives_after_leaving_keeps_a_refused_edit(cx: &mut TestAppContext) {
        types_over_a_held_read(true, cx);
    }

    #[gpui::test]
    fn a_refused_write_keeps_the_variables_typed(cx: &mut TestAppContext) {
        let fake = settings_daemon(false);
        let (_runtime, pane, cx) = open(&fake, cx);
        let field = pane.read_with(cx, |pane, _| pane.field.clone());

        focus(&field, cx);
        cx.simulate_input("A=1");
        leave(&pane, cx);
        wait_until(cx, |cx| {
            let refused = pane.read_with(cx, |pane, cx| pane.state.read(cx).failure().is_some());
            refused && idle(&pane, cx)
        });
        cx.run_until_parked();

        field.read_with(cx, |field, _| assert_eq!(field.value(), "A=1"));
    }
}
