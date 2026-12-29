//! The fields of the Add and Edit dialog, and the save place over its buttons.

use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::dialog;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, PickGroup, grouped_pick_button, picker};
use ensemblr_ui::settings_parts::note;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::input::{Input, InputState, Textarea};
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::row::open_pane;
use super::super::runs_on::{SOURCE_LINES, cut_names, names};
use super::{AutomationForm, workspace_name, writable};
use crate::model::automations::draft::{Field, Kind};
use crate::model::pickup_choices::{
    Links, Marker, MarkerGroup, Sources, marker_groups, marker_kind, missing,
};
use crate::model::settings::Pane;
use crate::state::repo_settings::SaveIn;
use crate::strings::automations_page as page_words;
use crate::strings::pickup as words;

impl AutomationForm {
    /// One field: its label, `control`, its problem once it was left, and
    /// `notes`.
    pub(super) fn field(
        &self,
        field: Field,
        label: &'static str,
        control: AnyElement,
        notes: Vec<AnyElement>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let problem = self
            .left
            .contains(&field)
            .then(|| self.draft(cx).problem(field, &self.taken(cx)))
            .flatten()
            .map(|problem| {
                div()
                    .text_small()
                    .text_color(ensemblr_ui::theme::hues(cx).failed_text)
                    .child(words::problem(problem))
            });
        v_flex()
            .gap_1()
            .child(div().text_body().child(label))
            .child(
                div()
                    .probe(format!("automation-field-{field:?}"))
                    .child(control),
            )
            .children(problem)
            .children(notes)
            .into_any_element()
    }

    /// The links the marker's menu reads statuses of: those in effect the
    /// daemon listed for the Project, none while there is no list.
    pub(in crate::ui::settings::repo::automations) fn links(&self, cx: &App) -> Links {
        let list = self.target.automations.read(cx).list();
        Links::of(list.map_or(&[][..], |list| &list.links))
    }

    /// The menu of the trackers' statuses and labels.
    fn choose(&self, sources: &Sources, cx: &Context<'_, Self>) -> AnyElement {
        let groups = marker_groups(sources, &self.links(cx));
        let names: Vec<String> = groups
            .iter()
            .flat_map(|group| group.markers.iter().map(|marker| marker.name.clone()))
            .collect();
        let chosen = self.marker.read(cx).value().to_string();
        let picks: Vec<PickGroup> = groups
            .iter()
            .map(|group| menu_group(group, &chosen))
            .collect();
        let marker = self.marker.clone();
        let form = cx.entity().downgrade();
        grouped_pick_button(
            Button::new("automation-marker-choose")
                .dense()
                .outline()
                .probe("automation-marker-choose")
                .label(words::CHOOSE.get()),
            false,
            picks,
            move |index, window, cx| {
                let Some(name) = names.get(index).cloned() else {
                    return;
                };
                marker.update(cx, |input, cx| input.set_value(name, window, cx));
                let _gone = form.update(cx, |form, cx| {
                    form.left.insert(Field::Marker);
                    cx.notify();
                });
            },
        )
        .into_any_element()
    }

    /// The ready status or label, typed or chosen.
    fn marker_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        let sources = self.target.choices.read(cx).sources();
        let links = self.links(cx);
        let control = h_flex()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.marker).dense()),
            )
            .child(self.choose(sources, cx))
            .into_any_element();
        let typed = self.marker.read(cx).value();
        let notes = missing(sources, &links, &typed)
            .iter()
            .map(|lack| note(words::missing(lack), cx).into_any_element())
            .collect();
        let kind = marker_kind(sources, &links);
        self.field(Field::Marker, words::marker_label(kind), control, notes, cx)
    }

    /// The fields of a pickup, after the name.
    pub(super) fn pickup_fields(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let marker = self.marker_field(cx);
        let prompt = self.field(
            Field::Prompt,
            words::FORM_PROMPT.get(),
            Textarea::new(&self.prompt).into_any_element(),
            vec![note(words::FORM_PROMPT_HINT.get(), cx).into_any_element()],
            cx,
        );
        let limit = h_flex()
            .gap_2()
            .child(
                div()
                    .w(gpui::px(72.))
                    .probe("automation-input-AtMost")
                    .child(Input::new(&self.at_most).dense()),
            )
            .child(note(
                if self.batch {
                    words::FORM_AT_MOST_UNIT_BATCHED.get()
                } else {
                    words::FORM_AT_MOST_UNIT.get()
                },
                cx,
            ))
            .into_any_element();
        let at_most = self.field(
            Field::AtMost,
            words::FORM_AT_MOST.get(),
            limit,
            Vec::new(),
            cx,
        );
        vec![
            marker,
            prompt,
            pair(self.every_field(cx), at_most),
            self.batch_field(cx),
        ]
    }

    /// The fields of a command, after the name.
    pub(super) fn command_fields(&self, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let command = self.field(
            Field::Command,
            page_words::FORM_COMMAND.get(),
            Textarea::new(&self.command).into_any_element(),
            Vec::new(),
            cx,
        );
        let timeout = self.field(
            Field::Timeout,
            page_words::FORM_TIMEOUT.get(),
            short_input("Timeout", &self.timeout),
            Vec::new(),
            cx,
        );
        vec![command, pair(self.every_field(cx), timeout)]
    }

    /// How often it runs.
    fn every_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        self.field(
            Field::Every,
            words::FORM_EVERY.get(),
            short_input("Every", &self.every),
            Vec::new(),
            cx,
        )
    }

    /// The switch that takes ready issues together.
    fn batch_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        let switch = Switch::new("automation-batch")
            .label(words::BATCHED.get())
            .checked(self.batch)
            .on_click(cx.listener(|this, on: &bool, _, cx| {
                this.batch = *on;
                cx.notify();
            }));
        h_flex()
            .flex_wrap()
            .gap_x_3()
            .gap_y_1()
            .child(div().probe("automation-batch").child(switch))
            .child(note(words::batch_help(), cx))
            .into_any_element()
    }

    /// Where a pickup's issues come from, or that nothing is linked, with the
    /// way to link some; nothing for a command, or before the list was read.
    pub(super) fn issues_from(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let list = self.target.automations.read(cx).list()?;
        if self.target.kind == Kind::Command {
            return None;
        }
        let from = |shown: fn(&str) -> String| {
            let mut sources: Vec<String> = list
                .links
                .iter()
                .filter_map(|links| {
                    let rows = links.rows.as_deref().filter(|rows| !rows.is_empty())?;
                    let names = names(rows, links.tracker);
                    Some(page_words::source(&shown(&names), links.tracker))
                })
                .collect();
            sources.extend(list.repository_name().map(str::to_owned));
            (!sources.is_empty()).then(|| page_words::form_issues_from(&sources.join(", ")))
        };
        if let Some((cut, whole)) = from(cut_names).zip(from(str::to_owned)) {
            let line = note(cut.clone(), cx)
                .id("automation-issues-from")
                .line_clamp(SOURCE_LINES)
                .text_ellipsis()
                .when(cut != whole, |line| line.tip(whole));
            return Some(line.into_any_element());
        }
        let link = Button::new("automation-link-issues")
            .probe("automation-link-issues")
            .dense()
            .outline()
            .label(page_words::LINK_ISSUES.get())
            .on_click(cx.listener(|this, _, window, cx| {
                dialog::dismiss(window, cx);
                let app = this.target.settings.read(cx).app().clone();
                open_pane(&app, Pane::RepoIssues, None, cx);
            }));
        let none = div()
            .text_small()
            .text_color(cx.theme().warning)
            .child(page_words::FORM_NO_SOURCE.get());
        Some(h_flex().gap_3().child(none).child(link).into_any_element())
    }

    /// Save in: the live Workspaces and a new one, over what happens next.
    pub(super) fn save_in_field(&self, cx: &Context<'_, Self>) -> AnyElement {
        let settings = self.target.settings.read(cx);
        let targets = writable(settings, cx);
        let chosen = self.save_in;
        let label = |choice| -> SharedString {
            match choice {
                SaveIn::New => page_words::FORM_NEW_WORKSPACE.get().into(),
                SaveIn::Workspace(id) => workspace_name(&targets, id).into(),
            }
        };
        let mut choices: Vec<SaveIn> = targets
            .iter()
            .map(|target| SaveIn::Workspace(target.id))
            .collect();
        choices.push(SaveIn::New);
        let picks = choices
            .iter()
            .map(|choice| Pick {
                label: label(*choice),
                detail: SharedString::default(),
                checked: *choice == chosen,
            })
            .collect();
        let form = cx.entity().downgrade();
        let picker = picker(
            "automation-save-in",
            label(chosen),
            false,
            picks,
            move |index, _, cx| {
                if let Some(choice) = choices.get(index).copied() {
                    let _gone = form.update(cx, |form, cx| {
                        form.save_in = choice;
                        cx.notify();
                    });
                }
            },
        );
        let next = div()
            .probe("automation-next")
            .child(note(self.next_line(cx), cx));
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_body().child(page_words::FORM_SAVE_IN.get()))
                    .child(div().probe("automation-save-in").child(picker)),
            )
            .child(next)
            .into_any_element()
    }
}

/// Two fields side by side.
fn pair(left: AnyElement, right: AnyElement) -> AnyElement {
    h_flex()
        .items_start()
        .gap_4()
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
        .into_any_element()
}

/// A narrow input, for a span.
fn short_input(name: &'static str, input: &Entity<InputState>) -> AnyElement {
    div()
        .w(gpui::px(120.))
        .probe(format!("automation-input-{name}"))
        .child(Input::new(input).dense())
        .into_any_element()
}

/// One tracker's part of the marker menu, with `chosen` checked.
fn menu_group(group: &MarkerGroup, chosen: &str) -> PickGroup {
    let heading = match group.source {
        IssueSource::Github => words::labels_group(Forge::Github),
        IssueSource::Gitlab => words::labels_group(Forge::Gitlab),
        source => source.name().to_owned(),
    };
    PickGroup {
        heading: Some(heading.into()),
        picks: group
            .markers
            .iter()
            .map(|marker| menu_pick(marker, chosen))
            .collect(),
        held: group
            .held
            .map(|held| SharedString::from(words::held(held, group.source))),
    }
}

/// One status or label of the menu.
fn menu_pick(marker: &Marker, chosen: &str) -> Pick {
    Pick {
        label: marker.name.clone().into(),
        detail: marker.keys.join(", ").into(),
        checked: marker.name == chosen.trim(),
    }
}
