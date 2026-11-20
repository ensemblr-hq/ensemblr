//! A pane's groups of settings, laid out from the config (phase 15 §3.3):
//! one control per kind of setting, a switch, radios, a picker, a stepper,
//! a field or a list, each edited in place. A switch, a radio and a pick
//! commit at once; a field commits on ↵ or when it loses the keyboard.
//! Settings a pane draws itself (models, programs, variables) are skipped
//! here and left to the pane.

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use ensemblr_core::config::spec::{Kind, SettingId};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{
    Choice, Pick, RadioFocus, Radios, picker, radios, segmented,
};
use ensemblr_ui::settings_parts::{chips, group, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Subscription, Window, div, px,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};
use serde_json::{Value, json};

use super::{Badge, Off, RowState, heading, setting_row_over};
use crate::model::settings::Pane;
use crate::model::settings::panes::{self, GroupId};
use crate::model::settings::rows::{self, Facts, RowModel};
use crate::state::config::ConfigModel;
use crate::strings::settings_rows as words;
use crate::ui::settings::pane::PaneContext;

/// How wide a field is.
const FIELD_WIDTH: f32 = 260.;

/// How a setting is edited here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
    /// A switch.
    Switch,
    /// Radios, in a box of their own under the label.
    Radios,
    /// A few short choices side by side in the row.
    Segmented,
    /// A picker in the row.
    Picker,
    /// − and + around the number.
    Stepper,
    /// A one-line field.
    Field,
    /// The values as chips, read-only.
    List,
    /// The pane draws it.
    Pane,
}

/// How `id` is edited.
pub(crate) fn control_of(id: SettingId) -> Control {
    use SettingId as S;
    match id {
        S::FollowUpBehavior
        | S::PermissionMode
        | S::BranchPrefixSource
        | S::MarkdownStyle
        | S::DelegationInitiative
        | S::ClaudeSubagentMode => Control::Radios,
        S::Theme | S::IncreaseContrast | S::ReduceMotion => Control::Segmented,
        S::AccessibleColors => Control::Picker,
        S::ToolCallCollapse => Control::Switch,
        S::DefaultModel
        | S::DefaultThinkingLevel
        | S::ReviewModel
        | S::ReviewThinkingLevel
        | S::TextGenerationModel
        | S::TextGenerationThinkingLevel
        | S::TitleInstructions
        | S::HiddenModels
        | S::RoleAssignments
        | S::Environment
        | S::ClaudeExecutablePath
        | S::CodexExecutablePath
        | S::PiExecutablePath
        | S::OnboardingCompletedAt
        | S::CodeTheme => Control::Pane,
        _ => match id.spec().map(|spec| spec.kind) {
            Some(Kind::Bool) => Control::Switch,
            Some(Kind::Choice(_)) => Control::Picker,
            Some(Kind::Int { .. }) => Control::Stepper,
            Some(Kind::Text | Kind::OptText | Kind::Uri) => Control::Field,
            _ => Control::List,
        },
    }
}

/// A pane's controls: the fields' text and the radios' focus, made once
/// for the visit.
pub(crate) struct Form {
    pane: Pane,
    config: Entity<ConfigModel>,
    fields: BTreeMap<SettingId, Entity<InputState>>,
    radios: BTreeMap<SettingId, RadioFocus>,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for Form {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Form")
            .field("pane", &self.pane)
            .field("fields", &self.fields.len())
            .finish_non_exhaustive()
    }
}

impl Form {
    /// `pane`'s controls, for the pane view `V`, following `config`.
    pub(crate) fn new<V: 'static>(
        pane: Pane,
        config: Entity<ConfigModel>,
        window: &mut Window,
        cx: &mut Context<'_, V>,
    ) -> Self {
        let mut fields = BTreeMap::new();
        let mut radios = BTreeMap::new();
        let mut subscriptions = Vec::new();
        // The text each field last showed, so a field the user focused but
        // never edited doesn't commit its old text over a newer change.
        let shown: Rc<RefCell<BTreeMap<SettingId, String>>> = Rc::default();
        let settings = panes::groups(pane).iter().flat_map(|group| group.settings);
        for &id in settings {
            match control_of(id) {
                Control::Field => {
                    let text = current_text(&config, id, cx);
                    shown.borrow_mut().insert(id, text.clone());
                    let field = cx.new(|cx| InputState::new(window, cx).default_value(text));
                    let config = config.clone();
                    let shown = Rc::clone(&shown);
                    subscriptions.push(cx.subscribe_in(
                        &field,
                        window,
                        move |_, field, event, window, cx| {
                            if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                                return;
                            }
                            let value = field.read(cx).value().to_string();
                            let last = shown.borrow().get(&id).cloned().unwrap_or_default();
                            let current = current_text(&config, id, cx);
                            match blur_action(&value, &last, &current) {
                                BlurAction::Commit => {
                                    commit_text(&config, id, &value, cx);
                                    shown.borrow_mut().insert(id, value);
                                }
                                BlurAction::Show(text) => {
                                    shown.borrow_mut().insert(id, text.clone());
                                    field.update(cx, |field, cx| field.set_value(text, window, cx));
                                }
                                BlurAction::Nothing => {}
                            }
                        },
                    ));
                    fields.insert(id, field);
                }
                Control::Radios | Control::Segmented => {
                    radios.insert(id, RadioFocus::new(cx));
                }
                _ => {}
            }
        }
        let synced = fields.clone();
        // A change from anywhere, the file edited by hand too, shows in a
        // field the user isn't typing in.
        subscriptions.push(
            cx.observe_in(&config, window, move |_, config, window, cx| {
                for (id, field) in &synced {
                    let text = current_text(&config, *id, cx);
                    let focused = field.read(cx).focus_handle(cx).is_focused(window);
                    if !focused && field.read(cx).value().as_ref() != text {
                        shown.borrow_mut().insert(*id, text.clone());
                        field.update(cx, |field, cx| field.set_value(text, window, cx));
                    }
                }
                cx.notify();
            }),
        );
        Self {
            pane,
            config,
            fields,
            radios,
            _subscriptions: subscriptions,
        }
    }

    /// The config the form follows.
    pub(crate) const fn config(&self) -> &Entity<ConfigModel> {
        &self.config
    }

    /// `id`'s row now.
    pub(crate) fn row(&self, id: SettingId, cx: &App) -> Option<RowModel> {
        let config = self.config.read(cx);
        let snapshot = config.snapshot()?;
        let pending = |id| config.pending(id);
        let facts = Facts {
            snapshot,
            connected: config.connected(),
            pending: &pending,
            elsewhere: config.is_elsewhere(),
        };
        Some(rows::row(id, &facts))
    }

    /// `id`'s row state, with the reason its last change was refused.
    pub(crate) fn state(&self, row: &RowModel, cx: &App) -> RowState {
        let config = self.config.read(cx);
        RowState {
            elsewhere: config.is_elsewhere(),
            ..RowState::of(row, config.problem(row.id))
        }
    }

    /// Every group of the pane, in order, but those in `skip`.
    pub(crate) fn groups(&self, skip: &[GroupId], window: &Window, cx: &App) -> Vec<AnyElement> {
        panes::groups(self.pane)
            .iter()
            .filter(|group| !skip.contains(&group.id))
            .map(|group| self.group(group.id, window, cx))
            .collect()
    }

    /// Group `id`: its title over its rows. A group that is one radio
    /// setting is its radios under the title, with no second label.
    pub(crate) fn group(&self, id: GroupId, window: &Window, cx: &App) -> AnyElement {
        let settings = panes::settings_of(self.pane, id);
        if let [only] = settings
            && control_of(*only) == Control::Radios
            && let Some(row) = self.row(*only, cx)
        {
            return self.radio_section(id, &row, window, cx);
        }
        let body = self.body(settings, Vec::new(), window, cx);
        section(words::group(id), words::group_line(id), body, cx).into_any_element()
    }

    /// A group that is `row`'s radios alone: the group's title with the
    /// setting's badge beside it, the setting's line, the radios, and what
    /// went wrong.
    fn radio_section(&self, id: GroupId, row: &RowModel, window: &Window, cx: &App) -> AnyElement {
        let state = self.state(row, cx);
        let line = words::description(row.id).or(words::group_line(id));
        // An inert setting's radios would offer a choice that does nothing:
        // it is one disabled row in a card under the group's title.
        if state.off == Some(Off::Inert) {
            let body = group(vec![self.setting(row, window, cx)], cx);
            return section(words::group(id), line, body, cx).into_any_element();
        }
        // A locked one has no choice to offer: one row with its value and
        // Locked beside it, as a locked switch's is.
        if state.badge == Some(Badge::Locked) {
            let body = group(vec![self.locked_radios(row, cx)], cx);
            return section(words::group(id), line, body, cx).into_any_element();
        }
        let head = heading(words::group(id), line, true, &state, cx);
        let inert = false;
        v_flex()
            .gap_3()
            .child(head)
            .when(!inert, |block| {
                block.child(self.radio_list(row, window, cx))
            })
            .when_some(state.problem, |block, problem| {
                block.child(problem_note(problem, cx))
            })
            .into_any_element()
    }

    /// `settings` as rows, boxed together, each radio setting in a block of
    /// its own, then `extra`, more rows the pane draws, in the last box.
    pub(crate) fn body(
        &self,
        settings: &[SettingId],
        extra: Vec<AnyElement>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let mut blocks: Vec<AnyElement> = Vec::new();
        let mut boxed: Vec<AnyElement> = Vec::new();
        for &id in settings {
            let Some(row) = self.row(id, cx) else {
                continue;
            };
            match control_of(id) {
                Control::Pane => {}
                // An inert radio setting is a disabled row with the others.
                Control::Radios if self.state(&row, cx).off == Some(Off::Inert) => {
                    boxed.push(self.setting(&row, window, cx));
                }
                Control::Radios => {
                    if !boxed.is_empty() {
                        blocks.push(group(std::mem::take(&mut boxed), cx).into_any_element());
                    }
                    blocks.push(self.radio_block(&row, window, cx));
                }
                _ => boxed.push(self.setting(&row, window, cx)),
            }
        }
        boxed.extend(extra);
        if !boxed.is_empty() {
            blocks.push(group(boxed, cx).into_any_element());
        }
        v_flex().gap_4().children(blocks).into_any_element()
    }

    /// `row` with its control in it.
    pub(crate) fn setting(&self, row: &RowModel, window: &Window, cx: &App) -> AnyElement {
        self.setting_over(row, None, window, cx)
    }

    /// [`Self::setting`] with `extra` under its words, such as a preview of
    /// what it changes.
    pub(crate) fn setting_over(
        &self,
        row: &RowModel,
        extra: Option<AnyElement>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let state = self.state(row, cx);
        let key = row.id.key();
        let control = div()
            .debug_selector(move || format!("control-{key}"))
            .child(self.control(row, window, cx))
            .into_any_element();
        setting_row_over(
            words::label(row.id),
            words::description(row.id).map(SharedString::from),
            control,
            &state,
            extra,
            cx,
        )
    }

    /// `row`'s control, as its kind says.
    fn control(&self, row: &RowModel, window: &Window, cx: &App) -> AnyElement {
        let off = row.off.is_some();
        match control_of(row.id) {
            Control::Segmented => self.choices(row, segmented, window, cx),
            Control::Switch => self.switch(row, off),
            Control::Picker => self.picker(row, off),
            Control::Stepper => self.stepper(row, off, cx),
            Control::Field => self.field(row, off),
            Control::List => list(row, cx),
            // Drawn as a row only while locked: the choice in effect.
            Control::Radios => chosen(row, cx),
            Control::Pane => div().into_any_element(),
        }
    }

    fn switch(&self, row: &RowModel, off: bool) -> AnyElement {
        let (id, config) = (row.id, self.config.clone());
        let on = if id == SettingId::ToolCallCollapse {
            row.text() == Some("expanded")
        } else {
            row.on()
        };
        Switch::new(id.key())
            .checked(on)
            .disabled(off)
            .on_click(move |checked: &bool, _, cx| {
                let value = if id == SettingId::ToolCallCollapse {
                    json!(if *checked { "expanded" } else { "collapsed" })
                } else {
                    Value::Bool(*checked)
                };
                config.update(cx, |config, cx| config.set(id, Some(value), cx));
            })
            .into_any_element()
    }

    fn picker(&self, row: &RowModel, off: bool) -> AnyElement {
        let id = row.id;
        let values = choices_of(id);
        let current = row.text().unwrap_or_default().to_owned();
        let shown = match words::option(id, &current) {
            "" => current.clone(),
            name => name.to_owned(),
        };
        let picks = values
            .iter()
            .filter(|value| offered(id, value) || **value == current)
            .map(|value| Pick {
                label: words::option(id, value).into(),
                detail: words::option_line(id, value).into(),
                checked: **value == current,
            })
            .collect();
        let offered: Vec<&'static str> = values
            .iter()
            .copied()
            .filter(|value| offered(id, value) || *value == current)
            .collect();
        let config = self.config.clone();
        picker(id.key(), shown, off, picks, move |index, _, cx| {
            if let Some(value) = offered.get(index) {
                let value = Some(json!(value));
                config.update(cx, |config, cx| config.set(id, value, cx));
            }
        })
        .into_any_element()
    }

    fn stepper(&self, row: &RowModel, off: bool, cx: &App) -> AnyElement {
        let id = row.id;
        let Some(Kind::Int { min, max }) = id.spec().map(|spec| spec.kind) else {
            return div().into_any_element();
        };
        let now = row.value.as_i64().unwrap_or(min).clamp(min, max);
        let step = |delta: i64, icon: IconName, name: &'static str, tooltip: &'static str| {
            let config = self.config.clone();
            let next = (now + delta).clamp(min, max);
            Button::new(SharedString::from(format!("{}-{name}", id.key())))
                .outline()
                .dense()
                .icon(icon)
                .tip(tooltip)
                .disabled(off || next == now)
                .on_click(move |_, _, cx| {
                    config.update(cx, |config, cx| config.set(id, Some(json!(next)), cx));
                })
        };
        let unit = (id == SettingId::TerminalScrollbackMb).then_some(" MB");
        h_flex()
            .gap_1()
            .child(step(-1, IconName::Minus, "less", words::LESS))
            .child(
                div()
                    .min_w(px(36.))
                    .flex()
                    .justify_center()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .when(off, |value| value.text_color(cx.theme().muted_foreground))
                    .child(format!("{now}{}", unit.unwrap_or_default())),
            )
            .child(step(1, IconName::Plus, "more", words::MORE))
            .into_any_element()
    }

    fn field(&self, row: &RowModel, off: bool) -> AnyElement {
        let Some(field) = self.fields.get(&row.id) else {
            return div().into_any_element();
        };
        div()
            .w(px(FIELD_WIDTH))
            .child(Input::new(field).dense().disabled(off))
            .into_any_element()
    }

    /// A radio setting's block: its label and badge, its radios, and what
    /// went wrong with it.
    fn radio_block(&self, row: &RowModel, window: &Window, cx: &App) -> AnyElement {
        let id = row.id;
        let state = self.state(row, cx);
        let inert = state.off == Some(Off::Inert);
        if state.badge == Some(Badge::Locked) {
            return group(vec![self.setting(row, window, cx)], cx).into_any_element();
        }
        let head = heading(words::label(id), words::description(id), false, &state, cx);
        v_flex()
            .gap_2()
            // The label line sits on the pane, the radios in their box.
            .child(head)
            .when(!inert, |block| block.child(self.radio_list(row, window, cx)))
            .when_some(state.problem, |block, problem| {
                block.child(problem_note(problem, cx))
            })
            .into_any_element()
    }

    /// A locked radio setting under its group's title, whose line already
    /// says what it is: its label, then its choice and Locked.
    fn locked_radios(&self, row: &RowModel, cx: &App) -> AnyElement {
        setting_row_over(
            words::label(row.id),
            None,
            chosen(row, cx),
            &self.state(row, cx),
            None,
            cx,
        )
    }

    /// `row`'s radios in their box.
    fn radio_list(&self, row: &RowModel, window: &Window, cx: &App) -> AnyElement {
        self.choices(row, radios, window, cx)
    }

    /// `row`'s choices drawn by `draw`: radios, or segments.
    fn choices(&self, row: &RowModel, draw: Draw, window: &Window, cx: &App) -> AnyElement {
        let id = row.id;
        let values: Vec<&'static str> = choices_of(id)
            .iter()
            .copied()
            .filter(|value| offered(id, value) || Some(*value) == row.text())
            .collect();
        let chosen = values.iter().position(|value| Some(*value) == row.text());
        let choices = values
            .iter()
            .map(|value| Choice {
                label: words::option(id, value).into(),
                detail: words::option_line(id, value).into(),
                enabled: true,
            })
            .collect();
        let Some(focus) = self.radios.get(&id) else {
            return div().into_any_element();
        };
        let config = self.config.clone();
        draw(
            Radios {
                id: id.key(),
                focus,
                chosen,
                locked: row.off.is_some(),
            },
            choices,
            Box::new(move |index, _, cx| {
                if let Some(value) = values.get(index) {
                    let value = Some(json!(value));
                    config.update(cx, |config, cx| config.set(id, value, cx));
                }
            }),
            window,
            cx,
        )
    }
}

/// What went wrong with a radio setting, under its box, on the words'
/// inset as the heading over the box is.
pub(crate) fn problem_note(problem: SharedString, cx: &App) -> AnyElement {
    note(problem, cx)
        .px(px(ensemblr_ui::space::CARD))
        .text_color(ensemblr_ui::theme::hues(cx).failed_text)
        .into_any_element()
}

/// How a list of choices is drawn: [`radios`] or [`segmented`].
type Draw = fn(Radios<'_>, Vec<Choice>, Choose, &Window, &App) -> AnyElement;

/// What a list of choices runs with the index chosen.
type Choose = Box<dyn Fn(usize, &mut Window, &mut App)>;

/// The values `id` takes, as the spec lists them.
pub(crate) fn choices_of(id: SettingId) -> &'static [&'static str] {
    match id.spec().map(|spec| spec.kind) {
        Some(Kind::Choice(values)) => values,
        _ => &[],
    }
}

/// Whether `value` is offered for `id`: the languages but System and
/// English stay selected if stored, never offered (phase 15 Q14).
fn offered(id: SettingId, value: &str) -> bool {
    !(id == SettingId::Language && matches!(value, "ru" | "el"))
}

/// A list setting's values as chips, or None.
fn list(row: &RowModel, cx: &App) -> AnyElement {
    let items: Vec<String> = row
        .value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map_or_else(|| item.to_string(), str::to_owned)
                })
                .collect()
        })
        .unwrap_or_default();
    if items.is_empty() {
        return div()
            .text_body()
            .text_color(cx.theme().muted_foreground)
            .child(words::NONE)
            .into_any_element();
    }
    chips(&items, cx).into_any_element()
}

/// What a field does when it loses the keyboard or gets ↵.
#[derive(Debug, PartialEq, Eq)]
enum BlurAction {
    /// The user edited it: save the text.
    Commit,
    /// Untouched, but the setting changed meanwhile: show the new text.
    Show(String),
    /// Untouched and still current.
    Nothing,
}

/// `value` is the field's text, `shown` what the form last showed in it and
/// `current` what the setting has now.
fn blur_action(value: &str, shown: &str, current: &str) -> BlurAction {
    if value != shown {
        BlurAction::Commit
    } else if current != value {
        BlurAction::Show(current.to_owned())
    } else {
        BlurAction::Nothing
    }
}

/// `id`'s value as a field shows it.
fn current_text(config: &Entity<ConfigModel>, id: SettingId, cx: &App) -> String {
    let config = config.read(cx);
    let pending = config.pending(id).map(|pending| pending.value);
    let value = match pending {
        Some(value) => value,
        None => config.snapshot().and_then(|snapshot| {
            snapshot
                .values
                .iter()
                .find(|resolved| resolved.id == id)
                .map(|resolved| resolved.value.clone())
        }),
    };
    value
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// Saves a field's `text` for `id`, unless it is what the setting has: an
/// empty optional field removes the key, so the default fills in.
fn commit_text(config: &Entity<ConfigModel>, id: SettingId, text: &str, cx: &mut App) {
    if current_text(config, id, cx) == text {
        return;
    }
    let optional = matches!(
        id.spec().map(|spec| spec.kind),
        Some(Kind::OptText | Kind::Uri)
    );
    let value = if text.is_empty() && optional {
        None
    } else {
        Some(Value::String(text.to_owned()))
    };
    config.update(cx, |config, cx| config.set(id, value, cx));
}

/// This computer's config model, where the start made one: phase 7's view
/// tests have none.
pub(crate) fn config_of(cx: &App) -> Option<Entity<ConfigModel>> {
    crate::state::prefs::Prefs::get(cx).map(|prefs| prefs.config.clone())
}

/// The view `make` builds with the config of the Environment `context`
/// edits; blank with no config to follow.
pub(crate) fn pane_view<V: gpui::Render>(
    context: &PaneContext,
    window: &mut Window,
    cx: &mut App,
    make: impl FnOnce(Entity<ConfigModel>, &mut Window, &mut Context<'_, V>) -> V,
) -> gpui::AnyView {
    let Some(config) = context.config.clone() else {
        return super::super::pane::Blank::view(cx);
    };
    cx.new(|cx| make(config, window, cx)).into()
}

/// A pane that is its form alone: Git, Experimental.
pub(crate) struct FormPane {
    form: Form,
}

impl std::fmt::Debug for FormPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormPane")
            .field("form", &self.form)
            .finish()
    }
}

impl FormPane {
    /// `pane`, as a view; blank with no config to follow.
    pub(crate) fn view(
        pane: Pane,
        context: &PaneContext,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui::AnyView {
        pane_view(context, window, cx, |config, window, cx| Self {
            form: Form::new(pane, config, window, cx),
        })
    }
}

impl gpui::Render for FormPane {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        stack(self.form.groups(&[], window, cx))
    }
}

/// A pane's sections, one under the other.
pub(crate) fn stack(sections: Vec<AnyElement>) -> gpui::Div {
    v_flex()
        .gap(px(ensemblr_ui::settings_parts::SECTION_GAP))
        .children(sections)
}

/// The name of `row`'s choice in effect, as a locked row shows it.
fn chosen(row: &RowModel, cx: &App) -> AnyElement {
    let value = row.text().unwrap_or_default();
    let name = match words::option(row.id, value) {
        "" => value.to_owned(),
        name => name.to_owned(),
    };
    div()
        .text_body()
        .text_color(cx.theme().muted_foreground)
        .child(name)
        .into_any_element()
}

#[cfg(test)]
mod blur_tests {
    use super::{BlurAction, blur_action};

    #[test]
    fn untouched_field_shows_a_change_made_meanwhile_instead_of_committing() {
        assert_eq!(
            blur_action("old", "old", "new"),
            BlurAction::Show("new".into())
        );
    }

    #[test]
    fn edited_field_commits() {
        assert_eq!(blur_action("typed", "old", "new"), BlurAction::Commit);
    }

    #[test]
    fn untouched_current_field_does_nothing() {
        assert_eq!(blur_action("same", "same", "same"), BlurAction::Nothing);
    }
}
