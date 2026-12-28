//! You → Environment: your variables, secret ones kept in phase 14's
//! store, and the documented ones (phase 15 §1.2, Builder C).
//!
//! A variable whose value is a secret (the catalogue says so, or its name
//! looks like one) never goes into `config.json`: until phase 14's keyring
//! arrives it can't be added here, and the row says why.

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeMap;

use ensemblr_core::config::spec::SettingId;
use ensemblr_core::is_variable_name;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::{group, note, section};
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity, Focusable as _,
    FontWeight, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};
use serde_json::{Map, Value};

use super::pane::PaneContext;
use super::repo::actions::Drafts;
use super::row::form::{Form, pane_view, stack};
use super::row::{RowState, setting_row};
use crate::model::settings::Pane;
use crate::model::settings::panes::{DOCUMENTED, GroupId, RESERVED, is_secret};
use crate::state::config::ConfigModel;
use crate::strings::settings_rows::{self as rows, environment as words};

/// How wide a name column is.
const NAME_WIDTH: f32 = 220.;

/// The slot after each value, Add's or ×'s, so every value ends at one edge.
const ACTION_WIDTH: f32 = 42.;

/// `button` at the end of its row's action slot.
///
/// The slot grows past [`ACTION_WIDTH`] when a language's Add is wider,
/// so the button never sits on the value before it.
fn action_slot(button: Button) -> gpui::Div {
    h_flex()
        .min_w(px(ACTION_WIDTH))
        .flex_none()
        .justify_end()
        .child(button)
}

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    pane_view(context, window, cx, EnvironmentPane::new)
}

/// Environment, while it shows.
struct EnvironmentPane {
    form: Form,
    /// Each variable's value field, by name.
    values: BTreeMap<String, Entity<InputState>>,
    /// The value fields, by name, that hold text not saved yet.
    drafts: Drafts<String>,
    /// The new variable's name and value.
    name: Entity<InputState>,
    value: Entity<InputState>,
    /// The name and value Add sent, until the file holds them.
    adding: Option<(String, String)>,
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

/// Why Add refuses `name` beside the `existing` variables, if it does. Add
/// never replaces: a variable's own row changes its value.
fn refusal(name: &str, existing: &Map<String, Value>) -> Option<&'static str> {
    if !is_variable_name(name) {
        Some(words::BAD_NAME.get())
    } else if is_secret(name) {
        Some(words::SECRET_REFUSED.get())
    } else if RESERVED.contains(&name) {
        Some(words::RESERVED_NAME.get())
    } else if existing.contains_key(name) {
        Some(words::ALREADY_SET.get())
    } else {
        None
    }
}

impl EnvironmentPane {
    /// The pane over `config`, in `window` of `cx`. Enter in either field of
    /// the new variable adds it, as Add does.
    fn new(config: Entity<ConfigModel>, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::NAME)
        });
        let value = cx.new(|cx| {
            InputState::new(window, cx).placeholder_following(window, cx, || words::VALUE)
        });
        let on_enter = |this: &mut Self,
                        _: &Entity<InputState>,
                        event: &InputEvent,
                        _: &mut Window,
                        cx: &mut Context<'_, Self>| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.add(cx);
            }
        };
        let add = cx.subscribe_in(&value, window, on_enter);
        let add_from_name = cx.subscribe_in(&name, window, on_enter);
        let follow = cx.observe_in(&config, window, |this, _, window, cx| {
            this.sync(window, cx);
            this.clear_added(window, cx);
            cx.notify();
        });
        let mut pane = Self {
            form: Form::new(Pane::Environment, config, window, cx),
            values: BTreeMap::new(),
            drafts: Drafts::default(),
            name,
            value,
            adding: None,
            documented: false,
            refused: None,
            _subscriptions: vec![add, add_from_name, follow],
        };
        pane.sync(window, cx);
        pane
    }

    /// Whether no change of the variables is on its way, read in `cx`.
    fn settled(&self, cx: &App) -> bool {
        let config = self.form.config().read(cx);
        config.pending(SettingId::Environment).is_none()
    }

    /// One value field per variable, made for new ones and dropped for
    /// gone ones, in `window` of `cx`. A field shows the file's value unless
    /// it holds an unsaved edit or the user is typing in it.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let now = variables(self.form.config(), cx);
        let settled = self.settled(cx);
        let drafts = &mut self.drafts;
        self.values.retain(|name, _| {
            let kept = now.contains_key(name);
            if !kept {
                drafts.unsaved(name, true);
            }
            kept
        });
        for (name, value) in &now {
            let text = value.as_str().unwrap_or_default().to_owned();
            if let Some(field) = self.values.get(name) {
                let same = field.read(cx).value().as_ref() == text;
                let draft = self.drafts.unsaved(name, settled && same);
                let focused = field.read(cx).focus_handle(cx).is_focused(window);
                if !draft && !focused && !same {
                    field.update(cx, |field, cx| field.set_value(text, window, cx));
                }
                continue;
            }
            let field = cx.new(|cx| InputState::new(window, cx).default_value(text));
            let key = name.clone();
            cx.subscribe_in(
                &field,
                window,
                move |this, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => this.drafts.typed(key.clone()),
                    InputEvent::PressEnter { .. } | InputEvent::Blur => {
                        this.commit(&key, window, cx);
                    }
                    InputEvent::Focus => {}
                },
            )
            .detach();
            self.values.insert(name.clone(), field);
        }
    }

    /// Saves what was typed in `key`'s field, unless it is saved or on its way
    /// already. A field left without an edit shows the file's value again, in
    /// `window` of `cx`.
    fn commit(&mut self, key: &String, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(field) = self.values.get(key) else {
            return;
        };
        let text = field.read(cx).value().to_string();
        let mut variables = variables(self.form.config(), cx);
        let same = variables.get(key).and_then(Value::as_str) == Some(text.as_str());
        let landed = self.settled(cx) && same;
        if !self.drafts.unsaved(key, landed) {
            self.sync(window, cx);
        } else if !same {
            variables.insert(key.clone(), Value::String(text));
            save(self.form.config(), variables, cx);
        }
    }

    /// The new variable's name and value as typed, read in `cx`.
    fn typed(&self, cx: &App) -> (String, String) {
        (
            self.name.read(cx).value().trim().to_owned(),
            self.value.read(cx).value().to_string(),
        )
    }

    /// Adds the new variable through `cx`, unless its name is wrong or its
    /// value a secret, or it is on its way already. It stays in the fields
    /// until the file holds it, so a refused save loses nothing.
    fn add(&mut self, cx: &mut Context<'_, Self>) {
        let typed = self.typed(cx);
        if !self.settled(cx) && self.adding.as_ref() == Some(&typed) {
            return;
        }
        let mut variables = variables(self.form.config(), cx);
        self.refused = refusal(&typed.0, &variables);
        if self.refused.is_none() {
            let (name, value) = typed.clone();
            self.adding = Some(typed);
            variables.insert(name, Value::String(value));
            save(self.form.config(), variables, cx);
        }
        cx.notify();
    }

    /// Empties the new variable's fields in `window` of `cx` once the file
    /// holds what Add sent, unless they hold something else by then.
    fn clear_added(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.settled(cx) {
            return;
        }
        let held = variables(self.form.config(), cx);
        let Some(added) = self.adding.take() else {
            return;
        };
        let (name, value) = &added;
        if held.get(name).and_then(Value::as_str) != Some(value) || self.typed(cx) != added {
            return;
        }
        for field in [&self.name, &self.value] {
            field.update(cx, |field, cx| field.set_value("", window, cx));
        }
    }

    /// The row that adds a variable: its name, its value and Add.
    fn adder(&self, off: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        h_flex()
            .gap_3()
            .px_4()
            .py_2()
            .child(
                div()
                    .w(px(NAME_WIDTH))
                    .flex_none()
                    .probe("env-name")
                    .child(Input::new(&self.name).dense().disabled(off)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.value).dense().disabled(off)),
            )
            .child(action_slot(
                Button::new("env-add")
                    .probe("env-add")
                    .outline()
                    .dense()
                    .label(words::ADD)
                    .disabled(off)
                    .on_click(cx.listener(|this, _, _, cx| this.add(cx))),
            ))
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
                .text_body()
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
                    .px_4()
                    .py_2()
                    .child(mono(name.clone()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(field).dense().disabled(off)),
                    )
                    .child(action_slot(
                        Button::new(ElementId::from(("env-remove", index)))
                            .probe(format!("env-remove-{index}"))
                            .ghost()
                            .dense()
                            .icon(IconName::Close)
                            .tip(words::REMOVE)
                            .disabled(off)
                            .on_click(move |_, window, cx| {
                                let (config, key) = (config.clone(), key.clone());
                                ensemblr_ui::dialog::confirm(
                                    ensemblr_ui::dialog::Question {
                                        title: words::remove_question(&key).into(),
                                        description: words::REMOVE_LINE.into(),
                                        ok: words::REMOVE.into(),
                                        variant: gpui_component::button::ButtonVariant::Danger,
                                    },
                                    move |cx| {
                                        let mut variables = variables(&config, cx);
                                        variables.remove(&key);
                                        save(&config, variables, cx);
                                    },
                                    window,
                                    cx,
                                );
                            }),
                    ))
                    .into_any_element()
            })
            .collect();
        if lines.is_empty() {
            lines.push(
                div()
                    .px_4()
                    .py_2()
                    .text_body()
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
            Some(words::LINE.get()),
            group(lines, cx),
            cx,
        )
        .into_any_element()
    }

    /// The documented variables, behind their disclosure.
    fn documented(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let toggle = Button::new("env-documented")
            .probe("env-documented")
            .ghost()
            .dense()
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
                .px_4()
                .py_2()
                .items_start()
                .child(
                    div()
                        .w(px(NAME_WIDTH))
                        .flex_none()
                        .text_body()
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(name),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_body()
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
                    words::SECRET.to_string()
                } else {
                    set.get(*name)
                        .and_then(Value::as_str)
                        .map_or_else(|| words::NOT_SET.to_string(), str::to_owned)
                };
                line(name, status, cx)
            });
            let reserved = RESERVED
                .iter()
                .map(|name| line(name, words::BY_ENSEMBLR.to_string(), cx));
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
    use std::cell::RefCell;
    use std::rc::Rc;

    use ensemblr_client::ClientError;
    use ensemblr_client::settings::ConfigSnapshot;
    use ensemblr_core::config::resolve::{Resolved, Source};
    use ensemblr_core::config::spec::SettingId;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use serde_json::{Map, Value, json};

    use super::{EnvironmentPane, refusal};
    use crate::model::settings::panes::is_secret;
    use crate::state::app::AppState;
    use crate::state::config::ConfigModel;
    use crate::strings::settings_rows::environment as words;

    #[test]
    fn add_refuses_a_name_already_set_instead_of_replacing_it() {
        let mut existing = Map::new();
        existing.insert("DEBUG".to_owned(), json!("1"));
        assert_eq!(refusal("DEBUG", &existing), Some(words::ALREADY_SET.get()));
        assert_eq!(refusal("RUST_LOG", &existing), None);
        assert_eq!(
            refusal("1X", &Map::<String, Value>::new()),
            Some(words::BAD_NAME.get())
        );
    }

    #[test]
    fn each_refused_name_says_why() {
        let existing = Map::from_iter([("DEBUG".to_owned(), json!("1"))]);
        let cases = [
            ("API_TOKEN", words::SECRET_REFUSED),
            ("1X", words::BAD_NAME),
            (super::RESERVED[0], words::RESERVED_NAME),
            ("DEBUG", words::ALREADY_SET),
        ];
        for (name, said) in cases {
            assert_eq!(refusal(name, &existing), Some(said.get()), "{name}");
        }
    }

    #[test]
    fn a_secret_name_is_kept_out_of_the_file() {
        assert!(is_secret("GITHUB_TOKEN"));
        assert!(is_secret("OPENAI_API_KEY"));
        assert!(is_secret("HTTPS_PROXY"));
        assert!(!is_secret("NO_PROXY"));
        assert!(!is_secret("DEBUG"));
    }

    /// A config read at `revision` whose variables are `held`.
    fn snapshot(revision: u64, held: &Value) -> ConfigSnapshot {
        let mut snapshot = crate::model::onboarding::testing::snapshot(None);
        snapshot.revision = revision;
        snapshot.values.push(Resolved {
            id: SettingId::Environment,
            value: held.clone(),
            source: Source::Config,
            locked: false,
        });
        snapshot
    }

    /// The pane over a config that no daemon answers, whose file sets `DEBUG`
    /// to 1, in a window of `cx`. Returns the config, the pane and the window.
    fn open(
        cx: &mut TestAppContext,
    ) -> (
        Entity<ConfigModel>,
        Entity<EnvironmentPane>,
        &mut VisualTestContext,
    ) {
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| AppState::offline());
        let config = cx.new(|cx| ConfigModel::new(app, None, cx));
        config.update(cx, |config, cx| {
            config.receive(snapshot(1, &json!({"DEBUG": "1"})), cx);
        });
        let made: Rc<RefCell<Option<Entity<EnvironmentPane>>>> = Rc::default();
        let (kept, followed) = (Rc::clone(&made), config.clone());
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let pane = cx.new(|cx| EnvironmentPane::new(followed, window, cx));
            *kept.borrow_mut() = Some(pane.clone());
            gpui::base::Root::new(pane, window, cx)
        });
        let pane = made.borrow().clone().expect("the pane was made");
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        (config, pane, cx)
    }

    /// Answers the change of the variables on its way in `config`, in `cx`:
    /// written, the file then holding `file` at revision 2, or refused.
    fn answer(config: &Entity<ConfigModel>, file: Option<&Value>, cx: &mut VisualTestContext) {
        cx.update(|_, cx| {
            config.update(cx, |config, cx| {
                let said = match file {
                    Some(file) => {
                        config.receive(snapshot(2, file), cx);
                        Ok(2)
                    }
                    None => Err(ClientError::Disconnected),
                };
                config.answer_change(SettingId::Environment, said, cx);
            });
        });
        cx.run_until_parked();
    }

    /// Types `text` in the value field of `DEBUG` and leaves it, in `cx`.
    fn edit(pane: &Entity<EnvironmentPane>, text: &str, cx: &mut VisualTestContext) {
        let field = pane.read_with(cx, |pane, _| pane.values["DEBUG"].clone());
        cx.update(|window, cx| field.update(cx, |field, cx| field.focus(window, cx)));
        cx.run_until_parked();
        cx.simulate_input(text);
        cx.update(gpui::Window::blur);
        cx.run_until_parked();
    }

    /// What `DEBUG`'s field and the new variable's two hold, read in `cx`.
    fn fields(pane: &Entity<EnvironmentPane>, cx: &mut VisualTestContext) -> [String; 3] {
        pane.read_with(cx, |pane, cx| {
            [&pane.values["DEBUG"], &pane.name, &pane.value]
                .map(|field| field.read(cx).value().to_string())
        })
    }

    #[gpui::test]
    fn a_refused_value_stays_in_its_field(cx: &mut TestAppContext) {
        let (config, pane, cx) = open(cx);

        edit(&pane, "2", cx);
        let typed = fields(&pane, cx);
        assert_ne!(typed[0], "1");
        answer(&config, None, cx);
        assert_eq!(fields(&pane, cx), typed);

        edit(&pane, "3", cx);
        let newer = fields(&pane, cx);
        answer(&config, Some(&json!({"DEBUG": newer[0]})), cx);
        assert_eq!(fields(&pane, cx), newer);
        answer(&config, Some(&json!({"DEBUG": "off"})), cx);
        assert_eq!(
            fields(&pane, cx)[0],
            "off",
            "a saved field follows the file"
        );
    }

    #[gpui::test]
    fn adding_a_secret_name_saves_nothing(cx: &mut TestAppContext) {
        let (config, pane, cx) = open(cx);
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.name
                    .update(cx, |field, cx| field.set_value("API_TOKEN", window, cx));
                pane.value
                    .update(cx, |field, cx| field.set_value("made-up", window, cx));
                pane.add(cx);
            });
        });
        cx.run_until_parked();

        pane.read_with(cx, |pane, _| {
            assert_eq!(pane.refused, Some(words::SECRET_REFUSED.get()));
            assert_eq!(pane.adding, None);
        });
        cx.update(|_, cx| {
            assert_eq!(
                super::variables(&config, cx),
                Map::from_iter([("DEBUG".to_owned(), json!("1"))])
            );
        });
    }

    #[gpui::test]
    fn a_new_variable_stays_typed_until_the_file_holds_it(cx: &mut TestAppContext) {
        let (config, pane, cx) = open(cx);
        cx.update(|window, cx| {
            pane.update(cx, |pane, cx| {
                pane.name
                    .update(cx, |field, cx| field.set_value("RUST_LOG", window, cx));
                pane.value
                    .update(cx, |field, cx| field.set_value("info", window, cx));
            });
        });
        let add = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| pane.update(cx, EnvironmentPane::add));
            cx.run_until_parked();
        };
        let kept = ["1", "RUST_LOG", "info"].map(str::to_owned);

        add(cx);
        assert_eq!(fields(&pane, cx), kept, "on its way");
        answer(&config, None, cx);
        assert_eq!(fields(&pane, cx), kept, "refused");
        add(cx);
        add(cx);
        assert_eq!(pane.read_with(cx, |pane, _| pane.refused), None, "once");
        answer(
            &config,
            Some(&json!({"DEBUG": "1", "RUST_LOG": "info"})),
            cx,
        );
        assert_eq!(fields(&pane, cx), ["1", "", ""].map(str::to_owned));
    }
}
