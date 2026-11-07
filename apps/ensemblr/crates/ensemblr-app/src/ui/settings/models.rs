//! Models: the model and thinking level new Sessions and Reviews open on,
//! which models the pickers hide (virtualized), and delegation (phase 15
//! §1.2, Builder C).

use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::collections::BTreeSet;
use std::ops::Range;

use ensemblr_core::ThinkingLevel;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::config::spec::SettingId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::section;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, UniformListScrollHandle, Window, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};
use serde_json::{Value, json};

use super::pane::PaneContext;
use super::row::form::{Form, pane_view, stack};
use super::row::setting_row;
use crate::model::settings::Pane;
use crate::model::settings::panes::GroupId;
use crate::state::config::ConfigModel;
use crate::strings::settings_rows as rows;
use crate::strings::settings_rows::models as words;

/// A row of the visibility list (the design language, §3.4).
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::ROW;

/// The list's box at its tallest; it scrolls inside.
const LIST_HEIGHT: f32 = 360.;

/// The pane.
pub(super) fn pane(context: &PaneContext, window: &mut Window, cx: &mut App) -> AnyView {
    let _ = context;
    pane_view(window, cx, |config, window, cx| {
        config.update(cx, ConfigModel::load_catalogue);
        ModelsPane::new(config, window, cx)
    })
}

/// One line of the visibility list: a provider's heading or one model.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Line {
    /// A provider, the models of it the filter shows, and whether every
    /// one of those is hidden: Hide all and Show all act on them alone.
    Provider {
        name: String,
        ids: Vec<String>,
        hidden: bool,
    },
    /// A model, and whether it is hidden.
    Model {
        id: String,
        name: String,
        hidden: bool,
    },
}

/// The visibility list's lines for `filter`, from `catalogue` and the ids
/// `hidden`: a provider's heading, then its models that match.
fn lines(catalogue: &Catalogue, hidden: &BTreeSet<String>, filter: &str) -> Vec<Line> {
    let filter = filter.trim().to_lowercase();
    let matches = |model: &ModelEntry| {
        filter.is_empty()
            || model.display_name.to_lowercase().contains(&filter)
            || model.id.to_lowercase().contains(&filter)
    };
    let mut lines = Vec::new();
    for group in &catalogue.groups {
        let models: Vec<&ModelEntry> = group.models.iter().filter(|model| matches(model)).collect();
        if models.is_empty() {
            continue;
        }
        lines.push(Line::Provider {
            name: group.provider.clone(),
            ids: models.iter().map(|model| model.id.clone()).collect(),
            hidden: models.iter().all(|model| hidden.contains(&model.id)),
        });
        lines.extend(models.into_iter().map(|model| Line::Model {
            id: model.id.clone(),
            name: model.display_name.clone(),
            hidden: hidden.contains(&model.id),
        }));
    }
    lines
}

/// What a picker shows for the model `id`: its name in the whole
/// catalogue, whatever Visibility's filter or hidden list leave out, else
/// the id itself, for a model the catalogue doesn't list.
fn display_name(catalogue: &Catalogue, id: &str) -> String {
    catalogue
        .groups
        .iter()
        .flat_map(|group| group.models.iter())
        .find(|model| model.id == id)
        .map_or_else(|| id.to_owned(), |model| model.display_name.clone())
}

/// The hidden list with `ids` hidden (`hide`) or shown, unless that would
/// hide every model: at least one stays (Ensemblr 0.2's guide 11).
fn toggled(
    catalogue: &Catalogue,
    hidden: &BTreeSet<String>,
    ids: &[String],
    hide: bool,
) -> Option<BTreeSet<String>> {
    let mut next = hidden.clone();
    for id in ids {
        if hide {
            next.insert(id.clone());
        } else {
            next.remove(id);
        }
    }
    let visible = catalogue
        .groups
        .iter()
        .flat_map(|group| &group.models)
        .any(|model| !next.contains(&model.id));
    visible.then_some(next)
}

/// Models, while it shows.
struct ModelsPane {
    form: Form,
    filter: Entity<InputState>,
    scroll: UniformListScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for ModelsPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelsPane").finish_non_exhaustive()
    }
}

/// The filter a scene opens the pane with.
#[cfg(any(test, feature = "ui-snapshots"))]
#[derive(Debug, Clone, Default)]
pub(crate) struct StartFilter(pub(crate) String);

#[cfg(any(test, feature = "ui-snapshots"))]
impl gpui::Global for StartFilter {}

impl ModelsPane {
    fn new(config: Entity<ConfigModel>, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        #[cfg(any(test, feature = "ui-snapshots"))]
        let start = cx
            .try_global::<StartFilter>()
            .map(|start| start.0.clone())
            .unwrap_or_default();
        #[cfg(not(any(test, feature = "ui-snapshots")))]
        let start = String::new();
        let filter = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(words::FILTER)
                .default_value(start)
        });
        let changes = cx.subscribe(&filter, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            form: Form::new(Pane::Models, config, window, cx),
            filter,
            scroll: UniformListScrollHandle::new(),
            _subscriptions: vec![changes],
        }
    }

    fn config(&self) -> &Entity<ConfigModel> {
        self.form.config()
    }

    /// The ids hidden now.
    fn hidden(&self, cx: &App) -> BTreeSet<String> {
        self.form
            .row(SettingId::HiddenModels, cx)
            .and_then(|row| row.value.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|id| id.as_str().map(str::to_owned))
            .collect()
    }

    /// A model picker's row for `id`, `none` naming its `null`.
    fn model_row(&self, id: SettingId, none: &'static str, cx: &App) -> AnyElement {
        let Some(row) = self.form.row(id, cx) else {
            return div().into_any_element();
        };
        let config = self.config().read(cx);
        let hidden = self.hidden(cx);
        let current = row.text().map(str::to_owned);
        let catalogue = config.catalogue().cloned().unwrap_or_default();
        let shown = current.as_ref().map_or_else(
            || none.to_owned(),
            |current| display_name(&catalogue, current),
        );
        // The composer's picker's groups, names and checks (r6), with
        // `none` first and hidden models left out.
        let listed = |model: &ModelEntry| {
            !hidden.contains(&model.id) || current.as_deref() == Some(model.id.as_str())
        };
        let picks = crate::ui::model_picks::model_picks(
            &catalogue,
            &crate::ui::model_picks::Offer {
                current: current.as_deref(),
                none: Some(Pick {
                    label: none.into(),
                    detail: words::NONE_LINE.into(),
                    checked: current.is_none(),
                }),
                listed: &listed,
                held: &|_| None,
            },
        );
        let ids: Vec<Option<String>> = picks
            .models
            .iter()
            .map(|model| model.as_ref().map(|model| model.id.clone()))
            .collect();
        let config = self.config().clone();
        let control = ensemblr_ui::settings_parts::choices::grouped_picker(
            id.key(),
            shown,
            row.off.is_some(),
            picks.groups,
            move |index, _, cx| {
                if let Some(choice) = ids.get(index) {
                    let value = choice.clone().map(Value::String);
                    config.update(cx, |config, cx| config.set(id, value, cx));
                }
            },
        )
        .into_any_element();
        setting_row(
            rows::label(id),
            None,
            control,
            &self.form.state(&row, cx),
            cx,
        )
    }

    /// A thinking picker's row for `id`, its levels the model `model`'s.
    fn thinking_row(&self, id: SettingId, model: SettingId, cx: &App) -> AnyElement {
        let Some(row) = self.form.row(id, cx) else {
            return div().into_any_element();
        };
        let chosen = self
            .form
            .row(model, cx)
            .and_then(|row| row.text().map(str::to_owned));
        let levels: Vec<ThinkingLevel> = self
            .config()
            .read(cx)
            .catalogue()
            .and_then(|catalogue| {
                let models = catalogue
                    .groups
                    .iter()
                    .flat_map(|group| group.models.iter());
                let mut models = models;
                match &chosen {
                    Some(chosen) => models.find(|entry| &entry.id == chosen),
                    None => models.find(|entry| entry.is_default),
                }
                .map(|entry| entry.levels.clone())
            })
            .unwrap_or_else(|| ThinkingLevel::ALL.to_vec());
        let current = row.text().map(str::to_owned);
        let shown = current
            .as_deref()
            .map_or(words::MODEL_DEFAULT, words::level_of);
        let mut picks = vec![Pick {
            label: words::MODEL_DEFAULT.into(),
            detail: words::MODEL_DEFAULT_LINE.into(),
            checked: current.is_none(),
        }];
        picks.extend(levels.iter().map(|level| Pick {
            label: words::level(*level).into(),
            detail: SharedString::default(),
            checked: current.as_deref() == Some(level.word()),
        }));
        let values: Vec<Option<&'static str>> = std::iter::once(None)
            .chain(levels.iter().map(|level| Some(level.word())))
            .collect();
        let config = self.config().clone();
        let control = picker(
            id.key(),
            shown,
            row.off.is_some(),
            picks,
            move |index, _, cx| {
                if let Some(choice) = values.get(index) {
                    let value = choice.map(|level| json!(level));
                    config.update(cx, |config, cx| config.set(id, value, cx));
                }
            },
        )
        .into_any_element();
        setting_row(
            rows::label(id),
            None,
            control,
            &self.form.state(&row, cx),
            cx,
        )
    }

    /// A group of a model and its thinking level.
    fn pair(
        &self,
        group: GroupId,
        model: SettingId,
        level: SettingId,
        none: &'static str,
        cx: &App,
    ) -> AnyElement {
        let body = ensemblr_ui::settings_parts::group(
            vec![
                self.model_row(model, none, cx),
                self.thinking_row(level, model, cx),
            ],
            cx,
        );
        section(rows::group(group), None, body, cx).into_any_element()
    }

    /// Visibility: the filter, then every model, virtualized.
    fn visibility(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let config = self.config().read(cx);
        let Some(catalogue) = config.catalogue() else {
            let loading = div()
                .px_4()
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::LOADING);
            return section(
                rows::group(GroupId::Visibility),
                rows::group_line(GroupId::Visibility),
                ensemblr_ui::settings_parts::group(vec![loading.into_any_element()], cx),
                cx,
            )
            .into_any_element();
        };
        let off = self
            .form
            .row(SettingId::HiddenModels, cx)
            .is_none_or(|row| row.off.is_some());
        let filter = self.filter.read(cx).value().to_string();
        let total = lines(catalogue, &self.hidden(cx), &filter).len();
        let height =
            (ROW_HEIGHT * f32::from(u16::try_from(total).unwrap_or(u16::MAX))).min(LIST_HEIGHT);
        let list = uniform_list(
            "models-visibility",
            total,
            cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
                this.lines_in(range, off, cx)
            }),
        )
        .track_scroll(&self.scroll)
        .h(px(height.max(ROW_HEIGHT)));
        let empty = (total == 0).then(|| {
            div()
                .px_4()
                .py_2()
                .text_body()
                .text_color(cx.theme().muted_foreground)
                .child(words::no_match(&filter))
        });
        let body = v_flex()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .p_2()
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Input::new(&self.filter)
                            .dense()
                            .cleanable(true)
                            .prefix(Icon::new(IconName::Search).small()),
                    ),
            )
            .children(empty)
            .when(total > 0, |body| {
                body.child(div().px_1().py_1().child(list))
            });
        section(
            rows::group(GroupId::Visibility),
            rows::group_line(GroupId::Visibility),
            body,
            cx,
        )
        .into_any_element()
    }

    /// The list's lines in `range`.
    fn lines_in(
        &self,
        range: Range<usize>,
        off: bool,
        cx: &mut Context<'_, Self>,
    ) -> Vec<AnyElement> {
        let config = self.config().read(cx);
        let Some(catalogue) = config.catalogue().cloned() else {
            return Vec::new();
        };
        let hidden = self.hidden(cx);
        let filter = self.filter.read(cx).value().to_string();
        let lines = lines(&catalogue, &hidden, &filter);
        range
            .filter_map(|index| lines.get(index).cloned().map(|line| (index, line)))
            .map(|(index, line)| self.line(index, line, &catalogue, &hidden, off, cx))
            .collect()
    }

    /// One line: a provider with Hide all or Show all, or a model's box.
    fn line(
        &self,
        index: usize,
        line: Line,
        catalogue: &Catalogue,
        hidden: &BTreeSet<String>,
        off: bool,
        cx: &App,
    ) -> AnyElement {
        let config = self.config().clone();
        let set = move |next: BTreeSet<String>, cx: &mut App| {
            let value = Some(Value::Array(next.into_iter().map(Value::String).collect()));
            config.update(cx, |config, cx| {
                config.set(SettingId::HiddenModels, value, cx);
            });
        };
        let row = h_flex()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px_2()
            .gap_2()
            .rounded_md();
        match line {
            Line::Provider {
                name,
                ids,
                hidden: all,
            } => {
                let next = toggled(catalogue, hidden, &ids, !all);
                row.child(
                    div()
                        .flex_1()
                        .text_small()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(cx.theme().muted_foreground)
                        .child(words::provider(&name)),
                )
                .child(
                    Button::new(ElementId::from(("models-provider", index)))
                        .ghost()
                        .dense()
                        .label(if all {
                            words::SHOW_ALL
                        } else {
                            words::HIDE_ALL
                        })
                        .disabled(off || next.is_none())
                        .when(next.is_none() && !off, |button| {
                            button.tip(words::LAST_MODEL)
                        })
                        .on_click(move |_, _, cx| {
                            if let Some(next) = next.clone() {
                                set(next, cx);
                            }
                        }),
                )
                .into_any_element()
            }
            Line::Model {
                id,
                name,
                hidden: is_hidden,
            } => {
                let next = toggled(catalogue, hidden, std::slice::from_ref(&id), !is_hidden);
                let last = next.is_none() && !off;
                // The box fills the line up to the id, so a click on the
                // name or the space beside it toggles, as the hover says.
                let check = Checkbox::new(ElementId::from(("models-model", index)))
                    .flex_1()
                    .checked(!is_hidden)
                    .disabled(off || next.is_none())
                    .label(name)
                    .on_click(move |_, _, cx| {
                        if let Some(next) = next.clone() {
                            set(next, cx);
                        }
                    });
                row.hover(|style| style.bg(Fill::Quiet.color(cx)))
                    .child(if last {
                        div()
                            .id(ElementId::from(("models-last", index)))
                            .flex_1()
                            .child(check)
                            .tip(words::LAST_MODEL)
                            .into_any_element()
                    } else {
                        check.into_any_element()
                    })
                    .child(
                        div()
                            .text_small()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(cx.theme().muted_foreground)
                            .child(id),
                    )
                    .into_any_element()
            }
        }
    }
}

impl Render for ModelsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let sessions = self.pair(
            GroupId::NewSessions,
            SettingId::DefaultModel,
            SettingId::DefaultThinkingLevel,
            words::HARNESS_DEFAULT,
            cx,
        );
        let review = self.pair(
            GroupId::Review,
            SettingId::ReviewModel,
            SettingId::ReviewThinkingLevel,
            words::SAME_AS_NEW,
            cx,
        );
        let visibility = self.visibility(cx);
        let delegation = self.form.group(GroupId::Delegation, window, cx);
        stack(vec![sessions, review, visibility, delegation])
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use ensemblr_core::HarnessId;
    use ensemblr_core::catalogue::{Catalogue, ModelEntry};

    use super::{Line, display_name, lines, toggled};

    fn model(id: &str, provider: &str) -> ModelEntry {
        ModelEntry {
            id: id.to_owned(),
            harness: HarnessId::Pi,
            provider: provider.to_owned(),
            display_name: id.to_uppercase(),
            levels: Vec::new(),
            default_level: None,
            is_default: false,
            context_window: None,
        }
    }

    fn catalogue() -> Catalogue {
        Catalogue::of([
            model("sonnet", "anthropic"),
            model("opus", "anthropic"),
            model("gpt", "openai"),
        ])
    }

    #[test]
    fn the_filter_keeps_a_providers_heading_over_its_matches() {
        let lines = lines(&catalogue(), &BTreeSet::new(), "son");
        assert_eq!(
            lines,
            [
                Line::Provider {
                    name: "anthropic".to_owned(),
                    ids: vec!["sonnet".to_owned()],
                    hidden: false
                },
                Line::Model {
                    id: "sonnet".to_owned(),
                    name: "SONNET".to_owned(),
                    hidden: false
                },
            ]
        );
    }

    #[test]
    fn a_picker_names_its_model_from_the_whole_catalogue_whatever_visibility_hides() {
        // Visibility's filter shows only Sonnet and hides Opus; the
        // picker still names Opus.
        assert_eq!(display_name(&catalogue(), "opus"), "OPUS");
        assert_eq!(display_name(&catalogue(), "gone"), "gone");
    }

    #[test]
    fn at_least_one_model_stays_visible() {
        let catalogue = catalogue();
        let hidden: BTreeSet<String> = ["sonnet", "opus"].map(str::to_owned).into();
        assert!(toggled(&catalogue, &hidden, &["gpt".to_owned()], true).is_none());
        let shown = toggled(&catalogue, &hidden, &["opus".to_owned()], false);
        assert_eq!(shown, Some(["sonnet".to_owned()].into()));
    }

    #[test]
    fn hide_all_under_a_filter_acts_on_the_models_it_shows() {
        let lines = lines(&catalogue(), &["sonnet".to_owned()].into(), "son");
        let Some(Line::Provider { ids, hidden, .. }) = lines.first() else {
            panic!("no provider line: {lines:?}");
        };
        // Only Sonnet shows, and it is hidden: the heading offers Show all
        // for Sonnet alone, never Opus.
        assert_eq!(ids, &["sonnet".to_owned()]);
        assert!(hidden);
    }
}
