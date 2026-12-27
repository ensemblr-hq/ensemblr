//! What issue pickup takes issues from, as the user approves it: each Issue link
//! by name with what it is, whose, and the teams it is narrowed to (ADR 0278),
//! and the repository of the forge (ADR 0280). The pickup page and the dialog
//! that chooses the automations Machine draw them.

use ensemblr_client::integrations::LinkRow;
use ensemblr_client::{PickupLinks, PickupRepository};
use ensemblr_core::integrations::{IssueSource, LinkKind, LinkTracker};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::settings_parts::{code, disclosure, note};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, ClickEvent, FontWeight, IntoElement as _, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use crate::strings::{issue_links as words, pickup};

/// The most links shown without folding them.
const SHOWN: usize = 6;

/// The mark of a thing of `kind` of `tracker`: a team's people, a Linear
/// project's box or a Kaneo project's board.
pub(crate) const fn mark(kind: LinkKind, tracker: LinkTracker) -> &'static str {
    match (tracker, kind) {
        (LinkTracker::Linear, LinkKind::Project) => "icons/box.svg",
        (LinkTracker::Linear, LinkKind::Container) => "icons/users.svg",
        (LinkTracker::Kaneo, _) => "icons/square-kanban.svg",
    }
}

/// `tracker` as issues' source.
pub(crate) const fn source(tracker: LinkTracker) -> IssueSource {
    match tracker {
        LinkTracker::Linear => IssueSource::Linear,
        LinkTracker::Kaneo => IssueSource::Kaneo,
    }
}

/// Every link of `links`, a line each, and for a tracker that takes no issue a
/// line that says so. More than [`SHOWN`] of them fold to their count, which
/// `toggle` opens and closes; `open` says which it is now, and `id` names it.
pub(crate) fn list(
    id: impl Into<SharedString>,
    links: &[PickupLinks],
    open: bool,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let count: usize = links.iter().map(|links| rows(links).len()).sum();
    let folds = count > SHOWN;
    let id = id.into();
    let fold = folds.then(|| {
        h_flex().child(
            disclosure(id.clone(), open, words::count(count), cx)
                .probe(id)
                .on_click(toggle),
        )
    });
    let shown = links
        .iter()
        .flat_map(|links| of_tracker(links, open || !folds, cx));
    v_flex()
        .gap_1()
        .children(fold)
        .children(shown)
        .into_any_element()
}

/// The line of the `repository` a pickup's forge issues come from, or why that
/// can't be told; `None` when no repository is read.
pub(crate) fn repository(repository: &PickupRepository, cx: &App) -> Option<AnyElement> {
    match repository {
        PickupRepository::Read { name } => name
            .as_ref()
            .map(|name| code(name.clone(), cx).into_any_element()),
        PickupRepository::Unknown { why } => {
            Some(note(pickup::run_notice(why), cx).into_any_element())
        }
    }
}

/// The rows of `links`; none for a pick that can't be read.
fn rows(links: &PickupLinks) -> &[LinkRow] {
    links.rows.as_deref().unwrap_or_default()
}

/// The lines of one tracker's `links`, its rows only when they are `shown`.
fn of_tracker(links: &PickupLinks, shown: bool, cx: &App) -> Vec<AnyElement> {
    let rows = rows(links);
    if rows.is_empty() {
        let none = pickup::scope_none(source(links.tracker));
        return vec![note(none, cx).into_any_element()];
    }
    rows.iter()
        .filter(|_| shown)
        .map(|row| line(row, links.tracker, cx))
        .collect()
}

/// The line of `row`, a link of `tracker`. Nothing in it is cut short, since the
/// user approves what it says.
fn line(row: &LinkRow, tracker: LinkTracker, cx: &App) -> AnyElement {
    let mark = Icon::default()
        .path(mark(row.kind, tracker))
        .size(px(14.))
        .text_color(cx.theme().muted_foreground);
    let name = div()
        .max_w_full()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .child(words::name(row, tracker));
    let what = words::row_line(row, tracker).map(|what| note(what, cx).max_w_full());
    h_flex()
        .items_start()
        .gap_2()
        .child(div().flex_none().pt(px(3.)).child(mark))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .gap_x_2()
                .child(name)
                .children(what),
        )
        .into_any_element()
}
