//! A Workspace's summary card, shown while it has no chat open (phase 7,
//! Builder A): what it is (its name, Project and branch), what its agents
//! are doing (the mark and the last line, the card's answer), and the
//! facts the user checks before starting work: its changes against the
//! Base branch, its setup script, its Sessions and its Permission mode.
//!
//! The card's words are worked out when the summaries' revision or the
//! selection changes, never in `render` (`docs/gpui.md` §Lists).

use ensemblr_client::WorkspaceSummary;
use ensemblr_core::activity::Mark;
use ensemblr_core::{Ownership, WorkspaceId};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, FontFeatures, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Sizable as _, h_flex, v_flex};

use crate::command::{self, CommandId, Ctx};
use crate::model::layout::TIMELINE_MAX;
use crate::model::workspaces::Store;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::strings::shell;
use crate::ui::status_mark::status_mark;

/// The card's padding.
const PADDING: f32 = 20.;

/// How far in a row's value starts.
const LABEL_WIDTH: f32 = 112.;

/// A row's height.
const ROW: f32 = 32.;

/// What the card says about one Workspace.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Card {
    mark: Mark,
    name: SharedString,
    /// What is happening to it, when it isn't simply ready.
    state: Option<&'static str>,
    project: Option<SharedString>,
    branch: SharedString,
    /// Where the branch came from: `from main`, `adopted`.
    source: SharedString,
    /// The agents' last line, or the sentence for none.
    last_line: SharedString,
    said: bool,
    rows: Vec<Row>,
}

/// One fact: its label, its value and a quieter note after it.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    label: &'static str,
    value: SharedString,
    note: Option<SharedString>,
}

impl Card {
    /// The card for `workspace`, from the summaries in `store`.
    pub(crate) fn of(store: &Store, workspace: WorkspaceId) -> Option<Self> {
        let summary = store.workspace(workspace)?;
        Some(Self::from_summary(
            summary,
            store
                .project(summary.project)
                .map(|project| project.name.to_string().into()),
            store.sessions_of(workspace).count(),
        ))
    }

    fn from_summary(
        summary: &WorkspaceSummary,
        project: Option<SharedString>,
        sessions: usize,
    ) -> Self {
        let base = summary.base.as_ref().map(ToString::to_string);
        let changes = summary.changes.map_or_else(
            || Row {
                label: shell::CHANGES,
                value: shell::CHANGES_UNKNOWN.into(),
                note: None,
            },
            |totals| Row {
                label: shell::CHANGES,
                value: shell::changes(totals.files, totals.added, totals.removed).into(),
                note: base
                    .as_deref()
                    .and_then(|base| shell::distance(totals.ahead, totals.behind, base))
                    .map(Into::into),
            },
        );
        let activity = &summary.activity;
        Self {
            mark: activity.mark,
            name: summary.name.to_string().into(),
            state: shell::work_state(summary.state),
            project,
            branch: summary.branch.to_string().into(),
            source: shell::branch_source(summary.ownership == Ownership::Adopted, base.as_deref())
                .into(),
            last_line: activity
                .last_line
                .clone()
                .map_or_else(|| shell::NO_LAST_LINE.into(), Into::into),
            said: activity.last_line.is_some(),
            rows: vec![
                changes,
                Row {
                    label: shell::SETUP,
                    value: shell::setup(summary.setup).into(),
                    note: None,
                },
                Row {
                    label: shell::AGENTS,
                    value: shell::agents(sessions, activity.running).into(),
                    note: None,
                },
                Row {
                    label: shell::PERMISSION,
                    value: shell::permission(summary.permission_mode).into(),
                    note: None,
                },
            ],
        }
    }
}

/// The landing card of the selected Workspace.
pub(crate) struct LandingView {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    /// The card, and the revision and selection it was made for.
    card: Option<Card>,
    made_for: Option<(u64, Option<WorkspaceId>)>,
    _subscription: Subscription,
}

impl LandingView {
    /// The landing card of `app`'s selected Workspace, following it;
    /// `layout` for what its actions may do.
    pub(crate) fn new(
        app: Entity<AppState>,
        layout: Entity<Layout>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |this, _, cx| this.refresh(cx));
        let mut view = Self {
            app,
            layout,
            card: None,
            made_for: None,
            _subscription: subscription,
        };
        view.refresh(cx);
        view
    }

    /// Makes the card again if the summaries or the selection changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        let now = (app.store().revision(), app.selected());
        if self.made_for == Some(now) {
            return;
        }
        let card = app
            .selected()
            .and_then(|workspace| Card::of(app.store(), workspace));
        self.made_for = Some(now);
        if self.card != card {
            self.card = card;
            cx.notify();
        }
    }
}

impl Render for LandingView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let Some(card) = &self.card else {
            return column()
                .justify_center()
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .text_size(px(14.))
                        .text_color(cx.theme().muted_foreground)
                        .child(shell::NOTHING_SELECTED),
                )
                .into_any_element();
        };
        let ctx = Ctx::of(self.app.read(cx), self.layout.read(cx).saved(), true);
        column()
            .justify_center()
            .child(
                frame(cx)
                    .child(header(card, cx))
                    .child(facts(card, cx))
                    .child(actions(&ctx)),
            )
            .into_any_element()
    }
}

/// The centred column the card sits in, as wide as the timeline will be.
fn column() -> gpui::Div {
    v_flex().size_full().items_center().px_6().py_8()
}

/// The card's frame: opaque on the panel, with the panel's hairline edge.
fn frame(cx: &App) -> gpui::Div {
    v_flex()
        .w_full()
        .max_w(px(TIMELINE_MAX))
        .gap_5()
        .p(px(PADDING))
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
}

/// The name, where the branch came from, and the last line.
fn header(card: &Card, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let mono = cx.theme().mono_font_family.clone();
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(20.))
                        .line_height(px(29.))
                        .line_clamp(2)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(card.name.clone()),
                )
                .when_some(card.state, |row, state| {
                    row.child(div().mt(px(4.5)).child(pill(state, cx)))
                }),
        )
        .child(
            h_flex()
                .min_w_0()
                .gap_1p5()
                .text_size(px(12.))
                .text_color(muted)
                .when_some(card.project.clone(), |row, project| {
                    row.child(div().flex_none().child(project))
                        .child(div().flex_none().child("·"))
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(mono)
                        .child(card.branch.clone()),
                )
                .child(div().flex_none().child("·"))
                .child(div().flex_none().child(card.source.clone())),
        )
        .child(
            h_flex()
                .mt_3()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .mt(px(4.))
                        .flex_none()
                        .child(status_mark(card.mark, cx)),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .line_clamp(2)
                        .text_color(if card.said {
                            cx.theme().foreground
                        } else {
                            muted
                        })
                        .child(card.last_line.clone()),
                ),
        )
}

/// The card's two actions: copy the branch's name, and show the Board.
fn actions(ctx: &Ctx) -> impl IntoElement {
    let button = |id: &'static str, label: &'static str, command: CommandId| {
        Button::new(id)
            .small()
            .label(label)
            .disabled(!command::availability(command, ctx).is_live())
            .on_click(move |_, window, cx| window.dispatch_action(command::action(command), cx))
    };
    h_flex()
        .flex_none()
        .gap_2()
        .child(
            button(
                "landing-copy-branch",
                shell::COPY_BRANCH,
                CommandId::CopyBranchName,
            )
            .outline(),
        )
        .child(button("landing-board", shell::SHOW_ON_BOARD, CommandId::ShowBoard).ghost())
}

/// The facts, one to a row: the label on the left, the value after it.
fn facts(card: &Card, cx: &App) -> impl IntoElement {
    let muted = cx.theme().muted_foreground;
    let figures = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    v_flex().children(card.rows.iter().map(|row| {
        h_flex()
            .h(px(ROW))
            .gap_3()
            .text_sm()
            .child(
                div()
                    .w(px(LABEL_WIDTH))
                    .flex_none()
                    .text_color(muted)
                    .child(row.label),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .gap_2()
                    .font_features(figures.clone())
                    .child(div().min_w_0().truncate().child(row.value.clone()))
                    .when_some(row.note.clone(), |value, note| {
                        value.child(div().flex_none().text_color(muted).child(note))
                    }),
            )
    }))
}

/// A neutral pill: what is happening to the Workspace.
fn pill(text: &'static str, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .h(px(20.))
        .px_2()
        .flex()
        .items_center()
        .rounded_full()
        .bg(cx.theme().muted)
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(text)
}

/// The card while the app connects: its frame, with flat bars where its
/// words will be, at their real heights, so nothing moves when they come
/// (the design language, §4.1: no shimmer).
pub(crate) fn skeleton(cx: &App) -> impl IntoElement {
    let bar = |width: f32, height: f32| {
        div()
            .w(px(width))
            .h(px(height))
            .rounded_md()
            .bg(cx.theme().skeleton)
    };
    let line = |height: f32, bar: gpui::Div| div().h(px(height)).flex().items_center().child(bar);
    column().justify_center().child(
        frame(cx)
            .child(
                v_flex()
                    .gap_1()
                    .child(line(29., bar(260., 20.)))
                    .child(line(17., bar(220., 11.)))
                    .child(div().mt_3().child(line(20., bar(380., 13.)))),
            )
            .child(v_flex().children([150., 110., 90., 200.].map(|width| {
                h_flex()
                    .h(px(ROW))
                    .gap_3()
                    .child(div().w(px(LABEL_WIDTH)).child(bar(64., 11.)))
                    .child(bar(width, 11.))
            })))
            .child(
                h_flex()
                    .gap_2()
                    .child(bar(132., 22.5))
                    .child(bar(100., 22.5)),
            ),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use ensemblr_client::{ChangeTotals, SetupState, WorkState, WorkspaceSummary};
    use ensemblr_core::activity::Activity;
    use ensemblr_core::{
        BaseBranch, BoardColumn, BranchName, Lifecycle, NameState, Ownership, ProjectId,
        WorkspaceId, WorkspaceName,
    };

    use super::Card;
    use crate::strings::shell;

    /// A live Workspace with changes, for view tests.
    pub(crate) fn summary() -> WorkspaceSummary {
        WorkspaceSummary {
            id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d01"
                .parse::<WorkspaceId>()
                .unwrap(),
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00"
                .parse::<ProjectId>()
                .unwrap(),
            name: WorkspaceName::new("fix-the-login-redirect").unwrap(),
            naming: NameState::default(),
            branch: BranchName::new("you/fix-the-login-redirect").unwrap(),
            ownership: Ownership::Cut,
            base: Some(BaseBranch::new("main").unwrap()),
            column: BoardColumn::InProgress,
            rank: String::new(),
            pinned: false,
            lifecycle: Lifecycle::Live,
            state: WorkState::Ready,
            setup: SetupState::Succeeded,
            changes: Some(ChangeTotals {
                files: 9,
                added: 412,
                removed: 38,
                ahead: 3,
                behind: 0,
            }),
            permission_mode: ensemblr_core::permission::PermissionMode::default(),
            activity: Activity::default(),
            pr: None,
        }
    }

    #[test]
    fn the_card_says_what_the_summary_says() {
        let card = Card::from_summary(&summary(), Some("web".into()), 2);
        assert_eq!(card.source, "from main");
        assert_eq!(card.last_line, shell::NO_LAST_LINE);
        assert!(!card.said);
        let rows: Vec<(&str, String, Option<String>)> = card
            .rows
            .iter()
            .map(|row| {
                (
                    row.label,
                    row.value.to_string(),
                    row.note.as_ref().map(ToString::to_string),
                )
            })
            .collect();
        assert_eq!(
            rows[0],
            (
                shell::CHANGES,
                "+412 −38 · 9 files".to_owned(),
                Some("3 commits ahead of main".to_owned())
            )
        );
        assert_eq!(rows[1].1, "Succeeded");
        assert_eq!(rows[2].1, "2 sessions");
    }

    #[test]
    fn changes_not_worked_out_say_so_rather_than_zero() {
        let card = Card::from_summary(
            &WorkspaceSummary {
                changes: None,
                ..summary()
            },
            None,
            0,
        );
        assert_eq!(card.rows[0].value, shell::CHANGES_UNKNOWN);
        assert_eq!(card.rows[0].note, None);
    }
}
