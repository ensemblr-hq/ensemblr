//! Repository → Issues (ADR 0276): which Linear teams and projects and which
//! Kaneo projects the repository takes issues from, a section for each
//! tracker. Each click is one finished change the daemon makes at once, on
//! every Machine of the Fleet; no file is written.

mod dialog;

use ensemblr_client::settings::{RepoFile, TrackerLinks};
use ensemblr_core::integrations::LinkTracker;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{group, note, note_with_code, row, section, section_with_action};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::v_flex;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex};

use super::{column, empty, last_failure, loaded, refused, unparseable};
use crate::model::View;
use crate::model::settings::issue_links::{self as links, LinkRow, Listed, Offers};
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::issue_links::IssueLists;
use crate::state::repo_settings::RepoSettings;
use crate::strings::integrations::linear::OPEN_INTEGRATIONS;
use crate::strings::issue_links as words;

/// The pane.
pub(super) struct IssuesPane {
    state: Entity<RepoSettings>,
    lists: Entity<IssueLists>,
    _subscriptions: [Subscription; 2],
}

impl IssuesPane {
    /// The pane over `state`. It reads the links again through `cx` whenever
    /// the integrations feed of the Environment that holds the Project says
    /// something, which is how a change made on another Machine shows.
    pub(super) fn new(state: Entity<RepoSettings>, cx: &mut Context<'_, Self>) -> Self {
        let (app, project) = {
            let settings = state.read(cx);
            (settings.app().clone(), settings.project())
        };
        let lists = cx.new(|cx| IssueLists::new(app, project, cx));
        let mut heard = lists.read(cx).heard();
        let followed = cx.observe(&lists, move |pane, lists, cx| {
            let now = lists.read(cx).heard();
            if std::mem::replace(&mut heard, now) != now {
                pane.state.update(cx, RepoSettings::load);
            }
            cx.notify();
        });
        let subscriptions = [super::follow(&state, cx), followed];
        Self {
            state,
            lists,
            _subscriptions: subscriptions,
        }
    }

    /// The section of `tracker`, whose links are `held`. A pick that can't be
    /// read says so alone: nothing here may be written over it.
    fn section(
        &self,
        tracker: LinkTracker,
        held: &TrackerLinks,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        if held.unreadable {
            let line = group(vec![warning_row(words::UNREADABLE, cx)], cx);
            return section(words::tracker(tracker), None, line, cx).into_any_element();
        }
        let offers = self.lists.read(cx).offers(tracker);
        let unconnected = offers.unconnected();
        let pending = self.state.read(cx).pending();
        let shown = links::rows(held, offers);
        let unread = unread(offers, cx);
        let body = if shown.is_empty() {
            self.unlinked(tracker, unconnected, cx)
        } else {
            let mut rows: Vec<AnyElement> = shown
                .iter()
                .enumerate()
                .map(|(index, link)| link_row(tracker, index, link, pending, cx))
                .collect();
            rows.extend(unconnected.then(|| self.unconnected_row(tracker, cx)));
            group(rows, cx).into_any_element()
        };
        let body = v_flex()
            .gap_3()
            .child(body)
            .children(unread)
            .children(source_line(tracker, held, pending, cx));
        let title = words::tracker(tracker);
        if unconnected {
            return section(title, None, body, cx).into_any_element();
        }
        let add = Button::new(id("add", tracker, 0))
            .probe(format!("issue-links-add-{}", tracker.as_str()))
            .outline()
            .dense()
            .label(words::ADD)
            .accessibility_label(words::add_to(tracker))
            .disabled(pending)
            .on_click(cx.listener(move |pane, _, window, cx| {
                dialog::open(&pane.state, &pane.lists, tracker, window, cx);
            }));
        section_with_action(title, None, add.into_any_element(), body, cx).into_any_element()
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
        let app = self.state.read(cx).app().clone();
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

    /// Removes the link of `tracker` in effect at `index`.
    fn remove(&self, tracker: LinkTracker, index: usize, cx: &mut Context<'_, Self>) {
        let list = {
            let Some(view) = self.state.read(cx).view() else {
                return;
            };
            links::removed(
                view.issue_links.of(tracker),
                index,
                self.lists.read(cx).offers(tracker),
            )
        };
        self.state.update(cx, |state, cx| {
            state.set_issue_links(tracker, Some(list), cx);
        });
    }

    /// In a Fleet, whether the repository's links are shared with it; `None`
    /// outside one.
    fn reach(&self, cx: &App) -> Option<AnyElement> {
        if !self.lists.read(cx).fleet() {
            return None;
        }
        let view = self.state.read(cx).view()?;
        let line = if view.issue_links.origin.is_some() {
            words::SHARED
        } else {
            words::ONLY_HERE
        };
        Some(
            div()
                .px(px(ensemblr_ui::space::CARD))
                .child(note(line, cx))
                .into_any_element(),
        )
    }
}

impl Render for IssuesPane {
    /// Draws what the last change was refused for, a settings file that doesn't
    /// parse, then a section for each tracker and how far the links go.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (held, file) = match loaded(self.state.read(cx), cx) {
            Ok(view) => (view.issue_links.clone(), view.file),
            Err(empty) => return column(vec![empty]),
        };
        let mut sections: Vec<AnyElement> = last_failure(self.state.read(cx), cx)
            .into_iter()
            .chain(
                self.lists
                    .read(cx)
                    .failure()
                    .map(|failure| refused(failure, cx)),
            )
            .collect();
        if let RepoFile::Unparseable { line, column } = file {
            sections.push(unparseable(line, column, cx));
        }
        for tracker in LinkTracker::ALL {
            sections.push(self.section(tracker, held.of(tracker), cx));
        }
        sections.extend(self.reach(cx));
        column(sections)
    }
}

/// The row of `link`, the one of `tracker` in effect at `index`, with its
/// Remove, off while a change is `pending`.
fn link_row(
    tracker: LinkTracker,
    index: usize,
    link: &LinkRow,
    pending: bool,
    cx: &mut Context<'_, IssuesPane>,
) -> AnyElement {
    let remove = Button::new(id("remove", tracker, index))
        .probe(format!("issue-links-remove-{}-{index}", tracker.as_str()))
        .ghost()
        .dense()
        .label(words::REMOVE)
        .accessibility_label(words::remove(link, tracker))
        .disabled(pending)
        .on_click(cx.listener(move |pane, _, _, cx| pane.remove(tracker, index, cx)));
    ensemblr_ui::settings_parts::named_row(
        id("name", tracker, index),
        words::name(link, tracker),
        words::row_line(link, tracker).map(SharedString::from),
        remove.into_any_element(),
        words::takes_nothing(link).map(|why| warning(why, cx)),
        cx,
    )
}

/// Where the links `held` for `tracker` come from, when that isn't plain,
/// and the way back to the file; that is off while a change is `pending`.
fn source_line(
    tracker: LinkTracker,
    held: &TrackerLinks,
    pending: bool,
    cx: &mut Context<'_, IssuesPane>,
) -> Option<AnyElement> {
    let source = links::source(held);
    let line = words::source(source)?;
    let use_file = (source == links::LinkSource::PickedOverFile).then(|| {
        Button::new(id("use-file", tracker, 0))
            .probe(format!("issue-links-use-file-{}", tracker.as_str()))
            .ghost()
            .dense()
            .label(words::USE_FILE)
            .accessibility_label(words::use_file(tracker))
            .disabled(pending)
            .on_click(cx.listener(move |pane, _, _, cx| {
                pane.state
                    .update(cx, |state, cx| state.set_issue_links(tracker, None, cx));
            }))
    });
    Some(
        h_flex()
            .gap_4()
            .px(px(ensemblr_ui::space::CARD))
            .child(div().flex_1().min_w_0().child(note_with_code(line, cx)))
            .children(use_file.map(|button| div().flex_none().child(button)))
            .into_any_element(),
    )
}

/// The element id of the control `what` of `tracker`, at `index` where there
/// are several.
fn id(what: &str, tracker: LinkTracker, index: usize) -> SharedString {
    format!("issue-links-{what}-{}-{index}", tracker.as_str()).into()
}

/// The lines naming each account of `offers` that couldn't be read and why, on
/// the cards' text column; `None` when all could or are still asked.
pub(super) fn unread(offers: Offers<'_>, cx: &App) -> Option<AnyElement> {
    let lines: Vec<AnyElement> = offers
        .accounts()
        .filter_map(|account| match &account.listed {
            Listed::Failed(reason) => Some(words::unread(&account.name, Some(reason))),
            Listed::Reconnect => Some(words::unread(&account.name, None)),
            Listed::Loading | Listed::Ready { .. } => None,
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

/// A card's row that only says `text`, after a small warning sign.
fn warning_row(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .px(px(ensemblr_ui::space::CARD))
        .py_3()
        .child(warning(text, cx))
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
