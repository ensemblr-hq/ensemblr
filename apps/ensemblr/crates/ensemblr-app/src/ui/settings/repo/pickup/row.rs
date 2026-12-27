//! One pickup's row: its name and switch, the ready marker and the prompt in
//! full, how it stands, what the picked file changes, and its buttons.

use ensemblr_client::{ARCHIVE_CHECK_REASON, AutomationView};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_ui::commands::command_chip;
use ensemblr_ui::menu::{Menu, Row as MenuRow};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::pill::{Tone, pill};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{marked_row, note};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    Anchor, AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::{Page, PickupSection};
use crate::model::automations::compact_span;
use crate::model::pickup::{Changes, Edit, Pickup, Row};
use crate::strings::automations as automation_words;
use crate::strings::pickup as words;
use crate::ui::destructive::menu_row;
use crate::ui::settings::repo::automations::{held_off, next_run, run_availability, state_chip};

impl PickupSection {
    /// The row of one pickup; `index` names its controls.
    pub(super) fn row(
        &self,
        index: usize,
        row: &Row<'_>,
        page: &Page<'_>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let mut extra = v_flex()
            .gap_2()
            .child(declared(index, row, cx))
            .child(note(facts(row, page, cx), cx));
        let view = row.view.filter(|_| page.known);
        extra = extra
            .children(view.and_then(off_because).map(|why| note(why, cx)))
            .children(differs(index, row, page, cx))
            .child(self.buttons(index, row, page, cx));
        let chip = match row.view {
            Some(_) => view.and_then(|view| state_chip(view.state, cx)),
            None => Some(pill(Tone::Needs, words::NOT_MERGED.get(), cx).into_any_element()),
        };
        marked_row(
            row.name.to_string(),
            chip,
            None,
            self.switch(index, row, page, cx),
            Some(extra.into_any_element()),
            true,
            cx,
        )
    }

    /// The switch, on while the pickup runs. Turning it on approves what the
    /// row shows of the merged block and the links the scope card names; one that
    /// isn't merged can't be turned on.
    fn switch(&self, index: usize, row: &Row<'_>, page: &Page<'_>, cx: &App) -> AnyElement {
        let name = row.name;
        let on = page.known
            && row.view.is_some_and(|view| {
                matches!(view.state, AutomationState::On | AutomationState::Failing)
            });
        let why: Option<SharedString> = if row.view.is_none() {
            Some(words::SWITCH_NOT_MERGED.get().into())
        } else {
            self.automations
                .read(cx)
                .runner()
                .and_then(held_off)
                .map(SharedString::from)
        };
        let shown = row.view.map(|view| page.list.shown_of(&view.action));
        let automations = self.automations.clone();
        let tip = why
            .clone()
            .unwrap_or_else(|| automation_words::switch_label(name.as_str()).into());
        div()
            .id(("pickup-switch-tip", index))
            .tip(tip)
            .probe(format!("pickup-switch-{index}"))
            .child(
                Switch::new(("pickup-switch", index))
                    .checked(on)
                    .disabled(page.pending || why.is_some())
                    .on_click(move |checked: &bool, _, cx| {
                        let shown = shown.clone();
                        automations.update(cx, |state, cx| match shown {
                            Some(shown) if *checked => state.enable(name, shown, cx),
                            _ if !*checked => state.disable(name, cx),
                            _ => {}
                        });
                    }),
            )
            .into_any_element()
    }

    /// Show run and Run now, then Edit and the ⋯ menu.
    fn buttons(
        &self,
        index: usize,
        row: &Row<'_>,
        page: &Page<'_>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = row.name;
        let runs = row.view.filter(|_| page.known).map(|view| {
            let (enabled, tip) = run_availability(self.automations.read(cx), view);
            let show = view.latest.is_some().then(|| {
                Button::new(("pickup-run-show", index))
                    .probe(format!("pickup-run-show-{index}"))
                    .dense()
                    .outline()
                    .icon(IconName::FileText)
                    .label(words::SHOW_RUN)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.automations
                            .update(cx, |state, cx| state.show_log(name, cx));
                    }))
            });
            let run = Button::new(("pickup-run-now", index))
                .dense()
                .outline()
                .icon(IconName::Play)
                .label(automation_words::RUN_NOW)
                .disabled(!enabled || page.pending)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.automations
                        .update(cx, |state, cx| state.run_now(name, cx));
                }));
            h_flex().gap_2().children(show).child(
                div()
                    .id(("pickup-run-tip", index))
                    .tip(tip)
                    .probe(format!("pickup-run-now-{index}"))
                    .child(run),
            )
        });
        let edits = page.writes.is_some().then(|| {
            let edit = row.edited.is_some().then(|| {
                Button::new(("pickup-edit", index))
                    .probe(format!("pickup-edit-{index}"))
                    .dense()
                    .outline()
                    .label(words::EDIT)
                    .disabled(page.pending)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_form(Some(name), window, cx);
                    }))
            });
            h_flex()
                .gap_2()
                .children(edit)
                .child(Self::more(index, row, page, cx))
        });
        h_flex()
            .flex_wrap()
            .justify_between()
            .gap_2()
            .child(div().children(runs))
            .child(div().children(edits))
            .into_any_element()
    }

    /// The ⋯ menu: Remove, or Keep It for a block the file already removed.
    fn more(index: usize, row: &Row<'_>, page: &Page<'_>, cx: &Context<'_, Self>) -> AnyElement {
        let (name, removed) = (row.name, row.edit == Edit::Removed);
        let merged = row.view.is_some();
        let workspace = page
            .writes
            .as_ref()
            .map_or_else(String::new, |writes| writes.name.clone());
        let section = cx.entity().downgrade();
        Button::new(("pickup-more", index))
            .dense()
            .ghost()
            .icon(IconName::Ellipsis)
            .tip(words::MORE)
            .probe(format!("pickup-more-{index}"))
            .disabled(page.pending)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let (section, workspace) = (section.clone(), workspace.clone());
                let label = if removed { words::KEEP } else { words::REMOVE };
                let item = MenuRow::new(label.get()).on_click(move |_, window, cx| {
                    let (section, workspace) = (section.clone(), workspace.clone());
                    window.defer(cx, move |window, cx| {
                        let _gone = section.update(cx, |this, cx| {
                            if removed {
                                this.keep(name, cx);
                            } else {
                                PickupSection::ask_remove(name, &workspace, merged, window, cx);
                            }
                        });
                    });
                });
                let item = if removed { item } else { menu_row(item) };
                Menu::new().row(item).build(menu, window, cx)
            })
            .into_any_element()
    }
}

/// Why `view` is off though the user turned it on; `None` while it isn't.
fn off_because(view: &AutomationView) -> Option<String> {
    match view.state {
        AutomationState::Changed => Some(words::CHANGED.get().to_owned()),
        AutomationState::LinksChanged => Some(words::LINKS_CHANGED.get().to_owned()),
        AutomationState::RepositoryChanged => {
            let notices = view.pickup.iter().flat_map(|status| &status.notices);
            notices.into_iter().find_map(words::repository_changed)
        }
        _ => None,
    }
}

/// What the picked file changes beside the Base branch's text.
fn differs(index: usize, row: &Row<'_>, page: &Page<'_>, cx: &App) -> Option<AnyElement> {
    let branch = page.writes.as_ref().map(|writes| writes.branch.as_str())?;
    match &row.edit {
        Edit::Same | Edit::New => None,
        Edit::Removed => Some(note(words::removed(branch), cx).into_any_element()),
        Edit::Changed(changes) => Some(changed_keys(index, branch, changes, cx)),
    }
}

/// The ready marker and the prompt in full, as the row shows them.
fn declared(index: usize, row: &Row<'_>, cx: &App) -> AnyElement {
    let Some(pickup) = Pickup::of(row.shown) else {
        return div().into_any_element();
    };
    v_flex()
        .gap_2()
        .child(marked(pickup.issues, cx))
        .children(pickup.batch.then(|| {
            div()
                .probe(format!("pickup-batched-{index}"))
                .child(note(words::BATCHED.get(), cx))
        }))
        .child(command_chip(
            ("pickup-prompt", index),
            pickup.prompt.to_owned(),
            cx,
        ))
        .into_any_element()
}

/// The line naming the ready marker `issues`.
fn marked(issues: &str, cx: &App) -> AnyElement {
    h_flex()
        .flex_wrap()
        .gap_2()
        .child(note(words::MARKED.get(), cx))
        .child(
            div()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .child(issues.to_owned()),
        )
        .into_any_element()
}

/// The keys the Workspace's branch changes, under its own heading.
fn changed_keys(index: usize, branch: &str, changes: &Changes, cx: &App) -> AnyElement {
    let mut lines = v_flex()
        .gap_1()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .child(note(words::after_merge(branch), cx));
    if let Some(issues) = &changes.issues {
        lines = lines.child(marked(issues, cx));
    }
    if let Some(batch) = changes.batch {
        let said = if batch {
            words::BATCHED
        } else {
            words::UNBATCHED
        };
        lines = lines.child(note(said.get(), cx));
    }
    if let Some(prompt) = &changes.prompt {
        lines = lines.child(command_chip(
            ("pickup-prompt-after", index),
            prompt.clone(),
            cx,
        ));
    }
    let every = changes
        .every
        .map(|every| automation_words::every(&every.to_string()));
    let limit = changes.max_active.map(|limit| words::at_most(limit.get()));
    let facts: Vec<String> = every.into_iter().chain(limit).collect();
    lines
        .children((!facts.is_empty()).then(|| note(facts.join(" · "), cx)))
        .into_any_element()
}

/// How often the shown block runs; then, for a merged one the runner has
/// answered for, how many are at work while it is on, when the next run is
/// due and how the latest went.
fn facts(row: &Row<'_>, page: &Page<'_>, cx: &App) -> String {
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let mut facts = vec![automation_words::every(&row.shown.every.to_string())];
    if let Some(view) = row.view.filter(|_| page.known) {
        let on = matches!(view.state, AutomationState::On | AutomationState::Failing);
        facts.extend(
            view.pickup
                .as_ref()
                .filter(|_| on)
                .map(|status| words::at_work(page.at_work, status.limit.get())),
        );
        facts.extend(next_run(view, now));
        facts.push(latest(view, now));
    }
    facts.join(" · ")
}

/// How the latest run of `view` went, seen from `now`, or that none has.
fn latest(view: &AutomationView, now: i64) -> String {
    let Some(run) = &view.latest else {
        return automation_words::NEVER_RAN.get().to_owned();
    };
    let ago = compact_span(now - run.ended_at.or(run.started_at).unwrap_or(run.queued_at));
    match (&run.pickup, run.outcome) {
        (Some(_), ensemblr_client::RunOutcome::Succeeded)
            if run.reason.as_deref() == Some(ARCHIVE_CHECK_REASON) =>
        {
            words::checked(&ago)
        }
        (Some(report), ensemblr_client::RunOutcome::Succeeded) => words::latest(
            &ago,
            report.started.len(),
            report.left_out.len() + report.more_left_out as usize,
        ),
        _ => automation_words::latest_run(automation_words::outcome(run.outcome), &ago, None),
    }
}
