//! "Issues from": the teams and projects every pickup of the repository
//! reads, each list's chips and Add menu, and the forge repository.

use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::integrations::IssueSource;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{Pick, picker};
use ensemblr_ui::settings_parts::{code, group, note, row};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{Page, PickupSection};
use crate::model::pickup;
use crate::model::pickup_choices::{Candidate, List, Sources, addable, chips};
use crate::strings::pickup as words;
use crate::ui::settings::removable_chips::removable_chip;

/// The scope the card shows: the picked file's where it can be changed, else
/// what the Base branch says.
fn shown(page: &Page<'_>) -> PickupScope {
    page.edited()
        .map(|edited| &edited.scope)
        .or_else(|| pickup::merged_scope(page.list))
        .or_else(|| page.view.map(|view| &view.pickup.scope))
        .cloned()
        .unwrap_or_default()
}

/// Whether `list` has a row: its tracker has an account or it names something.
fn listed(list: List, sources: &Sources, scope: &PickupScope) -> bool {
    list.tracker(sources).accounts > 0 || !list.of(scope).is_empty()
}

impl PickupSection {
    /// The scope card under its heading, when there is anything to scope.
    pub(super) fn scope(&self, page: &Page<'_>, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let sources = self.choices.read(cx).sources();
        let scope = shown(page);
        let mut rows: Vec<AnyElement> =
            [List::LinearTeams, List::LinearProjects, List::KaneoProjects]
                .into_iter()
                .filter(|list| listed(*list, sources, &scope))
                .map(|list| Self::list_row(list, sources, &scope, page, cx))
                .collect();
        rows.extend(self.forge_row(cx));
        (!rows.is_empty()).then(|| {
            v_flex()
                .gap_2()
                .child(
                    div()
                        .px(gpui::px(ensemblr_ui::space::CARD))
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(words::SCOPE_TITLE.get()),
                )
                .child(group(rows, cx))
                .into_any_element()
        })
    }

    /// One list: its name, the Add menu and its entries.
    fn list_row(
        list: List,
        sources: &Sources,
        scope: &PickupScope,
        page: &Page<'_>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (label, hint) = match list {
            List::LinearTeams => (words::LINEAR_TEAMS, Some(words::LINEAR_TEAMS_HINT)),
            List::LinearProjects => (words::LINEAR_PROJECTS, None),
            List::KaneoProjects => (words::KANEO_PROJECTS, None),
        };
        let control = if page.writes.is_some() {
            Self::add_menu(list, sources, scope, page.pending, cx)
        } else {
            div().into_any_element()
        };
        let mut below = v_flex()
            .gap_1()
            .child(Self::entries(list, sources, scope, page, cx));
        let merged = pickup::merged_scope(page.list);
        if let Some(merged) = merged.filter(|merged| list.of(merged) != list.of(scope)) {
            below = below.child(note(merged_line(list, sources, merged), cx));
        }
        row(
            label.get(),
            hint.map(|hint| hint.get().into()),
            control,
            Some(below.into_any_element()),
            cx,
        )
    }

    /// Add team or Add project: what the list doesn't name yet.
    fn add_menu(
        list: List,
        sources: &Sources,
        scope: &PickupScope,
        pending: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let offered = addable(list, sources, scope);
        let picks: Vec<Pick> = offered
            .iter()
            .map(|candidate| Pick {
                label: candidate.label.clone().into(),
                detail: candidate.detail.clone().into(),
                checked: false,
            })
            .collect();
        let (id, label) = match list {
            List::LinearTeams => ("pickup-add-team", words::ADD_TEAM),
            List::LinearProjects => ("pickup-add-project", words::ADD_LINEAR_PROJECT),
            List::KaneoProjects => ("pickup-add-kaneo", words::ADD_KANEO_PROJECT),
        };
        let section = cx.entity().downgrade();
        picker(id, label.get(), pending, picks, move |index, _, cx| {
            let Some(picked) = offered
                .get(index)
                .map(|candidate: &Candidate| candidate.value.clone())
            else {
                return;
            };
            let _gone = section.update(cx, |this, cx| {
                this.change_scope(list, cx, |entries| {
                    entries.push(picked);
                });
            });
        })
        .into_any_element()
    }

    /// The entries as chips, or what an empty list means.
    fn entries(
        list: List,
        sources: &Sources,
        scope: &PickupScope,
        page: &Page<'_>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let chips = chips(list, sources, scope);
        if chips.is_empty() {
            let text: SharedString = match list {
                List::LinearTeams => words::scope_none(IssueSource::Linear).into(),
                List::LinearProjects => words::LINEAR_PROJECTS_ALL.get().into(),
                List::KaneoProjects => words::scope_none(IssueSource::Kaneo).into(),
            };
            return note(text, cx).into_any_element();
        }
        let editable = page.writes.is_some();
        let pending = page.pending;
        h_flex()
            .flex_wrap()
            .gap_2()
            .children(chips.into_iter().enumerate().map(|(at, chip)| {
                let unknown = chip.unknown;
                let body = div()
                    .id(SharedString::from(format!("pickup-chip-{list:?}-{at}")))
                    .text_small()
                    .py_1()
                    .pr_1()
                    .child(chip.label.clone());
                let body = if unknown {
                    body.text_color(cx.theme().muted_foreground)
                        .tip(words::UNKNOWN)
                } else {
                    body.text_color(cx.theme().secondary_foreground)
                };
                if !editable {
                    return div()
                        .pl_2()
                        .pr_1()
                        .rounded(cx.theme().radius * 0.5)
                        .border_1()
                        .border_color(cx.theme().border)
                        .bg(cx.theme().secondary)
                        .child(body);
                }
                let section = cx.entity().downgrade();
                removable_chip(
                    SharedString::from(format!("pickup-chip-remove-{list:?}-{at}")),
                    body,
                    words::remove_tip(&chip.label),
                    pending,
                    move |_, _, cx| {
                        let _gone = section.update(cx, |this, cx| {
                            this.change_scope(list, cx, |entries| {
                                if at < entries.len() {
                                    entries.remove(at);
                                }
                            });
                        });
                    },
                    cx,
                )
                .probe(format!("pickup-chip-{list:?}-{at}"))
            }))
            .into_any_element()
    }

    /// Writes the picked file's `list` as `change` leaves it.
    pub(super) fn change_scope(
        &mut self,
        list: List,
        cx: &mut Context<'_, Self>,
        change: impl FnOnce(&mut Vec<String>),
    ) {
        let next = self.settings.read(cx).view().map(|view| {
            let mut entries = list.of(&view.pickup.scope).to_vec();
            change(&mut entries);
            ensemblr_core::automation::pickup::PickupSettings {
                pickups: view.pickup.pickups.clone(),
                scope: list.replaced(&view.pickup.scope, entries),
            }
        });
        if let Some(next) = next {
            self.write(next, cx);
        }
    }

    /// The forge's row: its name and the repository, when the Project has one.
    fn forge_row(&self, cx: &App) -> Option<AnyElement> {
        let settings = self.settings.read(cx);
        let project = settings.project()?;
        let info = settings
            .app()
            .read(cx)
            .store()
            .project(project)?
            .forge
            .clone()?;
        let repository = code(format!("{}/{}", info.host, info.path), cx).into_any_element();
        Some(row(info.forge.name(), None, repository, None, cx))
    }
}

/// What the Base branch names in `list`, in words.
fn merged_line(list: List, sources: &Sources, merged: &PickupScope) -> String {
    let labels: Vec<String> = chips(list, sources, merged)
        .into_iter()
        .map(|chip| chip.label)
        .collect();
    if labels.is_empty() {
        words::MERGED_NONE.get().to_owned()
    } else {
        words::scope_merged(&labels.join(", "))
    }
}
