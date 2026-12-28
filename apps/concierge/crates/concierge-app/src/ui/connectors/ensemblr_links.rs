//! [`LinkField`]: the Ensemblr Projects a Concierge Project or Task links,
//! as a multi-select field (ADR 0186). The links show as chips, each with
//! its remove button, a Task's Project's links locked among them unless the
//! Task links the same one itself; under
//! them a search finds the rest of this computer's Ensemblr Projects and
//! offers a few at a time, a click or Enter linking one. While Ensemblr
//! isn't running, the field says why no new one can be linked. The
//! composer's Ensemblr Bridge menu and a Project's Ensemblr tab show it.

use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::connectors::ensemblr::links::{
    BOTH_NOTE, FROM_PROJECT, FROM_PROJECT_NOTE, LOADING, LinkRow, NO_MATCH, NO_PROJECTS, NOT_HERE,
    REFRESH, SEARCH, TRY_AGAIN, UNLINK, UNLINK_OWN, more_line, suggestions,
};
use crate::state::ensemblr_links::{EnsemblrLinksModel, Listing, Owner};
use crate::ui::settings::parts::{alert, note};
use crate::words::tr_with;

/// The most the offered Projects grow to before they scroll.
const OFFERED_MOST: f32 = 240.;

/// A chip's height: its remove button's 28 px, the controls' floor, and
/// its border, so a chip with no button lines up with one that has it.
const CHIP_HEIGHT: f32 = 30.;

/// The field for one owner's links.
pub(crate) struct LinkField {
    links: Entity<EnsemblrLinksModel>,
    search: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl LinkField {
    /// The field for `links`' owner.
    pub(crate) fn new(
        links: Entity<EnsemblrLinksModel>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder_following(window, cx, || SEARCH));
        let subscriptions = vec![
            cx.observe(&links, |_, _, cx| cx.notify()),
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| match event {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.link_first(cx),
                _ => {}
            }),
        ];
        Self {
            links,
            search,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the search shows: Ensemblr runs, its Projects were read,
    /// and one of them isn't linked yet.
    pub(crate) fn has_search(&self, cx: &App) -> bool {
        let state = self.links.read(cx);
        !state.is_hidden(cx)
            && state.unavailable(cx).is_none()
            && *state.listing() == Listing::Read
            && state.rows(cx).iter().any(|row| !row.checked())
    }

    /// Puts the keyboard in the search.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        self.search
            .update(cx, |search, cx| search.focus(window, cx));
    }

    /// Empties the search.
    pub(crate) fn clear(&self, window: &mut Window, cx: &mut App) {
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().to_string()
    }

    /// Links the first Project the search offers, as Enter does.
    fn link_first(&self, cx: &mut Context<'_, Self>) {
        let rows = self.links.read(cx).rows(cx);
        let first = suggestions(&rows, &self.query(cx)).0.into_iter().next();
        if let Some(row) = first {
            self.links
                .update(cx, |links, cx| links.toggle(&row.project, true, cx));
        }
    }

    /// The prefix of every element id the field draws.
    fn key(&self, cx: &App) -> String {
        match self.links.read(cx).owner() {
            Owner::Project(project) => format!("ensemblr-link-{project}"),
            Owner::Task(task) => format!("ensemblr-link-{task}"),
        }
    }

    /// The links as chips, each with its remove button but the Task's
    /// Project's, which change there.
    fn chips(&self, rows: &[LinkRow], locked: bool, cx: &App) -> Option<AnyElement> {
        let key = self.key(cx);
        let chips: Vec<AnyElement> = rows
            .iter()
            .filter(|row| row.checked())
            .map(|row| chip(&self.links, row, &key, locked, cx))
            .collect();
        (!chips.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap_1()
                .children(chips)
                .into_any_element()
        })
    }

    /// The search, the Projects it offers, and what it says under them.
    fn finder(
        &self,
        rows: &[LinkRow],
        locked: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let query = self.query(cx);
        let (offered, hidden) = suggestions(rows, &query);
        let key = self.key(cx);
        let offered: Vec<AnyElement> = offered
            .iter()
            .map(|row| offer(&self.links, row, &key, locked, cx))
            .collect();
        let all_linked = rows.iter().all(LinkRow::checked);
        let under = if offered.is_empty() && !query.trim().is_empty() {
            Some(note(NO_MATCH, cx).into_any_element())
        } else if hidden > 0 {
            Some(note(more_line(hidden), cx).into_any_element())
        } else {
            None
        };
        let list = (!offered.is_empty()).then(|| {
            ensemblr_ui::connectors::scrolling_list(
                "ensemblr-link-offers",
                px(OFFERED_MOST),
                v_flex().py_1().children(offered).into_any_element(),
                window,
                cx,
            )
        });
        let refresh = refresh_button(&self.links, cx);
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .when(!all_linked, |row| {
                        row.child(
                            div().flex_1().min_w_0().child(
                                Input::new(&self.search)
                                    .cleanable(true)
                                    .disabled(locked)
                                    .prefix(Icon::new(IconName::Search).small()),
                            ),
                        )
                    })
                    .child(refresh),
            )
            .children(list)
            .children(under)
            .into_any_element()
    }
}

impl Render for LinkField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.links.read(cx);
        if state.is_hidden(cx) {
            return div().into_any_element();
        }
        let locked = state.is_locked(cx);
        let rows = state.rows(cx);
        let refusal = state.refusal().map(|refusal| {
            alert(
                IconName::CircleAlert,
                cx.theme().danger,
                refusal.to_owned(),
                cx,
            )
        });
        let unavailable = state.unavailable(cx);
        let listing = state.listing().clone();
        let chips = self.chips(&rows, locked, cx);
        // Only a running Ensemblr whose Projects were read offers new ones.
        let finder = match (&unavailable, &listing) {
            (None, Listing::Read) if !rows.is_empty() => {
                Some(self.finder(&rows, locked, window, cx))
            }
            _ => None,
        };
        let status = match unavailable {
            Some(why) => Some(note(why, cx).into_any_element()),
            None => listing_line(&self.links, &listing, rows.is_empty(), cx),
        };
        v_flex()
            .id(SharedString::from(self.key(cx)))
            .debug_selector(|| "ensemblr-link-field".to_owned())
            .gap_2()
            .children(refusal)
            .children(chips)
            .children(finder)
            .children(status)
            .into_any_element()
    }
}

/// The button that reads this computer's Ensemblr Projects again, its icon
/// turning while the read is on its way.
fn refresh_button(model: &Entity<EnsemblrLinksModel>, cx: &App) -> Refresh {
    let reading = model.read(cx).is_reading();
    let model = model.downgrade();
    Refresh::new("ensemblr-projects-refresh", reading)
        .map(|button| {
            button
                .ghost()
                .dense()
                .accessibility_label(REFRESH)
                .tip(REFRESH)
        })
        .on_click(move |_, _, cx| {
            let _gone = model.update(cx, EnsemblrLinksModel::refresh_listed);
        })
}

/// The chip of `row`, a link of `links`' picker: its name, a warning badge and
/// edge when this computer lacks it, as a missing Folder has, the quiet note
/// that the Task's Project links it, and its remove button when the owner links
/// it itself, disabled while `locked`. `key` keeps element ids apart and `cx`
/// reads the theme.
fn chip(
    links: &Entity<EnsemblrLinksModel>,
    row: &LinkRow,
    key: &str,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let id = SharedString::from(format!("{key}-chip-{}", row.project.id));
    let theme = cx.theme();
    let both = row.inherited && row.own;
    let name = div()
        .id(SharedString::from(format!("{id}-name")))
        .min_w_0()
        .max_w_full()
        .truncate()
        .child(row.project.name.clone())
        .when(both, |name| name.tip(row.project.name.clone()));
    let words = h_flex()
        .flex_wrap()
        .min_w_0()
        .py_1()
        .gap_x_2()
        .gap_y_1()
        .child(name)
        .when(row.missing, |words| words.child(missing_badge(cx)))
        .when(row.inherited, |words| {
            let source = if both { BOTH_NOTE } else { FROM_PROJECT_NOTE };
            words.child(note(source, cx).flex_none())
        });
    let base = h_flex()
        .id(id.clone())
        .max_w_full()
        .min_w_0()
        .min_h(px(CHIP_HEIGHT))
        .pl_2()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(if row.missing {
            theme.warning.opacity(0.5)
        } else {
            theme.border
        })
        .bg(Fill::Quiet.color(cx))
        .text_small()
        .child(words);
    let chip = if row.own {
        base.child(remove_button(links, row, &id, locked))
    } else {
        base.pr_2().tip(FROM_PROJECT)
    };
    chip.into_any_element()
}

/// The badge of a link this computer's Ensemblr doesn't have, in `cx`'s warning
/// colours so it reads apart from the name and the source note.
fn missing_badge(cx: &App) -> AnyElement {
    let warning = cx.theme().warning;
    h_flex()
        .debug_selector(|| "ensemblr-link-missing".to_owned())
        .flex_none()
        .max_w_full()
        .gap_1()
        .px_1()
        .rounded_sm()
        .bg(warning.opacity(0.12))
        .child(
            Icon::new(IconName::TriangleAlert)
                .xsmall()
                .text_color(warning),
        )
        .child(div().min_w_0().truncate().child(NOT_HERE.get()))
        .into_any_element()
}

/// The button that drops the owner's own link of `row`, through `links`, on the
/// chip `id`, disabled while `locked`. On a row the Project links too, its tip
/// and accessible name say the Project's link stays.
fn remove_button(
    links: &Entity<EnsemblrLinksModel>,
    row: &LinkRow,
    id: &SharedString,
    locked: bool,
) -> Button {
    let removed = links.downgrade();
    let project = row.project.clone();
    let args = [("name", row.project.name.as_str().into())];
    let (tip, label) = if row.inherited {
        (
            UNLINK_OWN,
            tr_with("connectors-links-unlink-own-named", &args),
        )
    } else {
        (UNLINK, tr_with("connectors-links-unlink-named", &args))
    };
    let selector = format!("{id}-remove");
    Button::new(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .ghost()
        .dense()
        .icon(IconName::Close)
        .disabled(locked)
        .accessibility_label(label)
        .tip(tip)
        .on_click(move |_, _, cx| {
            let _gone = removed.update(cx, |links, cx| links.toggle(&project, false, cx));
        })
}

/// One Project the search offers, which a click links.
fn offer(
    links: &Entity<EnsemblrLinksModel>,
    row: &LinkRow,
    key: &str,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let linked = links.downgrade();
    let project = row.project.clone();
    h_flex()
        .id(SharedString::from(format!(
            "{key}-offer-{}",
            row.project.id
        )))
        .gap_2()
        .px(px(ensemblr_ui::space::STACK))
        .py(px(ensemblr_ui::space::TIGHT))
        .when(!locked, |line| {
            line.cursor_pointer()
                .hover(|line| line.bg(Fill::Quiet.color(cx)))
                .on_click(move |_, _, cx| {
                    let _gone = linked.update(cx, |links, cx| links.toggle(&project, true, cx));
                })
        })
        .child(
            Icon::new(IconName::Plus)
                .small()
                .text_color(cx.theme().muted_foreground),
        )
        .child(div().min_w_0().truncate().child(row.project.name.clone()))
        .into_any_element()
}

/// What the field says about this computer's Ensemblr Projects while
/// Ensemblr runs: that they are on their way, that there are none, with
/// Refresh, or that they couldn't be read, with Try again.
fn listing_line(
    model: &Entity<EnsemblrLinksModel>,
    listing: &Listing,
    empty: bool,
    cx: &App,
) -> Option<AnyElement> {
    match listing {
        Listing::Reading => Some(note(LOADING, cx).into_any_element()),
        Listing::Read if empty => Some(
            h_flex()
                .gap_3()
                .child(note(NO_PROJECTS, cx).flex_1().min_w_0())
                .child(refresh_button(model, cx))
                .into_any_element(),
        ),
        Listing::Failed(why) => {
            let model = model.downgrade();
            Some(
                h_flex()
                    .gap_3()
                    .child(note(why.clone(), cx).flex_1().min_w_0())
                    .child(
                        Button::new("ensemblr-projects-retry")
                            .dense()
                            .outline()
                            .label(TRY_AGAIN)
                            .on_click(move |_, _, cx| {
                                let _gone = model.update(cx, EnsemblrLinksModel::read_listed);
                            }),
                    )
                    .into_any_element(),
            )
        }
        Listing::Read | Listing::Unread => None,
    }
}
