//! One automation's row: what it is, what it runs, its switch and one status
//! line with one button. The rest is in ⋯.

use ensemblr_core::automation::declaration::{Action, Automation, Shown};
use ensemblr_core::{AutomationName, Lifecycle, WorkspaceId};
use ensemblr_ui::commands::{command_chip, command_chip_clamped};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{disclosure, group, marked_row, note, section};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::switch::Switch;
use gpui_component::{ActiveTheme as _, Disableable as _, IconName, h_flex, v_flex};

use super::form::merged_of;
use super::{AutomationsPane, Kind, MenuRow, Seen, runs};
use crate::model::automation_machines::page::PageLine;
use crate::model::automations::rows::{Changes, Edit, Row, block as merged_block};
use crate::model::automations::status::{
    Aside, Away, Cause, Fix, Hold, Place, Status, last_known, status,
};
use crate::model::settings::{Pane, Route};
use crate::model::{View, automations::draft::Change};
use crate::state::repo_settings::SaveIn;
use crate::strings::automation_machines as machine_words;
use crate::strings::automations as automation_words;
use crate::strings::automations_page as words;
use crate::strings::pickup as pickup_words;
use crate::ui::destructive::menu_row;
use ensemblr_ui::dialog::{self, Question};
use ensemblr_ui::menu::Menu;
use gpui_component::button::ButtonVariant;

/// What an item of the ⋯ menu does.
type Run = dyn Fn(&mut AutomationsPane, &mut Window, &mut Context<'_, AutomationsPane>);

impl AutomationsPane {
    /// The section `title` of the rows that are pickups, or are commands;
    /// nothing when there are none.
    pub(super) fn section(
        &self,
        seen: &Seen,
        rows: &[Row<'_>],
        pickup: bool,
        title: &'static str,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let lines: Vec<AnyElement> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.pickup() == pickup)
            .map(|(index, row)| self.row(index, row, seen, cx))
            .collect();
        (!lines.is_empty()).then(|| section(title, None, group(lines, cx), cx).into_any_element())
    }

    /// One automation's row. While its status says nothing the page doesn't, it
    /// tells the last run known; with none, ⋯ stands beside the switch.
    fn row(&self, index: usize, row: &Row<'_>, seen: &Seen, cx: &Context<'_, Self>) -> AnyElement {
        let status = status_of(row, seen, cx);
        let also = status
            .also
            .as_ref()
            .map(|also| Self::aside(index, row, also, seen, cx));
        let above = status.also.as_ref().is_some_and(|also| also.cause.stops());
        let (before, after) = if above { (also, None) } else { (None, also) };
        let said = words::row_status(&status.cause).or_else(|| {
            let run = row.view.filter(|_| seen.known)?.latest.as_ref()?;
            words::row_status(&last_known(run, now(cx))?)
        });
        let switch = self.switch(index, row, seen, cx);
        let (line, control) = if let Some(said) = said {
            let line = Self::status_line(index, row, seen, (&status, said), cx);
            (Some(line), switch)
        } else {
            let more = Self::more(index, row, seen, &status, cx);
            let both = h_flex().items_center().gap_2().child(more).child(switch);
            (None, both.into_any_element())
        };
        let extra = v_flex()
            .gap_2()
            .child(self.declared(index, row, seen, cx))
            .children(differs(index, row, seen, cx))
            .children(before)
            .children(line)
            .children(after);
        marked_row(
            row.name.to_string(),
            None,
            None,
            control,
            Some(extra.into_any_element()),
            true,
            cx,
        )
    }

    /// The switch, off and saying why while it can't work.
    fn switch(&self, index: usize, row: &Row<'_>, seen: &Seen, cx: &App) -> AnyElement {
        let name = row.name;
        let on = seen.known && row.view.is_some_and(|view| view.state.runs());
        let why: Option<SharedString> = if row.view.is_none() {
            Some(
                words::status(&Cause::NotMerged {
                    workspace: seen
                        .workspace
                        .as_ref()
                        .map(|target| target.name.clone())
                        .unwrap_or_default(),
                })
                .into(),
            )
        } else {
            seen.runner
                .off
                .map(|off| machine_words::off(off, &seen.runner.name).into())
        };
        let shown: Option<Shown> = row
            .view
            .zip(seen.list.as_ref())
            .map(|(view, list)| list.shown_of(&view.action));
        let automations = self.automations.clone();
        let tip = why
            .clone()
            .unwrap_or_else(|| automation_words::switch_label(name.as_str()).into());
        let pending = self.automations.read(cx).pending() || seen.pending;
        div()
            .id(("automation-switch-tip", index))
            .tip(tip)
            .probe(format!("automation-switch-{index}"))
            .child(
                Switch::new(("automation-switch", index))
                    .checked(on)
                    .disabled(pending || why.is_some())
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

    /// `said`, the words of `status`, with its one button and ⋯.
    fn status_line(
        index: usize,
        row: &Row<'_>,
        seen: &Seen,
        (status, said): (&Status, String),
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let color = match &status.cause {
            Cause::Failed { .. } => ensemblr_ui::theme::hues(cx).failed_text,
            Cause::Ran { .. }
            | Cause::NeverRan { .. }
            | Cause::Off { blocked: None }
            | Cause::Away {
                why: Away::Unreachable,
                ..
            } => cx.theme().muted_foreground,
            Cause::Held(Hold::UnknownWork(_)) => cx.theme().foreground,
            cause if cause.stops() => cx.theme().warning,
            _ => cx.theme().foreground,
        };
        let fix = status
            .fix
            .as_ref()
            .filter(|fix| !offered_above(&seen.under.line, fix))
            .and_then(|fix| {
                let id = ("automation-fix", index);
                Self::fix_button(id, row, (&status.cause, fix), seen, cx)
            });
        let command = match &status.fix {
            Some(Fix::SignIn(command)) => Some(command.clone()),
            _ => None,
        };
        let line = h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_small()
                    .text_color(color)
                    .probe(format!("automation-status-{index}"))
                    .child(said),
            )
            .children(fix.map(|fix| div().flex_none().child(fix)))
            .child(
                div()
                    .flex_none()
                    .child(Self::more(index, row, seen, status, cx)),
            );
        v_flex()
            .gap_2()
            .child(line)
            .children(
                command.map(|command| command_chip(("automation-sign-in", index), command, cx)),
            )
            .into_any_element()
    }

    /// A problem that doesn't stop the row: one source's stands over the
    /// result in amber, anything else under it.
    fn aside(
        index: usize,
        row: &Row<'_>,
        aside: &Aside,
        seen: &Seen,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let fix = aside.fix.as_ref().and_then(|fix| {
            let id = ("automation-aside", index);
            Self::fix_button(id, row, (&aside.cause, fix), seen, cx)
        });
        let command = match &aside.fix {
            Some(Fix::SignIn(command)) => Some(command.clone()),
            _ => None,
        };
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .gap_2()
                    .child(
                        note(words::skipped(&aside.cause), cx)
                            .flex_1()
                            .min_w_0()
                            .when(aside.cause.stops(), |line| {
                                line.text_color(cx.theme().warning)
                            }),
                    )
                    .children(fix.map(|fix| div().flex_none().child(fix))),
            )
            .children(
                command
                    .map(|command| command_chip(("automation-aside-sign-in", index), command, cx)),
            )
            .into_any_element()
    }

    /// What the button of `fix`, which comes with `cause`, says; `None` for a
    /// fix that has none here, as the switch and the picker over the rows.
    fn fix_label(cause: &Cause, fix: &Fix, seen: &Seen) -> Option<SharedString> {
        let label = match (fix, cause) {
            (Fix::Install(_), Cause::CliMissing { tracker, .. }) if seen.runner_here => {
                return Some(words::install(*tracker).into());
            }
            (Fix::Connect(_), Cause::SignedOut { tracker, .. }) => {
                return Some(words::connect(*tracker).into());
            }
            (Fix::OpenWorkspace(_), _) => {
                let target = seen.workspace.as_ref();
                let name = target.map(|target| target.name.as_str());
                return Some(words::open(name.unwrap_or_default()).into());
            }
            (
                Fix::Switch
                | Fix::ChooseMachine
                | Fix::SignIn(_)
                | Fix::Install(_)
                | Fix::Connect(_),
                _,
            ) => return None,
            (Fix::GiveUp(_), _) => machine_words::STOP_WAITING,
            (Fix::NewWorkspace(_), _) => words::NEW_WORKSPACE,
            (Fix::LinkIssues, _) => words::LINK_ISSUES,
            (Fix::EditInIssues, _) => words::EDIT_IN_ISSUES,
            (Fix::Edit, _) => words::EDIT,
            (Fix::ShowRun, _) => words::SHOW_RUN,
            (Fix::RunNow, _) => automation_words::RUN_NOW,
        };
        Some(label.get().into())
    }

    /// The button that fixes the cause it comes with; `None` for a fix that
    /// isn't one, as the switch.
    fn fix_button(
        id: (&'static str, usize),
        row: &Row<'_>,
        (cause, fix): (&Cause, &Fix),
        seen: &Seen,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let label = Self::fix_label(cause, fix, seen)?;
        let busy = *fix == Fix::RunNow && seen.list.as_ref().is_some_and(|list| list.busy);
        let (name, pickup, fix) = (row.name, row.pickup(), fix.clone());
        let button = Button::new(id)
            .dense()
            .outline()
            .label(label)
            .disabled(busy || seen.pending)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.press(&fix, name, pickup, window, cx);
            }));
        let probe = format!("{}-{}", id.0, id.1);
        let wrapped = div().id((id.0, id.1 + 1000)).probe(probe).child(button);
        Some(if busy {
            wrapped
                .tip(automation_words::BUSY_TIP.get())
                .into_any_element()
        } else {
            wrapped.into_any_element()
        })
    }

    /// Does what the button of `fix` says.
    ///
    /// # Arguments
    ///
    /// * `fix` - The button's fix.
    /// * `name` - The row's automation.
    /// * `pickup` - Whether that is an Issue pickup.
    /// * `window` - The page's window.
    /// * `cx` - The page's context.
    fn press(
        &mut self,
        fix: &Fix,
        name: AutomationName,
        pickup: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let app = self.settings.read(cx).app().clone();
        match fix {
            Fix::Switch | Fix::ChooseMachine | Fix::SignIn(_) => {}
            Fix::OpenWorkspace(id) => {
                let id = *id;
                app.update(cx, |app, cx| app.select(id, cx));
            }
            Fix::GiveUp(waited) => self.ask_give_up(waited, window, cx),
            Fix::NewWorkspace(env) => self.new_workspace_on(*env, window, cx),
            Fix::Connect(env) => open_pane(&app, Pane::Integrations, Some(*env), cx),
            Fix::Install(env) => open_pane(&app, Pane::Git, Some(*env), cx),
            Fix::LinkIssues | Fix::EditInIssues => open_pane(&app, Pane::RepoIssues, None, cx),
            Fix::Edit => {
                let kind = if pickup { Kind::Pickup } else { Kind::Command };
                self.open_form(kind, Some(name), window, cx);
            }
            Fix::ShowRun => {
                runs::open(&self.settings, &self.automations, name, window, cx);
            }
            Fix::RunNow => self
                .automations
                .update(cx, |state, cx| state.run_now(name, cx)),
        }
    }

    /// ⋯: the runs, Edit, Remove, and Run now when a fix holds the button.
    fn more(
        index: usize,
        row: &Row<'_>,
        seen: &Seen,
        status: &Status,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let name = row.name;
        let kind = if row.pickup() {
            Kind::Pickup
        } else {
            Kind::Command
        };
        let removed = row.edit == Edit::Removed;
        let merged = row.view.is_some();
        let has_run = row.view.is_some_and(|view| view.latest.is_some());
        let can_run = seen.known
            && row.view.is_some_and(|view| view.state.runs())
            && status.fix != Some(Fix::RunNow)
            && seen.runner.off.is_none()
            && !seen.list.as_ref().is_some_and(|list| list.busy);
        let editable = row.edited.is_some() || (seen.workspace.is_none() && merged);
        let base = row.view.map(merged_block);
        let shown = Written {
            name,
            into: Self::save_in(seen),
            workspace: seen.workspace.as_ref().map(|target| target.name.clone()),
            holds: (!removed)
                .then(|| row.edited.cloned().or_else(|| base.clone()))
                .flatten(),
        };
        let pane = cx.entity().downgrade();
        Button::new(("automation-more", index))
            .dense()
            .ghost()
            .icon(IconName::Ellipsis)
            .tip(pickup_words::MORE.get())
            .probe(format!("automation-more-{index}"))
            .disabled(seen.pending)
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                let pane = pane.clone();
                let item = |label: &'static str, run: Box<Run>| {
                    let (pane, run) = (pane.clone(), std::rc::Rc::new(run));
                    MenuRow::new(label).on_click(move |_, window, cx| {
                        let (pane, run) = (pane.clone(), run.clone());
                        window.defer(cx, move |window, cx| {
                            let _gone = pane.update(cx, |this, cx| run(this, window, cx));
                        });
                    })
                };
                let mut items = Menu::new();
                if has_run {
                    items = items.row(item(
                        words::RUNS.get(),
                        Box::new(move |this, window, cx| {
                            runs::open(&this.settings, &this.automations, name, window, cx);
                        }),
                    ));
                }
                if can_run {
                    items = items.row(item(
                        automation_words::RUN_NOW.get(),
                        Box::new(move |this, _, cx| {
                            this.automations
                                .update(cx, |state, cx| state.run_now(name, cx));
                        }),
                    ));
                }
                if editable {
                    items = items.row(item(
                        words::EDIT.get(),
                        Box::new(move |this, window, cx| {
                            this.open_form(kind, Some(name), window, cx);
                        }),
                    ));
                }
                let shown = shown.clone();
                let last = if removed {
                    let base = base.clone();
                    item(
                        pickup_words::KEEP.get(),
                        Box::new(move |this, window, cx| {
                            if base.is_some() {
                                this.write_over(&shown, base.clone(), window, cx);
                            }
                        }),
                    )
                } else {
                    menu_row(item(
                        pickup_words::REMOVE.get(),
                        Box::new(move |_, window, cx| {
                            Self::ask_remove(shown.clone(), merged, window, cx);
                        }),
                    ))
                };
                items.row(last).build(menu, window, cx)
            })
            .into_any_element()
    }

    /// Asks before `shown`'s automation goes from its Workspace's file.
    pub(super) fn ask_remove(
        shown: Written,
        merged: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let this = cx.entity().downgrade();
        let handle = window.window_handle();
        let description = match &shown.workspace {
            Some(workspace) if merged => words::remove_body(workspace),
            Some(workspace) => pickup_words::remove_body(workspace, false),
            None => words::remove_body_new().to_owned(),
        };
        dialog::confirm(
            Question {
                title: pickup_words::remove_title(shown.name.as_str()).into(),
                description: description.into(),
                ok: pickup_words::REMOVE_OK.get().into(),
                variant: ButtonVariant::Danger,
            },
            move |cx| {
                let _gone = handle.update(cx, |_, window, cx| {
                    let _gone =
                        this.update(cx, |this, cx| this.write_over(&shown, None, window, cx));
                });
            },
            window,
            cx,
        );
    }

    /// Puts `block` in place of what the file held when `shown` was offered,
    /// or removes that when there is no `block`. A Workspace that went
    /// meanwhile, or a merged block that changed before one is made for it, is
    /// said, and nothing is written.
    pub(super) fn write_over(
        &mut self,
        shown: &Written,
        block: Option<Automation>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let refused: Option<SharedString> = match (shown.into, &shown.workspace) {
            (SaveIn::Workspace(id), Some(name)) if !self.still_live(id, cx) => {
                Some(words::target_gone(name).into())
            }
            (SaveIn::New, _)
                if merged_of(&self.automations, shown.name, cx).map(merged_block)
                    != shown.holds =>
            {
                Some(pickup_words::FILE_CHANGED.get().into())
            }
            _ => None,
        };
        if refused.is_some() {
            self.refused = refused;
            cx.notify();
            return;
        }
        let change = Change {
            name: shown.name,
            block,
            expected: shown.holds.clone(),
        };
        self.change(change, shown.into, window, cx);
    }

    /// Whether the Workspace `id` is live, as its Environment last said.
    fn still_live(&self, id: WorkspaceId, cx: &App) -> bool {
        let settings = self.settings.read(cx);
        let app = settings.app().read(cx);
        settings
            .project()
            .and_then(|project| app.store_for(app.project_key(project).env))
            .and_then(|store| store.workspace(id))
            .is_some_and(|summary| summary.lifecycle == Lifecycle::Live)
    }
}

/// Where ⋯ writes, as the row stood when the item was offered.
#[derive(Debug, Clone)]
pub(super) struct Written {
    pub(super) name: AutomationName,
    pub(super) into: SaveIn,
    /// What the Workspace written to is called; `None` for a new one.
    pub(super) workspace: Option<String>,
    /// The block its file held.
    pub(super) holds: Option<Automation>,
}

/// Whether the Runs on card has the button of `fix` already, so that a row
/// only says what is wrong.
const fn offered_above(line: &PageLine, fix: &Fix) -> bool {
    matches!(
        (line, fix),
        (
            PageLine::NotCloned { .. } | PageLine::NoRemote { .. },
            Fix::NewWorkspace(_)
        ) | (PageLine::StoppingUnreachable { .. }, Fix::GiveUp(_))
    )
}

/// What `row` says where it would run.
fn status_of(row: &Row<'_>, seen: &Seen, cx: &App) -> Status {
    let place = Place {
        runner: &seen.runner,
        list: seen.list.as_ref().filter(|_| seen.known),
        waiting: &seen.waiting,
        at_work: seen.at_work,
        forge_host: seen.forge_host.as_deref(),
        workspace: seen.workspace.as_ref(),
    };
    status(row, &place, now(cx))
}

/// Milliseconds since the Unix epoch.
fn now(cx: &App) -> i64 {
    i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX)
}

/// Shows the settings `pane`, keeping the Project, on `env` when one is named,
/// else on the Environment the page shown keeps for it.
pub(super) fn open_pane(
    app: &gpui::Entity<crate::state::app::AppState>,
    pane: Pane,
    env: Option<ensemblr_core::EnvironmentId>,
    cx: &mut App,
) {
    app.update(cx, |app, cx| {
        let kept = Route::opened_from(app.view(), pane);
        let env = env.or(kept.env);
        app.show(View::Settings(Route { env, ..kept }), cx);
    });
}

/// How many lines of a prompt or command a row that is on shows.
const LINES: usize = 3;

/// The characters a line of it holds at the narrowest window, or fewer.
const LINE_CHARS: usize = 72;

/// Whether `text` takes more than [`LINES`] lines at the narrowest window.
fn is_long(text: &str) -> bool {
    let lines = text
        .lines()
        .map(|line| line.chars().count().div_ceil(LINE_CHARS).max(1));
    lines.sum::<usize>() > LINES
}

impl AutomationsPane {
    /// What the block declares: how often it runs and what it runs, which is
    /// cut to [`LINES`] lines while it is on. Off or changed it shows whole,
    /// since turning it on approves it.
    fn declared(
        &self,
        index: usize,
        row: &Row<'_>,
        seen: &Seen,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (facts, text, batched) = facts_of(row);
        let on = seen.known && row.view.is_some_and(|view| view.state.runs());
        let (name, whole) = (row.name, self.whole.contains(&row.name));
        let folds = on && is_long(&text);
        let id = ("automation-declared", index);
        let chip = if folds {
            let lines = if whole { text.chars().count() } else { LINES };
            command_chip_clamped(id, text.clone(), text, lines, cx)
        } else {
            command_chip(id, text, cx)
        };
        let toggle = folds.then(|| {
            let label = if whole {
                words::SHOW_LESS
            } else {
                words::SHOW_ALL
            };
            let toggle = disclosure(("automation-whole", index), whole, label.get(), cx)
                .probe(format!("automation-whole-{index}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.whole.remove(&name) {
                        this.whole.insert(name);
                    }
                    cx.notify();
                }));
            h_flex().child(toggle)
        });
        v_flex()
            .gap_2()
            .child(note(facts, cx))
            .children(batched.then(|| note(pickup_words::BATCHED.get(), cx)))
            .child(v_flex().gap_1().child(chip).children(toggle))
            .into_any_element()
    }
}

/// How often `row` runs and for what, its prompt or command, and whether one
/// Session takes all its issues.
fn facts_of(row: &Row<'_>) -> (String, String, bool) {
    let every = automation_words::every(&row.shown.every.to_string());
    match &row.shown.action {
        Action::Pickup {
            issues,
            prompt,
            batch,
            ..
        } => (
            format!("{} · {every}", words::marked(issues)),
            prompt.clone(),
            *batch,
        ),
        Action::Command { command, timeout } => (
            format!(
                "{every} · {}",
                automation_words::timeout(&timeout.to_string())
            ),
            command.clone(),
            false,
        ),
    }
}

/// The pending change against the Base branch, after that branch merges.
fn differs(index: usize, row: &Row<'_>, seen: &Seen, cx: &App) -> Option<AnyElement> {
    let branch = seen.workspace.as_ref()?.branch.as_str();
    match &row.edit {
        Edit::Same | Edit::New => None,
        Edit::Removed => Some(note(pickup_words::removed(branch), cx).into_any_element()),
        Edit::Changed(changes) => Some(changed_keys(index, branch, changes, cx)),
    }
}

/// The keys the branch changes.
fn changed_keys(index: usize, branch: &str, changes: &Changes, cx: &App) -> AnyElement {
    let mut lines = v_flex()
        .gap_1()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .child(note(pickup_words::after_merge(branch), cx));
    if let Some(issues) = &changes.issues {
        lines = lines.child(note(words::marked(issues), cx));
    }
    if let Some(batch) = changes.batch {
        let said = if batch {
            pickup_words::BATCHED
        } else {
            pickup_words::UNBATCHED
        };
        lines = lines.child(note(said.get(), cx));
    }
    for (kind, text) in [("prompt", &changes.prompt), ("command", &changes.command)] {
        if let Some(text) = text {
            lines = lines.child(command_chip(
                SharedString::from(format!("automation-after-{kind}-{index}")),
                text.clone(),
                cx,
            ));
        }
    }
    let every = changes
        .every
        .map(|every| automation_words::every(&every.to_string()));
    let limit = changes
        .max_active
        .map(|limit| pickup_words::at_most(limit.get()));
    let timeout = changes
        .timeout
        .map(|timeout| automation_words::timeout(&timeout.to_string()));
    let facts: Vec<String> = every.into_iter().chain(limit).chain(timeout).collect();
    lines
        .children((!facts.is_empty()).then(|| note(facts.join(" · "), cx)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::is_long;

    #[test]
    fn a_text_is_long_past_three_lines_written_or_wrapped() {
        assert!(!is_long("one\ntwo\nthree"));
        assert!(is_long("one\ntwo\n\nfour"));
        assert!(!is_long(&"a".repeat(200)));
        assert!(is_long(&"a".repeat(300)));
    }
}
