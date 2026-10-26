//! You → Environment: your variables, secret ones kept in phase 14's
//! store, and the documented ones (phase 15 §1.2, Builder C).
//!
//! A variable whose value is a secret (the catalogue says so, or its name
//! looks like one) never goes into `config.json`: until phase 14's keyring
//! arrives it can't be added here, and the row says why.

use std::collections::BTreeMap;

use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::settings_parts::{group, note, section};
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity, Focusable as _,
    FontWeight, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, h_flex, v_flex};
use serde_json::{Map, Value};

use super::pane::{Blank, PaneContext};
use super::row::form::{Form, config_of, stack};
use super::row::{RowState, setting_row};
use crate::model::settings::Pane;
use crate::model::settings::panes::{DOCUMENTED, GroupId, RESERVED, is_secret};
use crate::state::config::ConfigModel;
use crate::strings::settings_rows::{self as rows, environment as words};

/// How wide a name column is.
const NAME_WIDTH: f32 = 220.;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    let Some(config) = config_of(cx) else {
        return Blank::view(cx);
    };
    cx.new(|cx| EnvironmentPane::new(config, window, cx)).into()
}

/// Environment, while it shows.
struct EnvironmentPane {
    form: Form,
    /// Each variable's value field, by name.
    values: BTreeMap<String, Entity<InputState>>,
    /// The new variable's name and value.
    name: Entity<InputState>,
    value: Entity<InputState>,
    /// Show documented variables is open.
    documented: bool,
    /// Why the last Add didn't add.
    refused: Option<&'static str>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for EnvironmentPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnvironmentPane")
            .field("values", &self.values.len())
            .field("documented", &self.documented)
            .finish_non_exhaustive()
    }
}

/// The variables `config.json` sets now.
fn variables(config: &Entity<ConfigModel>, cx: &App) -> Map<String, Value> {
    let config = config.read(cx);
    let pending = config
        .pending(SettingId::Environment)
        .map(|pending| pending.value);
    let value = match pending {
        Some(value) => value,
        None => config.snapshot().and_then(|snapshot| {
            snapshot
                .values
                .iter()
                .find(|resolved| resolved.id == SettingId::Environment)
                .map(|resolved| resolved.value.clone())
        }),
    };
    value
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

/// Saves `variables` as the `environment` object.
fn save(config: &Entity<ConfigModel>, variables: Map<String, Value>, cx: &mut App) {
    let value = Some(Value::Object(variables));
    config.update(cx, |config, cx| {
        config.set(SettingId::Environment, value, cx);
    });
}

/// Whether `name` is a variable name (the schema's `^[A-Za-z_][A-Za-z0-9_]*$`).
fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

impl EnvironmentPane {
    fn new(config: Entity<ConfigModel>, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder(words::NAME));
        let value = cx.new(|cx| InputState::new(window, cx).placeholder(words::VALUE));
        let add = cx.subscribe_in(&value, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add(window, cx);
            }
        });
        let follow = cx.observe_in(&config, window, |this, _, window, cx| {
            this.sync(window, cx);
            cx.notify();
        });
        let mut pane = Self {
            form: Form::new(Pane::Environment, config, window, cx),
            values: BTreeMap::new(),
            name,
            value,
            documented: false,
            refused: None,
            _subscriptions: vec![add, follow],
        };
        pane.sync(window, cx);
        pane
    }

    /// One value field per variable, made for new ones and dropped for
    /// gone ones; a field the user isn't typing in shows the file's value.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let now = variables(self.form.config(), cx);
        self.values.retain(|name, _| now.contains_key(name));
        for (name, value) in &now {
            let text = value.as_str().unwrap_or_default().to_owned();
            if let Some(field) = self.values.get(name) {
                let focused = field.read(cx).focus_handle(cx).is_focused(window);
                if !focused && field.read(cx).value().as_ref() != text {
                    field.update(cx, |field, cx| field.set_value(text, window, cx));
                }
                continue;
            }
            let field = cx.new(|cx| InputState::new(window, cx).default_value(text));
            let (config, key) = (self.form.config().clone(), name.clone());
            cx.subscribe(&field, move |_, field, event: &InputEvent, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    let text = field.read(cx).value().to_string();
                    let mut variables = variables(&config, cx);
                    if variables.get(&key).and_then(Value::as_str) != Some(text.as_str()) {
                        variables.insert(key.clone(), Value::String(text));
                        save(&config, variables, cx);
                    }
                }
            })
            .detach();
            self.values.insert(name.clone(), field);
        }
    }

    /// Adds the new variable, unless its name is wrong or its value a
    /// secret.
    fn add(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let value = self.value.read(cx).value().to_string();
        self.refused = if !is_name(&name) {
            Some(words::BAD_NAME)
        } else if is_secret(&name) {
            Some(words::SECRET_WAITS)
        } else if RESERVED.contains(&name.as_str()) {
            Some(words::RESERVED_NAME)
        } else {
            None
        };
        if self.refused.is_none() {
            let mut variables = variables(self.form.config(), cx);
            variables.insert(name, Value::String(value));
            save(self.form.config(), variables, cx);
            self.name
                .update(cx, |field, cx| field.set_value("", window, cx));
            self.value
                .update(cx, |field, cx| field.set_value("", window, cx));
        }
        cx.notify();
    }

    /// The row that adds a variable: its name, its value and Add.
    fn adder(&self, off: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        h_flex()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                div()
                    .w(px(NAME_WIDTH))
                    .flex_none()
                    .child(Input::new(&self.name).small().disabled(off)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.value).small().disabled(off)),
            )
            .child(
                Button::new("env-add")
                    .outline()
                    .small()
                    .label(words::ADD)
                    .disabled(off)
                    .on_click(cx.listener(|this, _, window, cx| this.add(window, cx))),
            )
            .into_any_element()
    }

    /// Your variables: one row each, then the row that adds one.
    fn yours(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let Some(row) = self.form.row(SettingId::Environment, cx) else {
            return div().into_any_element();
        };
        let off = row.off.is_some();
        let mono = |name: String| {
            div()
                .w(px(NAME_WIDTH))
                .flex_none()
                .truncate()
                .text_sm()
                .font_family(cx.theme().mono_font_family.clone())
                .child(name)
        };
        let mut lines: Vec<AnyElement> = self
            .values
            .iter()
            .enumerate()
            .map(|(index, (name, field))| {
                let (config, key) = (self.form.config().clone(), name.clone());
                h_flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .child(mono(name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(field).small().disabled(off)),
                    )
                    .child(
                        Button::new(ElementId::from(("env-remove", index)))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Close)
                            .tooltip(words::REMOVE)
                            .disabled(off)
                            .on_click(move |_, _, cx| {
                                let mut variables = variables(&config, cx);
                                variables.remove(&key);
                                save(&config, variables, cx);
                            }),
                    )
                    .into_any_element()
            })
            .collect();
        if lines.is_empty() {
            lines.push(
                div()
                    .px_3()
                    .py_2p5()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::NONE_YET)
                    .into_any_element(),
            );
        }
        lines.push(self.adder(off, cx));
        let state = RowState {
            problem: self.refused.map(SharedString::from),
            ..self.form.state(&row, cx)
        };
        // What went wrong (a refused name, a value the file got wrong),
        // as a row's line under the list.
        if let Some(problem) = state.problem.clone() {
            lines.push(setting_row(
                rows::label(SettingId::Environment),
                None,
                div().into_any_element(),
                &RowState {
                    problem: Some(problem),
                    ..state
                },
                cx,
            ));
        }
        section(
            rows::group(GroupId::YourVariables),
            Some(words::LINE),
            group(lines, cx),
            cx,
        )
        .into_any_element()
    }

    /// The documented variables, behind their disclosure.
    fn documented(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let toggle = Button::new("env-documented")
            .ghost()
            .small()
            .icon(if self.documented {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .label(words::SHOW_DOCUMENTED)
            .on_click(cx.listener(|this, _, _, cx| {
                this.documented = !this.documented;
                cx.notify();
            }));
        let set = variables(self.form.config(), cx);
        let line = |name: &'static str, status: String, cx: &App| {
            h_flex()
                .gap_3()
                .px_3()
                .py_2()
                .items_start()
                .child(
                    div()
                        .w(px(NAME_WIDTH))
                        .flex_none()
                        .text_sm()
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(name),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(status),
                        )
                        .child(note(words::purpose(name), cx)),
                )
                .into_any_element()
        };
        let list = self.documented.then(|| {
            let settable = DOCUMENTED.iter().map(|(name, secret)| {
                let status = if *secret {
                    words::SECRET.to_owned()
                } else {
                    set.get(*name)
                        .and_then(Value::as_str)
                        .map_or_else(|| words::NOT_SET.to_owned(), str::to_owned)
                };
                line(name, status, cx)
            });
            let reserved = RESERVED
                .iter()
                .map(|name| line(name, words::BY_ENSEMBLR.to_owned(), cx));
            group(settable.chain(reserved).collect(), cx)
        });
        v_flex()
            .gap_2()
            .child(h_flex().child(toggle))
            .children(list)
            .into_any_element()
    }
}

impl Render for EnvironmentPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let yours = self.yours(cx);
        let documented = self.documented(cx);
        stack(vec![yours, documented])
    }
}

#[cfg(test)]
mod tests {
    use super::is_name;
    use crate::model::settings::panes::is_secret;

    #[test]
    fn a_name_is_letters_digits_and_underscores() {
        assert!(is_name("DEBUG"));
        assert!(is_name("_x1"));
        assert!(!is_name("1X"));
        assert!(!is_name("MY-VAR"));
        assert!(!is_name(""));
    }

    #[test]
    fn a_secret_name_is_kept_out_of_the_file() {
        assert!(is_secret("GITHUB_TOKEN"));
        assert!(is_secret("OPENAI_API_KEY"));
        assert!(is_secret("HTTPS_PROXY"));
        assert!(!is_secret("NO_PROXY"));
        assert!(!is_secret("DEBUG"));
    }
}
