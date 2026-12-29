//! Repository → Issues (ADR 0278): which Linear teams and projects and which
//! Kaneo projects the repository takes issues from, a section for each
//! tracker. Each click is one finished change the daemon makes at once, on
//! every Machine of the Fleet; no file is written.

mod dialog;

use ensemblr_client::integrations::{
    IssueLinksInfo, LinkAccount, LinkReach, LinkRow, LinkSource, Listed, TrackerLinksInfo,
};
use ensemblr_client::settings::RepoFile;
use ensemblr_core::ProjectId;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::integrations::{LinkChange, LinkTracker};
use ensemblr_ui::dialog::{self as confirming, Question};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{
    alert_of, group, note, note_with_code, row, section, section_with_action,
};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::v_flex;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::{column, empty, refused, unparseable};
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::automations::Automations;
use crate::state::issue_links::IssueLinks;
use crate::strings::failures;
use crate::strings::integrations::linear::OPEN_INTEGRATIONS;
use crate::strings::issue_links as words;
use crate::strings::repo_settings;

/// The pane. All it shows is one answer of the daemon that holds the Project,
/// asked for as the pane is made and followed for as long as it is kept.
pub(super) struct IssuesPane {
    links: Entity<IssueLinks>,
    /// The pickups that are stopped for their changed links are read here.
    automations: Entity<Automations>,
    _links_changed: Subscription,
}

impl IssuesPane {
    /// The pane for `project` over `app`, following its links through `cx`.
    pub(super) fn new(
        app: Entity<AppState>,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let automations = cx.new(|cx| Automations::new(app.clone(), project, cx));
        cx.observe(&automations, |_, _, cx| cx.notify()).detach();
        let links = cx.new(|cx| IssueLinks::new(app, project, cx));
        Self {
            _links_changed: cx.observe(&links, |_, _, cx| cx.notify()),
            links,
            automations,
        }
    }

    /// The section of `tracker`, which stands as `info` says. A pick that can't
    /// be read says so alone, beside the one thing that replaces it.
    fn section(
        &self,
        tracker: LinkTracker,
        info: &TrackerLinksInfo,
        reach: LinkReach,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let title = words::tracker(tracker);
        let pending = self.links.read(cx).pending();
        if info.source == LinkSource::Unreadable {
            let line = unreadable(tracker, pending, cx);
            return section(title, None, group(vec![line], cx), cx).into_any_element();
        }
        let body = v_flex()
            .gap_3()
            .children(source_line(tracker, info, reach, pending, cx))
            .child(self.linked(tracker, info, pending, cx))
            .children(unread(&info.accounts, cx));
        if info.accounts.is_empty() {
            return section(title, None, body, cx).into_any_element();
        }
        section_with_action(title, None, add(tracker, pending, cx), body, cx).into_any_element()
    }

    /// The links of `tracker` in `info`, each with its Remove, off while a change
    /// is `pending`, and with no account the row that says so.
    fn linked(
        &self,
        tracker: LinkTracker,
        info: &TrackerLinksInfo,
        pending: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let unconnected = info.accounts.is_empty();
        if info.rows.is_empty() {
            return self.unlinked(tracker, unconnected, cx);
        }
        let mut rows: Vec<AnyElement> = info
            .rows
            .iter()
            .enumerate()
            .map(|(index, link)| {
                link_row(tracker, index, link, (pending, info.rows.len() == 1), cx)
            })
            .collect();
        rows.extend(unconnected.then(|| self.unconnected_row(tracker, cx)));
        group(rows, cx).into_any_element()
    }

    /// What `tracker`'s section shows with no link: that every issue is taken,
    /// or, `unconnected`, where an account is added.
    fn unlinked(
        &self,
        tracker: LinkTracker,
        unconnected: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if unconnected {
            group(vec![self.unconnected_row(tracker, cx)], cx).into_any_element()
        } else {
            empty(words::everything(tracker), cx)
        }
    }

    /// The row that says `tracker` has no account and opens Integrations.
    fn unconnected_row(&self, tracker: LinkTracker, cx: &mut Context<'_, Self>) -> AnyElement {
        let app = self.links.read(cx).app().clone();
        let open = Button::new(id("integrations", tracker, 0))
            .outline()
            .dense()
            .label(OPEN_INTEGRATIONS)
            .on_click(move |_, _, cx| open_integrations(&app, cx));
        row(
            words::unconnected(tracker),
            None,
            open.into_any_element(),
            None,
            cx,
        )
    }

    /// The alert while pickups are stopped because their links changed.
    fn stopped(&self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let names: Vec<String> = self
            .automations
            .read(cx)
            .list()?
            .automations
            .iter()
            .filter(|view| view.state == AutomationState::LinksChanged)
            .map(|view| view.name.to_string())
            .collect();
        if names.is_empty() {
            return None;
        }
        let app = self.links.read(cx).app().clone();
        let open = Button::new("issue-links-open-automations")
            .probe("issue-links-open-automations")
            .outline()
            .dense()
            .label(words::OPEN_AUTOMATIONS.get())
            .on_click(move |_, _, cx| {
                app.update(cx, |app, cx| {
                    let route = Route::opened_from(app.view(), Pane::RepoAutomations);
                    app.show(View::Settings(route), cx);
                });
            });
        let body = v_flex()
            .gap_2()
            .child(words::stopped(&names))
            .child(h_flex().child(open));
        Some(alert_of(
            IconName::TriangleAlert,
            cx.theme().warning,
            body,
            cx,
        ))
    }

    /// The links as last read, or what the pane shows in their place.
    ///
    /// # Errors
    ///
    /// The line that says no Project is picked, that they couldn't be read, or
    /// that they are still asked for.
    fn info(&self, cx: &App) -> Result<IssueLinksInfo, AnyElement> {
        let links = self.links.read(cx);
        if links.project().is_none() {
            return Err(empty(repo_settings::NO_PROJECT.get(), cx));
        }
        match (links.info(), links.failure()) {
            (Some(info), _) => Ok(info.clone()),
            (None, Some(failure)) => Err(refused(failure, cx)),
            (None, None) => Err(empty(repo_settings::LOADING.get(), cx)),
        }
    }
}

impl Render for IssuesPane {
    /// Draws what the last change was refused for and why the links couldn't be
    /// read again, a settings file that doesn't parse, then a section for each
    /// tracker and how far the links go.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let info = match self.info(cx) {
            Ok(info) => info,
            Err(empty) => return column(vec![empty]),
        };
        let links = self.links.read(cx);
        let path = links
            .project()
            .and_then(|project| links.app().read(cx).retained_project(project))
            .map(|held| held.path.display().to_string());
        let mut sections: Vec<AnyElement> = links
            .refused()
            .into_iter()
            .chain(links.failure())
            .map(|failure| refused(failure, cx))
            .collect();
        sections.splice(0..0, self.stopped(cx));
        if let RepoFile::Unparseable { line, column } = info.file {
            sections.push(
                v_flex()
                    .gap_2()
                    .child(unparseable(line, column, cx))
                    .children(path.map(|path| {
                        note_with_code(&words::file_at(&path), cx).px(px(ensemblr_ui::space::CARD))
                    }))
                    .into_any_element(),
            );
        }
        for tracker in LinkTracker::ALL {
            sections.push(self.section(tracker, info.of(tracker), info.reach, cx));
        }
        column(sections)
    }
}

/// The line that says the pick for `tracker` can't be read, beside the button
/// that has it follow the settings file, off while a change is `pending`.
fn unreadable(tracker: LinkTracker, pending: bool, cx: &mut Context<'_, IssuesPane>) -> AnyElement {
    h_flex()
        .gap_4()
        .px(px(ensemblr_ui::space::CARD))
        .py_3()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(warning(words::UNREADABLE, cx)),
        )
        .child(div().flex_none().child(use_file(tracker, pending, cx)))
        .into_any_element()
}

/// The button that opens the dialog that adds a link for `tracker`, off while a
/// change is `pending`.
fn add(tracker: LinkTracker, pending: bool, cx: &mut Context<'_, IssuesPane>) -> AnyElement {
    Button::new(id("add", tracker, 0))
        .probe(format!("issue-links-add-{}", tracker.as_str()))
        .outline()
        .dense()
        .label(words::ADD)
        .accessibility_label(words::add_to(tracker))
        .disabled(pending)
        .on_click(cx.listener(move |pane, _, window, cx| {
            dialog::open(&pane.links, tracker, window, cx);
        }))
        .into_any_element()
}

/// What a click on Remove does.
type OnClick = dyn Fn(&gpui::ClickEvent, &mut Window, &mut App);

/// The row of `link`, the one of `tracker` in effect at `index`, with its
/// Remove, off while a change is `pending`.
fn link_row(
    tracker: LinkTracker,
    index: usize,
    link: &LinkRow,
    (pending, last): (bool, bool),
    cx: &mut Context<'_, IssuesPane>,
) -> AnyElement {
    let change = LinkChange::Remove {
        kind: link.kind,
        id: link.id.clone(),
    };
    let on_click: Box<OnClick> = if last {
        Box::new(ask_last(tracker, change, cx))
    } else {
        Box::new(changes(tracker, change, cx))
    };
    let remove = Button::new(id("remove", tracker, index))
        .probe(format!("issue-links-remove-{}-{index}", tracker.as_str()))
        .ghost()
        .dense()
        .label(words::REMOVE)
        .accessibility_label(words::remove(link, tracker))
        .disabled(pending)
        .on_click(on_click);
    ensemblr_ui::settings_parts::named_row(
        id("name", tracker, index),
        words::name(link, tracker),
        words::row_line(link, tracker).map(SharedString::from),
        remove.into_any_element(),
        words::takes_nothing(link).map(|why| warning(why, cx)),
        cx,
    )
}

/// Asks before the last link of `tracker` goes: the Backlog then shows
/// every issue and pickups take none.
fn ask_last(
    tracker: LinkTracker,
    change: LinkChange,
    cx: &mut Context<'_, IssuesPane>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let pane = cx.entity().downgrade();
    move |_, window, cx| {
        let (pane, change) = (pane.clone(), change.clone());
        confirming::confirm(
            Question {
                title: words::REMOVE_LAST.get().into(),
                description: words::remove_last(tracker).into(),
                ok: words::REMOVE.get().into(),
                variant: ButtonVariant::Danger,
            },
            move |cx| {
                let _gone = pane.update(cx, |pane, cx| {
                    let change = change.clone();
                    pane.links
                        .update(cx, |links, cx| links.change(tracker, change, cx));
                });
            },
            window,
            cx,
        );
    }
}

/// What a click does that makes `change` to the links of `tracker`.
fn changes(
    tracker: LinkTracker,
    change: LinkChange,
    cx: &mut Context<'_, IssuesPane>,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |pane, _, _, cx| {
        let change = change.clone();
        pane.links
            .update(cx, |links, cx| links.change(tracker, change, cx));
    })
}

/// Where the links of `tracker` in `info` come from, over them on the cards'
/// text column, with the way back to the file and, for a pick of one clone,
/// the way to share it; both are off while a change is `pending`.
fn source_line(
    tracker: LinkTracker,
    info: &TrackerLinksInfo,
    reach: LinkReach,
    pending: bool,
    cx: &mut Context<'_, IssuesPane>,
) -> Option<AnyElement> {
    let line = words::source(tracker, info.source, reach, info.this_clone)?;
    let share = info.this_clone.then(|| share(tracker, pending, cx));
    let use_file = (info.source == LinkSource::Picked).then(|| use_file(tracker, pending, cx));
    Some(
        h_flex()
            .gap_2()
            .px(px(ensemblr_ui::space::CARD))
            .child(div().flex_1().min_w_0().child(note_with_code(&line, cx)))
            .children(
                share
                    .into_iter()
                    .chain(use_file)
                    .map(|button| div().flex_none().child(button)),
            )
            .into_any_element(),
    )
}

/// The button that has `tracker` follow the settings file, off while a change is
/// `pending`.
fn use_file(tracker: LinkTracker, pending: bool, cx: &mut Context<'_, IssuesPane>) -> AnyElement {
    Button::new(id("use-file", tracker, 0))
        .probe(format!("issue-links-use-file-{}", tracker.as_str()))
        .ghost()
        .dense()
        .label(words::USE_FILE)
        .accessibility_label(words::use_file(tracker))
        .disabled(pending)
        .on_click(changes(tracker, LinkChange::FollowFile, cx))
        .into_any_element()
}

/// The button that gives the links of `tracker` to every clone, off while a
/// change is `pending`.
fn share(tracker: LinkTracker, pending: bool, cx: &mut Context<'_, IssuesPane>) -> AnyElement {
    Button::new(id("share", tracker, 0))
        .probe(format!("issue-links-share-{}", tracker.as_str()))
        .ghost()
        .dense()
        .label(words::SHARE)
        .accessibility_label(words::share(tracker))
        .tip(words::SHARE_TIP.get())
        .disabled(pending)
        .on_click(changes(tracker, LinkChange::Share, cx))
        .into_any_element()
}

/// The element id of the control `what` of `tracker`, at `index` where there
/// are several.
fn id(what: &str, tracker: LinkTracker, index: usize) -> SharedString {
    format!("issue-links-{what}-{}-{index}", tracker.as_str()).into()
}

/// The lines naming each of `accounts` that couldn't be read and why, on the
/// cards' text column; `None` when all could.
pub(super) fn unread(accounts: &[LinkAccount], cx: &App) -> Option<AnyElement> {
    let lines: Vec<AnyElement> = accounts
        .iter()
        .filter_map(|account| match &account.listed {
            Listed::Failed { failure } => Some(words::unread(
                &account.name,
                Some(&failures::refused(failure)),
            )),
            Listed::Reconnect => Some(words::unread(&account.name, None)),
            Listed::Listed => None,
        })
        .map(|line| warning(line, cx))
        .collect();
    (!lines.is_empty()).then(|| {
        v_flex()
            .px(px(ensemblr_ui::space::CARD))
            .gap_1()
            .children(lines)
            .into_any_element()
    })
}

/// `text` as a note after a small warning sign.
fn warning(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    h_flex()
        .items_start()
        .gap_2()
        .child(
            div().flex_none().pt_0p5().child(
                Icon::new(IconName::TriangleAlert)
                    .xsmall()
                    .text_color(cx.theme().warning),
            ),
        )
        .child(note(text, cx).flex_1().min_w_0())
        .into_any_element()
}

/// Shows Settings → Integrations over `app`; back in Repository, the picked
/// Project stays.
fn open_integrations(app: &Entity<AppState>, cx: &mut App) {
    app.update(cx, |app, cx| {
        let route = Route::opened_from(app.view(), Pane::Integrations);
        app.show(View::Settings(route), cx);
    });
}

#[cfg(test)]
mod tests;
