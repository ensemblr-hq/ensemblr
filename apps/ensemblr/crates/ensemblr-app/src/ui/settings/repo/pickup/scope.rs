//! "Issues from": the teams and projects every pickup of the repository
//! reads, those picked in the app by name, each list of the file with its chips
//! and Add menu, and the forge repository the daemon reads.

use ensemblr_client::PickupLinks;
use ensemblr_core::automation::pickup::PickupScope;
use ensemblr_core::integrations::LinkTracker;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{group, note, row};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{Page, PickupSection};
use crate::model::pickup;
use crate::model::pickup_choices::{Candidate, List, Sources, addable, chips};
use crate::strings::pickup as words;
use crate::ui::issue_links;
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

/// Whether `list` has a row: it names something or, while its tracker's links
/// aren't `picked` in the app, that has an account.
fn listed(list: List, picked: bool, sources: &Sources, scope: &PickupScope) -> bool {
    !list.of(scope).is_empty() || (!picked && list.tracker(sources).accounts > 0)
}

impl PickupSection {
    /// The scope card under its heading, when there is anything to scope.
    pub(super) fn scope(&self, page: &Page<'_>, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let sources = self.choices.read(cx).sources();
        let scope = shown(page);
        let mut rows: Vec<AnyElement> = Vec::new();
        for tracker in LinkTracker::ALL {
            let mut picks = page.list.links.iter().filter(|links| links.picked);
            let picked = picks.find(|links| links.tracker == tracker);
            rows.extend(picked.map(|links| self.picked_row(links, cx)));
            rows.extend(
                [List::LinearTeams, List::LinearProjects, List::KaneoProjects]
                    .into_iter()
                    .filter(|list| list.links() == tracker)
                    .filter(|list| listed(*list, picked.is_some(), sources, &scope))
                    .map(|list| Self::list_row(list, sources, &scope, page, cx)),
            );
        }
        rows.extend(self.forge_row(page, cx));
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

    /// The links of one tracker that the user picked in the app, which turning a
    /// pickup on approves.
    fn picked_row(&self, links: &PickupLinks, cx: &Context<'_, Self>) -> AnyElement {
        let tracker = links.tracker;
        let toggle = cx.listener(move |this, _, _, cx| {
            if !this.open_links.remove(&tracker) {
                this.open_links.insert(tracker);
            }
            cx.notify();
        });
        row(
            issue_links::source(tracker).name(),
            Some(words::FROM_APP.get().into()),
            div().into_any_element(),
            Some(issue_links::list(
                format!("pickup-links-{}", tracker.as_str()),
                std::slice::from_ref(links),
                self.open_links.contains(&tracker),
                toggle,
                cx,
            )),
            cx,
        )
    }

    /// One list: its name, the Add menu and its entries.
    fn list_row(
        list: List,
        sources: &Sources,
        scope: &PickupScope,
        page: &Page<'_>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let replaced = pickup::is_picked(page.list, list.links());
        let (label, hint) = match list {
            List::LinearTeams => (words::LINEAR_TEAMS, Some(words::LINEAR_TEAMS_HINT)),
            List::LinearProjects => (words::LINEAR_PROJECTS, Some(words::LINEAR_TEAMS_HINT)),
            List::KaneoProjects => (words::KANEO_PROJECTS, None),
        };
        let hint = hint.filter(|_| !replaced);
        let control = if page.writes.is_some() {
            Self::add_menu(list, sources, scope, page.pending, cx)
        } else {
            div().into_any_element()
        };
        let mut below = v_flex()
            .gap_1()
            .child(Self::entries(list, sources, scope, page, cx));
        if replaced {
            below = below.child(note(
                words::scope_picked(issue_links::source(list.links())),
                cx,
            ));
        }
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
        let (id, label) = match list {
            List::LinearTeams => ("pickup-add-team", words::ADD_TEAM),
            List::LinearProjects => ("pickup-add-project", words::ADD_LINEAR_PROJECT),
            List::KaneoProjects => ("pickup-add-kaneo", words::ADD_KANEO_PROJECT),
        };
        let section = cx.entity().downgrade();
        pick_button(
            Button::new(id).dense().outline().probe(id),
            label.get(),
            Anchor::TopRight,
            pending,
            offered,
            |_, candidate: &Candidate, _| {
                PickRow::new(candidate.label.clone(), candidate.detail.clone(), false)
            },
            move |candidate: &Candidate, _, cx| {
                let picked = candidate.value.clone();
                let _gone = section.update(cx, |this, cx| {
                    this.change_scope(list, cx, |entries| entries.push(picked));
                });
            },
        )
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
                List::LinearTeams if !scope.linear_projects.is_empty() => {
                    words::LINEAR_TEAMS_ALL.get().into()
                }
                List::LinearProjects => words::LINEAR_PROJECTS_ALL.get().into(),
                List::LinearTeams | List::KaneoProjects => {
                    words::scope_none(issue_links::source(list.links())).into()
                }
            };
            return note(text, cx).into_any_element();
        }
        let editable = page.writes.is_some();
        let pending = page.pending;
        h_flex()
            .flex_wrap()
            .pt_1()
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

    /// The forge's row: its name and the repository the daemon reads there,
    /// which turning a pickup on approves.
    fn forge_row(&self, page: &Page<'_>, cx: &App) -> Option<AnyElement> {
        let repository = issue_links::repository(page.list.repository.as_ref()?, cx)?;
        let settings = self.settings.read(cx);
        let project = settings.project()?;
        let app = settings.app().read(cx);
        let forge = app.store().project(project)?.forge.as_ref();
        let label = forge.map_or_else(
            || words::REPOSITORY.get().to_owned(),
            |info| info.forge.name().to_owned(),
        );
        Some(row(label, None, repository, None, cx))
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
