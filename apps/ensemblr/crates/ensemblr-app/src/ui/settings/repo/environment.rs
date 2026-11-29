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

use super::{column, follow, last_failure, loaded, source, workspace_branch};
use crate::model::settings::repo::{Variable, parse_variables, variables, variables_text};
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
    /// The line of the field that isn't `NAME=value`, from the last save.
    bad_line: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl EnvironmentPane {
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
            cx.subscribe_in(&field, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Blur) {
                    this.commit(cx);
                }
            }),
        ];
        let pane = Self {
            state,
            field,
            bad_line: None,
            _subscriptions: subscriptions,
        };
        pane.sync(window, cx);
        pane
    }

    /// Puts the user's own variables in the field, unless the user is
    /// typing in it.
    fn sync(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(text) = self.state.read(cx).view().map(variables_text) else {
            return;
        };
        let typing = self.field.read(cx).focus_handle(cx).is_focused(window);
        if !typing && self.field.read(cx).value() != text.as_str() {
            self.field
                .update(cx, |field, cx| field.set_value(text, window, cx));
        }
    }

    /// Keeps the field's variables as the user's own, unless a line isn't
    /// one or they are kept already.
    fn commit(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.field.read(cx).value().to_string();
        let parsed = parse_variables(&text);
        self.bad_line = parsed.as_ref().err().copied();
        cx.notify();
        let Ok(variables) = parsed else {
            return;
        };
        let kept = self.state.read(cx).view().map(variables_text);
        let typed = variables.as_ref().map_or_else(String::new, |names| {
            names
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join("\n")
        });
        if kept.as_deref() == Some(typed.as_str()) {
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
                // Variables are code: names and values line up in the mono.
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(Textarea::new(&self.field).disabled(state.pending())),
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
