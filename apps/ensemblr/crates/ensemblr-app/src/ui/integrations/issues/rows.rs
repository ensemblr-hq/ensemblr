//! One row of the Issues view's list.

use ensemblr_core::integrations::{IssueSource, TrackerIssue};
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

use super::ROW_HEIGHT;
use crate::model::issue_mark::{of_issue, state_label};
use crate::model::issues::Listed;
use crate::model::issues::OpenIssue;
use crate::model::issues::forge_open::ForgeRef;
use crate::model::issues::origin::forge_of;
use crate::state::app::AppState;
use crate::strings::integrations::linear as words;

/// The leading slot a row's state mark sits in: the mark and the gap to the
/// title.
const MARK_SLOT: f32 = ensemblr_ui::status_mark::SIZE + ensemblr_ui::space::INLINE;

/// The least room an issue's number takes, so Project starts on one edge
/// down the list ("TSC-1234" at the small size).
const ID_SLOT: f32 = 64.;

/// [`ID_SLOT`] in a list of GitHub and GitLab issues alone ("#1234").
const FORGE_ID_SLOT: f32 = 36.;

/// Returns the room each number of `issues` takes: one width for the whole
/// list, so that the places after them start on one edge, and the narrow one
/// when no number is longer than a forge's.
pub(super) fn id_slot(issues: &[Listed]) -> f32 {
    if issues.iter().all(|issue| forge_of(issue).is_some()) {
        FORGE_ID_SLOT
    } else {
        ID_SLOT
    }
}

/// Returns where `issue` lives, as the second line of its row says it: a
/// GitHub or GitLab issue's repository and its owner, else its project and its
/// organization.
pub(super) fn place(issue: &TrackerIssue) -> String {
    if forge_of(issue).is_some() {
        return issue
            .container
            .as_ref()
            .map(|repository| {
                let owner = repository
                    .key
                    .rsplit_once('/')
                    .map(|(owner, _)| owner.to_owned());
                [Some(repository.name.clone()), owner]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ")
            })
            .unwrap_or_default();
    }
    [
        Some(
            issue
                .project_name
                .clone()
                .unwrap_or_else(|| words::NO_PROJECT.to_string()),
        ),
        issue.owner.as_ref().map(|owner| owner.name.clone()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// Renders `issue` using `selected`, `app` and `cx`, its number in the
/// `id_slot` of its list; returns its interactive list row. Its element ids come from the issue's page, since `#42` repeats
/// across repositories.
pub(super) fn issue_row(
    listed: &Listed,
    selected: bool,
    id_slot: f32,
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let issue: &TrackerIssue = listed;
    let forge = forge_of(issue).map(|_| ForgeRef {
        url: issue.url.clone(),
        id: match listed {
            Listed::Forge(row) => row.id.clone(),
            Listed::Copy(_) => app
                .read(cx)
                .issues()
                .held_forge()
                .filter(|held| held.url == issue.url)
                .and_then(|held| held.id),
        },
    });
    let identifier = issue.identifier.clone();
    let reference = OpenIssue::reference(issue);
    let account = issue.account;
    let app = app.clone();
    let muted = ensemblr_ui::ink::meta(cx);
    let mark = div()
        .id(SharedString::from(format!("linear-state-{reference}")))
        .flex_none()
        .w(px(MARK_SLOT))
        .tip(state_label(issue).to_owned())
        .child(ensemblr_ui::status_mark::issue_mark(of_issue(issue), cx));
    let selector = format!("issue-row-{reference}");
    let tile = v_flex()
        .id(SharedString::from(format!("linear-issue-{reference}")))
        .debug_selector(move || selector)
        .size_full()
        .px_3()
        .justify_center()
        .rounded_md()
        .cursor_pointer()
        .when(selected, |row| row.bg(Fill::Selected.color(cx)))
        .when(!selected, |row| {
            row.hover(|row| row.bg(Fill::Hover.color(cx)))
        })
        .child(
            h_flex()
                .items_center()
                .child(mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(if selected {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(cx.theme().foreground)
                        .child(issue.title.clone()),
                )
                .child(source_mark(issue, &reference, muted)),
        )
        .child(
            h_flex()
                .pl(px(MARK_SLOT))
                .gap_2()
                .text_small()
                .text_color(muted)
                .child(div().flex_none().min_w(px(id_slot)).child(identifier))
                .child(div().flex_1().min_w_0().truncate().child(place(issue))),
        )
        .on_click(move |_, _, cx| {
            let (reference, forge) = (reference.clone(), forge.clone());
            app.update(cx, |app, cx| match forge {
                Some(issue) => app.open_forge_issue(issue, cx),
                None => app.open_linear_issue(account, reference, cx),
            });
        })
        .reachable();
    div()
        .h(px(ROW_HEIGHT))
        .w_full()
        .px_2()
        .child(tile)
        .into_any_element()
}

/// Returns the mark at the row's end of the tracker or forge `issue` is from,
/// in `ink`. `reference` names its element.
fn source_mark(issue: &TrackerIssue, reference: &str, ink: gpui::Hsla) -> AnyElement {
    let icon = match issue.key.source() {
        IssueSource::Linear => Icon::default().path("icons/linear.svg"),
        IssueSource::Kaneo => Icon::default().path("icons/kaneo.svg"),
        IssueSource::Github => {
            crate::ui::forge_mark::forge_icon(Some(ensemblr_core::forge::Forge::Github))
        }
        IssueSource::Gitlab => {
            crate::ui::forge_mark::forge_icon(Some(ensemblr_core::forge::Forge::Gitlab))
        }
    };
    div()
        .id(SharedString::from(format!(
            "issue-account-mark-{reference}"
        )))
        .flex_none()
        .pl_2()
        .text_color(ink)
        .child(icon.small())
        .into_any_element()
}
