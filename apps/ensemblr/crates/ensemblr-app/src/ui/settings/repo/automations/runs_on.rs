//! The card over the lists: where this repository's automations run, the one
//! line that says what stands in the way, and where its issues come from.

use ensemblr_client::integrations::LinkRow;
use ensemblr_client::{PickupLinks, PickupRepository};
use ensemblr_core::EnvironmentId;
use ensemblr_core::integrations::LinkTracker;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::choices::{PickRow, pick_button};
use ensemblr_ui::settings_parts::{card, note_with_code, rules};
use ensemblr_ui::tooltip::Tipped;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::row::open_pane;
use super::{AutomationsPane, Seen};
use crate::model::View;
use crate::model::automation_machines::card::Waited;
use crate::model::automation_machines::page::{Offer, PageLine, Picker};
use crate::model::automation_machines::scope::Scope;
use crate::model::settings::{Pane, Route};
use crate::strings::automation_machines as machine_words;
use crate::strings::automations as automation_words;
use crate::strings::automations_page as words;
use crate::strings::fleet::MEMBER_YOU;
use crate::strings::issue_links as link_words;
use crate::ui::fleet::choose_machine;
use crate::ui::settings::automations::default_machine;

impl AutomationsPane {
    /// The Runs on card, with Issues from under it when a pickup is listed.
    pub(super) fn runs_on(seen: &Seen, cx: &Context<'_, Self>) -> AnyElement {
        let mut parts = vec![Self::machine_row(seen, cx)];
        parts.extend(Self::issues_from(seen, cx));
        card(rules(parts, cx), cx).into_any_element()
    }

    /// The picker, the line and the button the line needs.
    fn machine_row(seen: &Seen, cx: &Context<'_, Self>) -> AnyElement {
        let under = &seen.under;
        let quiet = matches!(
            under.line,
            PageLine::NoFleet
                | PageLine::Follows
                | PageLine::Own { .. }
                | PageLine::NoRemote { lacking: None }
        );
        let color = if under.line.stops() {
            cx.theme().warning
        } else if quiet {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };
        let (line, button) = Self::line(seen, cx);
        let line = div()
            .flex_1()
            .min_w_0()
            .text_small()
            .text_color(color)
            .probe("automations-runs-on-line")
            .child(line);
        let line = h_flex()
            .items_center()
            .gap_3()
            .child(line)
            .children(button.map(|button| div().flex_none().child(button)));
        let head = under.picker.as_ref().map(|picker| {
            h_flex()
                .items_center()
                .gap_4()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_body()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(words::RUNS_ON.get()),
                )
                .child(div().flex_none().child(Self::picker(picker, cx)))
        });
        v_flex()
            .px(gpui::px(ensemblr_ui::space::CARD))
            .py_3()
            .gap_2()
            .children(head)
            .child(line)
            .children(Self::shared_ways(seen, cx))
            .probe("automations-runs-on")
            .into_any_element()
    }

    /// The words of the line and the button it needs.
    fn line(seen: &Seen, cx: &Context<'_, Self>) -> (String, Option<AnyElement>) {
        let line = &seen.under.line;
        match line {
            PageLine::NoFleet => (words::line_no_fleet().to_owned(), None),
            PageLine::Outside(machine) => (words::line_outside(machine), None),
            PageLine::NoneChosen => (words::line_none().to_owned(), None),
            PageLine::OwnRemoved => (words::line_removed().to_owned(), None),
            PageLine::Connecting(machine) => (words::line_connecting(machine), None),
            PageLine::Unreachable(machine) => (words::line_unreachable(machine), None),
            PageLine::Outdated(machine) => (words::line_outdated(machine), None),
            PageLine::TurnedAway { machine, by } => {
                (automation_words::turned_away(machine, by), None)
            }
            PageLine::Stopping { to, from, shared } => (stopping_line(to, from, *shared), None),
            PageLine::StoppingUnreachable { waited, shared } => {
                let said = waiting_line(waited, *shared);
                (said, Some(Self::give_up_button(waited, cx)))
            }
            PageLine::RepositoryUnreadable { machine } => {
                (automation_words::repository_unreadable(machine), None)
            }
            PageLine::UnknownWork(work) => (
                automation_words::unknown_work(&work.machine, &work.workspace),
                None,
            ),
            PageLine::Asking(machine) => (words::line_asking(machine), None),
            PageLine::NotCloned { machine, env } => (
                words::line_not_cloned(machine),
                Some(Self::new_workspace_button(*env, cx)),
            ),
            PageLine::SameIssues { .. } => (seen.same_issues.clone().unwrap_or_default(), None),
            PageLine::NoRemote { lacking } => (words::line_no_remote(lacking.as_deref()), None),
            PageLine::Own { default } => (words::line_own(default.as_deref()), None),
            PageLine::Follows => (words::line_follows().to_owned(), None),
        }
    }

    /// The two ways out while another repository takes the same issues: both
    /// on this one's Machine, or other Issue links there. Nothing otherwise.
    fn shared_ways(seen: &Seen, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let (PageLine::SameIssues { other, .. }, Some(own)) = (&seen.under.line, &seen.repository)
        else {
            return None;
        };
        let scope = Scope::Repositories {
            keys: vec![own.clone(), other.clone()],
            follow: false,
        };
        let env = seen.runner.env;
        let together = Button::new("automations-run-together")
            .probe("automations-run-together")
            .dense()
            .outline()
            .label(machine_words::run_together(&seen.runner.name, 2))
            .on_click(cx.listener(move |this, _, window, cx| {
                let app = this.settings.read(cx).app().clone();
                choose_machine::open(&app, env, scope.clone(), window, cx);
            }));
        let issues = seen.other.clone().map(|(name, project)| {
            Button::new("automations-other-issues")
                .probe("automations-other-issues")
                .dense()
                .outline()
                .label(machine_words::issues_of(&name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let app = this.settings.read(cx).app().clone();
                    app.update(cx, |app, cx| {
                        let route = Route {
                            project: Some(project),
                            env: Some(app.project_key(project).env),
                            ..Route::opened_from(app.view(), Pane::RepoIssues)
                        };
                        app.show(View::Settings(route), cx);
                    });
                }))
        });
        Some(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(together)
                .children(issues)
                .into_any_element(),
        )
    }

    /// The button that makes the Workspace that clones the repository onto
    /// `env`.
    fn new_workspace_button(env: EnvironmentId, cx: &Context<'_, Self>) -> AnyElement {
        Button::new("automations-runs-on-new-workspace")
            .probe("automations-runs-on-new-workspace")
            .dense()
            .outline()
            .label(words::NEW_WORKSPACE.get())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.new_workspace_on(env, window, cx);
            }))
            .into_any_element()
    }

    /// The pick of where the repository runs: the default, a Machine, or the
    /// page where the default is chosen.
    fn picker(picker: &Picker, cx: &Context<'_, Self>) -> AnyElement {
        let shown = picker
            .shown
            .clone()
            .unwrap_or_else(|| machine_words::RUNS_ON_CHOOSE.get().to_owned());
        let entries = Entry::all(picker);
        let (kept, follows) = (picker.clone(), picker.follows);
        let this = cx.entity().downgrade();
        pick_button(
            Button::new("automations-runs-on-picker")
                .probe("automations-runs-on-picker")
                .dense()
                .outline(),
            shown,
            Anchor::TopRight,
            picker.off,
            entries,
            move |_, entry: &Entry, _| entry.row(follows),
            move |entry: &Entry, window: &mut Window, cx: &mut App| {
                let (this, entry, kept) = (this.clone(), entry.clone(), kept.clone());
                window.defer(cx, move |window, cx| {
                    let _gone = this.update(cx, |this, cx| this.pick(&entry, &kept, window, cx));
                });
            },
        )
        .into_any_element()
    }

    /// Opens what `entry` of `picker` asks for.
    fn pick(
        &mut self,
        entry: &Entry,
        picker: &Picker,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let settings = self.settings.read(cx);
        let (app, project) = (settings.app().clone(), settings.project());
        let key = project.and_then(|project| app.read(cx).automation_repository(project));
        let (env, scope) = match entry {
            Entry::Change => return open_pane(&app, Pane::Automations, None, cx),
            Entry::Default { env, .. } => {
                let Some(key) = key else { return };
                (*env, Scope::one(key, true))
            }
            Entry::Machine(offer) => (offer.env, picker.moves(key)),
        };
        choose_machine::open(&app, env, scope, window, cx);
    }

    /// Asks whether to stop waiting for `waited`, and keeps on the page what
    /// that was refused for.
    ///
    /// # Arguments
    ///
    /// * `waited` - The Machine waited for.
    /// * `window` - Where the question opens.
    /// * `cx` - The page's context.
    pub(super) fn ask_give_up(
        &mut self,
        waited: &Waited,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.give_up_failed = None;
        let app = self.settings.read(cx).app().clone();
        let pane = cx.entity().downgrade();
        default_machine::ask_give_up(
            &app,
            waited,
            move |failure, cx| {
                let _gone = pane.update(cx, |this, cx| {
                    this.give_up_failed = Some(failure.into());
                    cx.notify();
                });
            },
            window,
            cx,
        );
    }

    /// "Stop waiting" for the Machine waited for.
    ///
    /// # Arguments
    ///
    /// * `waited` - The Machine waited for.
    /// * `cx` - The page's context.
    ///
    /// # Returns
    ///
    /// The button.
    fn give_up_button(waited: &Waited, cx: &Context<'_, Self>) -> AnyElement {
        let waited = waited.clone();
        Button::new("automations-give-up")
            .probe("automations-give-up")
            .dense()
            .outline()
            .label(machine_words::STOP_WAITING.get())
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_give_up(&waited, window, cx);
            }))
            .into_any_element()
    }

    /// Makes a Workspace on `env`, from New Workspace.
    ///
    /// # Arguments
    ///
    /// * `env` - The Machine it is made on.
    /// * `window` - Where the dialog opens.
    /// * `cx` - The page's context.
    pub(super) fn new_workspace_on(
        &mut self,
        env: EnvironmentId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let settings = self.settings.read(cx);
        let (app, Some(project)) = (settings.app().clone(), settings.project()) else {
            return;
        };
        let dialog = crate::ui::create_from::open(&app, project, window, cx);
        dialog.update(cx, |dialog, cx| dialog.choose_machine(env, cx));
    }

    /// Where the pickups' issues come from, linking to Issues to change it;
    /// nothing without a source, which each pickup's row says.
    fn issues_from(seen: &Seen, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let list = seen.list.as_ref()?;
        if !seen
            .rows()
            .iter()
            .any(crate::model::automations::rows::Row::pickup)
        {
            return None;
        }
        let mut lines: Vec<SourceLine> = list.links.iter().map(source_line).collect();
        if let Some(PickupRepository::Read { name: Some(name) }) = &list.repository {
            lines.push(SourceLine::short(name.clone()));
        }
        if lines.is_empty() {
            return None;
        }
        let sources = lines.into_iter();
        let edit = Button::new("automations-edit-issues")
            .probe("automations-edit-issues")
            .dense()
            .outline()
            .label(words::EDIT_IN_ISSUES.get())
            .on_click(cx.listener(|this, _, _, cx| {
                let app = this.settings.read(cx).app().clone();
                open_pane(&app, Pane::RepoIssues, None, cx);
            }));
        Some(
            v_flex()
                .px(gpui::px(ensemblr_ui::space::CARD))
                .py_3()
                .gap_1()
                .child(
                    h_flex()
                        .items_center()
                        .gap_4()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_body()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .child(words::ISSUES_FROM.get()),
                        )
                        .child(div().flex_none().child(edit)),
                )
                .children(sources.enumerate().map(|(index, source)| {
                    note_with_code(&source.cut, cx)
                        .id(("automations-source", index))
                        .line_clamp(SOURCE_LINES)
                        .text_ellipsis()
                        .when_some(source.whole, Tipped::tip)
                }))
                .into_any_element(),
        )
    }
}

/// One entry of the picker.
#[derive(Debug, Clone)]
enum Entry {
    /// Go by the default, which runs on `env`.
    Default { env: EnvironmentId, name: String },
    /// A Machine of its own.
    Machine(Offer),
    /// The page where the default is chosen.
    Change,
}

impl Entry {
    /// The entries of `picker`'s menu: the default when one is chosen, each
    /// Machine and the page where the default is chosen.
    fn all(picker: &Picker) -> Vec<Self> {
        let default = picker
            .default
            .clone()
            .map(|(env, name)| Self::Default { env, name });
        default
            .into_iter()
            .chain(picker.offers.iter().cloned().map(Self::Machine))
            .chain([Self::Change])
            .collect()
    }

    /// Its row of the menu, the repository going by the default when
    /// `follows`.
    fn row(&self, follows: bool) -> PickRow {
        match self {
            Self::Default { name, .. } => PickRow::plain(words::use_default(name), follows),
            Self::Machine(offer) => {
                let why = machine_words::contact_state(offer.contact);
                let detail = why.map_or_else(
                    || {
                        offer
                            .this
                            .then(|| MEMBER_YOU.get())
                            .into_iter()
                            .chain((!offer.cloned).then(|| words::NOT_CLONED_THERE.get()))
                            .collect::<Vec<&str>>()
                            .join(" · ")
                    },
                    str::to_owned,
                );
                PickRow {
                    disabled: why.is_some(),
                    ..PickRow::new(offer.name.clone(), detail, offer.chosen)
                }
            }
            Self::Change => PickRow {
                separate: true,
                ..PickRow::plain(words::CHANGE_DEFAULT.get(), false)
            },
        }
    }
}

/// The most lines a list of linked names takes.
pub(super) const SOURCE_LINES: usize = 2;

/// The most characters of linked names shown, so that what follows them still
/// fits in [`SOURCE_LINES`] lines at the narrowest window.
const NAMES_CHARS: usize = 110;

/// Where one tracker's issues come from, in words.
struct SourceLine {
    cut: String,
    /// All of it, when `cut` leaves names out.
    whole: Option<SharedString>,
}

impl SourceLine {
    /// The line `text`, which leaves nothing out.
    const fn short(text: String) -> Self {
        Self {
            cut: text,
            whole: None,
        }
    }
}

/// One tracker's line under Issues from.
fn source_line(links: &PickupLinks) -> SourceLine {
    match links.rows.as_deref() {
        None => SourceLine::short(link_words::UNREADABLE.get().to_owned()),
        Some([]) => SourceLine::short(link_words::everything(links.tracker).to_owned()),
        Some(rows) => {
            let names = names(rows, links.tracker);
            let say = |names: &str| words::source_from(names, links.tracker, links.picked);
            let cut = cut_names(&names);
            SourceLine {
                whole: (cut != names).then(|| say(&names).replace('`', "").into()),
                cut: say(&cut),
            }
        }
    }
}

/// `names` cut to [`NAMES_CHARS`] characters with an ellipsis; whole when they
/// fit.
pub(super) fn cut_names(names: &str) -> String {
    if names.chars().count() <= NAMES_CHARS {
        return names.to_owned();
    }
    let kept: String = names.chars().take(NAMES_CHARS).collect();
    format!("{}…", kept.trim_end_matches([' ', ',']))
}

/// What the linked `rows` of `tracker` are called, in one line.
pub(super) fn names(rows: &[LinkRow], tracker: LinkTracker) -> String {
    rows.iter()
        .map(|row| link_words::name(row, tracker))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Words the wait for `waited`, a Machine that is away, to stop, including
/// whether issue sources are shared.
fn waiting_line(waited: &Waited, shared: bool) -> String {
    if shared {
        machine_words::waiting_shared(&waited.name, waited.contact)
    } else {
        machine_words::waiting_for(&waited.name, waited.contact)
    }
}

/// Words a stop from `from` to `to`, including whether issue sources are shared.
fn stopping_line(to: &str, from: &str, shared: bool) -> String {
    let count = from.split(", ").count();
    if shared {
        words::line_stopping_shared(to, from, count)
    } else {
        words::line_stopping(to, from, count)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{AutomationHost, RepositoryHost};
    use ensemblr_core::fleet::automations::Held;

    use super::{Entry, NAMES_CHARS, cut_names};
    use crate::model::automation_machines::testing::{all_say, env, fleet, named};
    use crate::model::automation_machines::{Machine, page, runner};
    use crate::strings::automations_page as words;

    /// The repository the rows are of.
    const WEBSITE: &str = "github.com/studio/website";

    /// `machines` where every member says `website` has a choice of its own,
    /// `selected`; `None` once that Machine left the Fleet.
    fn own(machines: Vec<Machine>, selected: Option<(u8, &str)>) -> Vec<Machine> {
        let row = RepositoryHost {
            repository: WEBSITE.to_owned(),
            selected: selected.map(|(n, name)| named(n, name)),
            follows: false,
            stopping: Vec::new(),
            held: selected.is_none().then_some(Held::NoSelection),
        };
        machines
            .into_iter()
            .map(|machine| Machine {
                host: machine.host.map(|host| AutomationHost {
                    repositories: vec![row.clone()],
                    ..host
                }),
                ..machine
            })
            .collect()
    }

    /// The menu of the page of This Mac over `machines`: each row's label,
    /// whether it is ticked and whether it is held off.
    fn menu(machines: &[Machine]) -> Vec<(String, bool, bool)> {
        let runner = runner(env(1), machines, Some(WEBSITE));
        let picker = page::runs_on(env(1), machines, &runner, Some(WEBSITE))
            .picker
            .expect("a picker");
        Entry::all(&picker)
            .iter()
            .map(|entry| entry.row(picker.follows))
            .map(|row| (row.pick.label.to_string(), row.pick.checked, row.disabled))
            .collect()
    }

    /// The rows of a menu with a default, the one labelled `ticked` ticked and
    /// none held off.
    fn rows(ticked: Option<&str>) -> Vec<(String, bool, bool)> {
        [
            words::use_default("Studio"),
            "This Mac".to_owned(),
            "Studio".to_owned(),
            "build-box".to_owned(),
            words::CHANGE_DEFAULT.get().to_owned(),
        ]
        .into_iter()
        .map(|label| {
            let checked = ticked == Some(label.as_str());
            (label, checked, false)
        })
        .collect()
    }

    #[test]
    fn a_row_is_ticked_only_for_a_choice_that_stands() {
        assert_eq!(
            menu(&fleet()),
            rows(Some(&words::use_default("Studio"))),
            "follows the default"
        );
        assert_eq!(
            menu(&own(fleet(), Some((3, "build-box")))),
            rows(Some("build-box")),
            "with a Machine of its own"
        );
        assert_eq!(
            menu(&own(fleet(), None)),
            rows(None),
            "its own Machine left"
        );
        assert_eq!(
            menu(&own(all_say(fleet(), None, &[]), None)),
            rows(None)[1..],
            "its own Machine left, with no default"
        );
    }

    #[test]
    fn long_names_are_cut_between_words_and_short_ones_are_whole() {
        assert_eq!(cut_names("Website relaunch"), "Website relaunch");
        let many = "Platform, ".repeat(NAMES_CHARS);
        let cut = cut_names(&many);
        assert!(cut.ends_with("Platform…"), "{cut}");
        assert!(cut.chars().count() <= NAMES_CHARS + 1, "{cut}");
    }
}
