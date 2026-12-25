//! The plan's review (0.2 #218: the decision bar is the composer's header):
//! while a plan waits, its title with Open plan, then Hand off, Refine and
//! Approve (the one primary) beside why the draft waits; while it is being
//! refined, one slim line. In the timeline, the Plan card (title, path
//! chip, revision, the Markdown cut near twelve lines with Show more) and
//! the decision's line between two hairlines.

use ensemblr_client::PlanAnswer;
use ensemblr_core::activity::{Mark, NeedsYou};
use ensemblr_core::plan::PlanDecision;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use crate::model::agent::modes::{Review, body, clamped};
use crate::model::chat::TabKey;
use crate::model::chat::timeline::rows::EntryRow;
use crate::state::agent::modes as state;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::agent::modes as words;
use crate::ui::status_mark::status_mark;

/// The Hand off menu's width, the model picker's.
const MENU_WIDTH: f32 = 260.;

/// The parts of a Plan card's row in the timeline's text cache: the cut
/// plan and the whole of it.
const CUT_PART: u32 = 0;
const WHOLE_PART: u32 = 1;

/// The plan's review bar, the composer's header while the open tab's plan
/// waits ("Plan ready for review", Open plan, Approve, Refine, Hand off)
/// or is being refined.
pub(crate) fn plan_bar(composer: &Entity<ComposerState>, cx: &App) -> Option<AnyElement> {
    let review = state::facts(composer, cx).review?;
    let TabKey::Session(session) = composer.read(cx).tab() else {
        return None;
    };
    Some(match review {
        Review::Pending { title, revision } => {
            pending(composer, session, (&title, revision.is_some()), cx)
        }
        Review::Refining => refining(cx),
    })
}

/// The bar while the plan waits, titled by the first of `plan`; its
/// decisions wait, as while one is on its way, until the second says the
/// tab has the plan's revision to answer.
fn pending(
    composer: &Entity<ComposerState>,
    session: ensemblr_core::SessionId,
    (title, known): (&str, bool),
    cx: &App,
) -> AnyElement {
    let app = composer.read(cx).app().clone();
    let deciding = state::deciding(session, cx) || !known;
    let theme = cx.theme();
    let answer = |answer: PlanAnswer| {
        let app = app.clone();
        move |_: &gpui::ClickEvent, window: &mut gpui::Window, cx: &mut App| {
            state::answer(&app, session, answer.clone(), window.window_handle(), cx);
        }
    };
    let open = {
        let composer = composer.downgrade();
        Button::new("plan-open")
            .ghost()
            .dense()
            .icon(Icon::new(gpui::assets::IconName::FileText))
            .label(words::OPEN_PLAN)
            .tip(words::OPEN_PLAN_DOES)
            .on_click(move |_, window, cx| {
                if let Some(composer) = composer.upgrade() {
                    super::open_plan(&composer, window.window_handle(), cx);
                }
            })
    };
    v_flex()
        .id("plan-review")
        .w_full()
        .gap_1()
        .px_3()
        .py_2()
        .rounded_xl()
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .shadow_sm()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(status_mark(
                    Mark::NeedsYou {
                        why: NeedsYou::Plan,
                    },
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.foreground)
                        .child(words::plan_ready(title)),
                )
                .child(open),
        )
        .child(
            h_flex()
                .w_full()
                .flex_wrap()
                .gap_x_3()
                .gap_y_1()
                .justify_between()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(160.))
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(words::LOCKED),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .ml_auto()
                        .gap_2()
                        .child(hand_off(composer, &answer, deciding))
                        .child(
                            Button::new("plan-refine")
                                .outline()
                                .dense()
                                .label(words::REFINE)
                                .tip(words::REFINE_DOES)
                                .disabled(deciding)
                                .on_click(answer(PlanAnswer::Refine)),
                        )
                        .child(
                            Button::new("plan-approve")
                                .primary_action(!deciding, cx)
                                .dense()
                                .label(words::APPROVE)
                                .tip(words::APPROVE_DOES)
                                .loading(deciding)
                                .on_click(answer(PlanAnswer::Approve { message: None })),
                        ),
                ),
        )
        .into_any_element()
}

/// Hand off, a menu: on this chat's model, or on one of the catalogue's.
fn hand_off<H>(
    composer: &Entity<ComposerState>,
    answer: &impl Fn(PlanAnswer) -> H,
    deciding: bool,
) -> impl IntoElement
where
    H: Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static,
{
    let same = std::rc::Rc::new(answer(PlanAnswer::HandOff { model: None }));
    let picks = std::rc::Rc::new({
        let composer = composer.downgrade();
        move |model: String, window: &mut gpui::Window, cx: &mut App| {
            let Some(composer) = composer.upgrade() else {
                return;
            };
            let (app, tab) = {
                let state = composer.read(cx);
                (state.app().clone(), state.tab())
            };
            if let TabKey::Session(session) = tab {
                let answer = PlanAnswer::HandOff { model: Some(model) };
                state::answer(&app, session, answer, window.window_handle(), cx);
            }
        }
    });
    let composer = composer.downgrade();
    Button::new("plan-hand-off")
        .outline()
        .dense()
        .label(words::HAND_OFF)
        .tip(words::HAND_OFF_DOES)
        .probe("plan-hand-off")
        .disabled(deciding)
        .dropdown_caret(true)
        // The bar sits just above the composer at the window's foot: the
        // menu opens upward, never slid back over its own button.
        .dropdown_menu_with_anchor(gpui::Anchor::BottomRight, move |menu, window, cx| {
            let same = std::rc::Rc::clone(&same);
            // Same model is what a hand-off does unless the user picks
            // another, so it carries the check.
            let mut rows = Menu::new().row(
                Row::new(words::SAME_MODEL)
                    .checked(true)
                    .on_click(move |event, window, cx| same(event, window, cx)),
            );
            let catalogue = composer
                .upgrade()
                .and_then(|composer| composer.read(cx).catalogue().cloned())
                .unwrap_or_default();
            for group in catalogue.groups {
                rows = rows.heading(group.provider.clone());
                for model in group.models {
                    let picks = std::rc::Rc::clone(&picks);
                    let id = model.id.clone();
                    rows = rows.row(
                        Row::new(model.display_name.clone())
                            .on_click(move |_, window, cx| picks(id.clone(), window, cx)),
                    );
                }
            }
            rows.build(
                menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
                window,
                cx,
            )
        })
}

/// The slim line while the user refines the plan.
fn refining(cx: &App) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .id("plan-refining")
        .w_full()
        .h(px(28.))
        .gap_2()
        .px_3()
        .rounded_lg()
        .bg(theme.muted)
        .text_small()
        .text_color(theme.muted_foreground)
        .child(Icon::new(gpui::assets::IconName::Pencil).size(px(14.)))
        .child(div().min_w_0().truncate().child(words::REFINING))
        .into_any_element()
}

/// The timeline's Plan card: the title, a path chip, the Markdown collapsed
/// near twelve lines with Show more, the revision. Its links open as an
/// answer's do, `workspace`'s files in a preview tab.
pub(crate) fn plan_card(
    entry: &EntryRow,
    timeline: &Entity<SessionTimeline>,
    workspace: Option<ensemblr_core::WorkspaceId>,
    cx: &mut App,
) -> Option<AnyElement> {
    let EntryKind::Plan {
        title,
        path,
        revision,
        markdown,
    } = &entry.entry.kind
    else {
        return None;
    };
    let seq = entry.entry.seq;
    let opened = {
        let timeline = timeline.read(cx);
        // Entries count from 1, so seq 0 is never toggled: it says the default.
        timeline.is_expanded(seq) != timeline.is_expanded(TimelineSeq(0))
    };
    let whole = body(markdown, title);
    let cut = clamped(whole);
    let (part, shown) = match cut {
        Some(head) if !opened => (CUT_PART, head),
        _ => (WHOLE_PART, whole),
    };
    let text = timeline.update(cx, |timeline, cx| timeline.text(seq, part, shown, cx));
    let parsing = timeline.read(cx).is_parsing(seq, part);
    let theme = cx.theme();
    let body = if parsing {
        skeleton(cx)
    } else {
        div()
            .id(("plan-text", seq.0))
            .w_full()
            .text_reading()
            .child(
                TextView::new(&text)
                    .selectable(true)
                    .on_link_click(crate::ui::chat::attachment::on_link(
                        workspace,
                        Some(timeline.read(cx).session()),
                    ))
                    .plugin(ensemblr_ui::markdown::Answer)
                    // The card's title outranks the plan's own headings.
                    .style(
                        ensemblr_ui::markdown::answer_style(ensemblr_ui::type_ramp::READING)
                            .heading_font_size(|_, _| px(ensemblr_ui::type_ramp::READING.size)),
                    ),
            )
            .into_any_element()
    };
    let more = cut.map(|_| {
        let timeline = timeline.downgrade();
        Button::new(("plan-more", seq.0))
            .text()
            .dense()
            .label(if opened {
                words::SHOW_LESS
            } else {
                words::SHOW_MORE
            })
            .on_click(move |_, _, cx| {
                let _gone = timeline.update(cx, |timeline, cx| timeline.toggle(seq, cx));
            })
    });
    Some(
        v_flex()
            .id(("plan-card", seq.0))
            .w_full()
            .gap_2()
            .px_3()
            .pt_3()
            .pb_2()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(card_header(title, path, *revision, cx))
            .child(body)
            .when_some(more, |card, more| card.child(h_flex().child(more)))
            .into_any_element(),
    )
}

/// A Plan card's title and revision over its path's chip.
fn card_header(title: &str, path: &str, revision: u32, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_2()
        .child(
            h_flex()
                .w_full()
                .gap_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_heading()
                        .child(title.to_owned()),
                )
                .child(
                    crate::ui::chat::timeline::row::tabular(div())
                        .flex_none()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(words::revision(revision)),
                ),
        )
        .child(
            h_flex().child(
                div()
                    .flex_none()
                    .max_w_full()
                    .truncate()
                    .h(px(20.))
                    .px_2()
                    .rounded_full()
                    .bg(theme.muted)
                    .font_family(theme.mono_font_family.clone())
                    .text_small()
                    .flex()
                    .items_center()
                    .text_color(theme.muted_foreground)
                    .child(path.to_owned()),
            ),
        )
}

/// A plan still parsing in the background: flat bars at its line height.
fn skeleton(cx: &App) -> AnyElement {
    v_flex()
        .w_full()
        .gap_2()
        .py_1()
        .children([1., 0.9, 0.62].map(|width| {
            div()
                .h(px(10.))
                .w(relative(width))
                .rounded_sm()
                .bg(cx.theme().muted)
        }))
        .into_any_element()
}

/// The timeline's line for a decision on the plan, between two hairlines.
#[expect(
    clippy::unnecessary_wraps,
    reason = "phase 11's seam answers an Option, which step 0's answered None"
)]
pub(crate) fn plan_decided(decision: PlanDecision, cx: &App) -> Option<AnyElement> {
    let rule = || div().flex_1().h(px(1.)).bg(cx.theme().border);
    Some(
        h_flex()
            .w_full()
            .h(px(20.))
            .gap_3()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(rule())
            .child(div().flex_none().child(words::decided(decision)))
            .child(rule())
            .into_any_element(),
    )
}
