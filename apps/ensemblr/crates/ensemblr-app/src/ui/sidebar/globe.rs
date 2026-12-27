//! The footer's globe: it shows while the app has more than one Environment
//! and opens a popover listing every one of them, This Machine first (phase
//! 19, ADR 0189). A badge marks it only for a real error, an Environment that
//! needs an update; a Machine that sleeps never does. A down row's details sit
//! under it, small and muted.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::status_mark::{Shape, Tone as MarkTone, mark, tone_color};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Context, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::popover::Popover;
use gpui_component::{ActiveTheme as _, Icon, h_flex, v_flex};

use super::{OpenPopover, Sidebar};
use crate::command::settings::OpenSettingsPane;
use crate::model::environment_picker::{self as picker, Down, EnvState};
use crate::state::app::AppState;
use crate::state::environments::Slot;
use crate::strings::picker as words;

/// The popover's width.
const POPOVER_WIDTH: f32 = 300.;

/// A row's height: a dense row's, as the sidebar section's was.
const ROW_HEIGHT: f32 = ensemblr_ui::space::rows::DENSE;

/// The most lines of an error shown under a row.
const DETAIL_LINES: usize = 3;

/// The badge's diameter.
const BADGE: f32 = 7.;

/// The globe and its popover, or `None` while the app has only its own
/// Environment. `app` gives the Environment rows, `sidebar` says whether
/// the popover is open, and `cx` gives the theme and the popover's listener.
pub(super) fn globe(
    sidebar: &Sidebar,
    app: &AppState,
    cx: &Context<'_, Sidebar>,
) -> Option<AnyElement> {
    let rows = app.listed_environments();
    if rows.is_empty() {
        return None;
    }
    let badge = picker::badged(&rows).then(|| tone_color(MarkTone::Failed, cx));
    let trigger = Button::new("environments")
        .ghost()
        .dense()
        .probe("environments")
        .w(px(ensemblr_ui::parts::DENSE_CONTROL))
        .tip(words::globe_tip(picker::worst(&rows)))
        .child(
            div()
                .relative()
                .child(Icon::new(gpui::assets::IconName::Globe))
                .when_some(badge, |icon, color| {
                    icon.child(
                        div()
                            .absolute()
                            .top(px(-2.))
                            .right(px(-2.))
                            .size(px(BADGE))
                            .rounded_full()
                            .bg(color)
                            .border_1()
                            .border_color(cx.theme().sidebar),
                    )
                }),
        );
    let app = sidebar.app.clone();
    Some(
        ensemblr_ui::chrome::overlay(Popover::new("environments-popover"), cx)
            .anchor(Anchor::BottomLeft)
            .offset(px(ensemblr_ui::parts::POPOVER_OFFSET))
            .open(sidebar.popover == Some(OpenPopover::Environments))
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                this.set_popover_open(OpenPopover::Environments, *open, cx);
            }))
            .trigger(trigger)
            .content(move |_, _, cx| panel(&rows, &app, cx))
            .child(super::footer::top_probe(cx))
            .into_any_element(),
    )
}

/// The popover: one row per Environment, then the way to its settings.
fn panel(rows: &[Down], app: &gpui::Entity<AppState>, cx: &App) -> AnyElement {
    v_flex()
        .w(px(POPOVER_WIDTH))
        .gap_1()
        .children(rows.iter().map(|row| environment(row, app, cx)))
        .child(
            v_flex()
                .mt_1()
                .pt_2()
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex().child(
                        Button::new("environments-settings")
                            .outline()
                            .dense()
                            .label(words::OPEN_SETTINGS)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(
                                    Box::new(OpenSettingsPane {
                                        pane: ensemblr_core::setup::SettingsPane::Environments,
                                    }),
                                    cx,
                                );
                            }),
                    ),
                ),
        )
        .into_any_element()
}

/// One Environment: its row, and under a down one what went wrong.
fn environment(row: &Down, app: &gpui::Entity<AppState>, cx: &App) -> AnyElement {
    let tag = slot_tag(row.slot);
    let lines = detail_lines(row);
    v_flex()
        .child(line(row, tag, app, cx))
        .when(!lines.is_empty(), |block| {
            block.child(
                v_flex()
                    .pl(px(28.))
                    .pr_2()
                    .pb_1()
                    .children(lines.into_iter().map(|text| {
                        div()
                            .truncate()
                            .text_small()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_color(cx.theme().muted_foreground)
                            .child(text)
                    })),
            )
        })
        .into_any_element()
}

/// Returns the popover's row for `row`, the one `tag` numbers, drawn in
/// `cx`'s theme: mark, name, state; an unreachable one retries on a click
/// through `app`.
fn line(row: &Down, tag: u64, app: &gpui::Entity<AppState>, cx: &App) -> AnyElement {
    let slot = row.slot;
    let app = app.clone();
    let ready = row.state == EnvState::Ready;
    let retry = row.state == EnvState::Unreachable;
    let muted = cx.theme().muted_foreground;
    let glyph = match row.state {
        EnvState::Ready => mark(Shape::Finished, MarkTone::Finished, cx),
        EnvState::Connecting => mark(Shape::Working, MarkTone::Ink, cx),
        EnvState::Incompatible(_) => mark(Shape::Failed, MarkTone::Failed, cx),
        _ => mark(Shape::Pending, MarkTone::Idle, cx),
    };
    let said: SharedString = match (row.state, &row.same_as) {
        (EnvState::Ready, _) => words::CONNECTED.into(),
        (EnvState::Duplicate(_), Some(name)) => words::same_as(name).into(),
        (state, _) => words::state(state).into(),
    };
    h_flex()
        .id(ElementId::NamedInteger("environment-row".into(), tag))
        .probe(format!("environment-row-{tag}"))
        .h(px(ROW_HEIGHT))
        .gap_2()
        .px_1()
        .rounded_md()
        .text_body()
        .when(!ready, |row| row.text_color(muted))
        .when(retry, |row| {
            row.cursor_pointer()
                .tip(words::RETRY_TIP)
                .hover(|style| style.bg(ensemblr_ui::nav_row::hover_bg(cx)))
                .on_click(move |_, _, cx| {
                    app.update(cx, |app, cx| app.reconnect_environment(slot, cx));
                })
        })
        .child(div().flex_none().child(glyph))
        .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
        .child(div().flex_none().text_small().text_color(muted).child(said))
        .into_any_element()
}

/// What went wrong, for a row that is down: the update's words, or the last
/// [`DETAIL_LINES`] of `ssh`'s own or of the log, where the reason usually
/// is. Nothing for a Ready, dialing or duplicate one, and nothing when
/// nothing came back.
fn detail_lines(row: &Down) -> Vec<String> {
    match row.state {
        EnvState::Incompatible(Some(ensemblr_client::Older::App)) if row.slot == Slot::Own => {
            vec![ensemblr_ui::updates::reopen_label().to_owned()]
        }
        EnvState::Incompatible(older) => {
            vec![crate::strings::environments::mismatch(&row.name, older)]
        }
        EnvState::Unreachable => {
            let from = row.details.len().saturating_sub(DETAIL_LINES);
            row.details.iter().skip(from).cloned().collect()
        }
        _ => Vec::new(),
    }
}

/// A stable number for a row's element ids.
const fn slot_tag(slot: Slot) -> u64 {
    match slot {
        Slot::Own => 0,
        Slot::Other(at) => at as u64 + 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn down(state: EnvState, details: &[&str]) -> Down {
        Down {
            slot: Slot::Other(0),
            name: "Mini".to_owned(),
            state,
            details: details.iter().map(|line| (*line).to_owned()).collect(),
            same_as: None,
        }
    }

    #[test]
    fn a_sleeping_machine_shows_at_most_three_lines_of_why() {
        let row = down(EnvState::Unreachable, &["a", "b", "c", "d"]);
        assert_eq!(detail_lines(&row), ["b", "c", "d"]);
    }

    #[test]
    fn a_ready_dialing_or_silent_row_has_no_details() {
        assert_eq!(
            detail_lines(&down(EnvState::Ready, &["x"])),
            Vec::<String>::new()
        );
        assert_eq!(
            detail_lines(&down(EnvState::Connecting, &["x"])),
            Vec::<String>::new()
        );
        assert_eq!(
            detail_lines(&down(EnvState::Unreachable, &[])),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_update_row_says_what_to_update() {
        let row = down(EnvState::Incompatible(None), &["ignored"]);
        assert_eq!(
            detail_lines(&row),
            [crate::strings::environments::mismatch("Mini", None)]
        );
    }

    #[test]
    fn a_newer_local_daemon_asks_to_reopen_the_app() {
        let older = Some(ensemblr_client::Older::App);
        let remote = down(EnvState::Incompatible(older), &[]);
        let local = Down {
            slot: Slot::Own,
            ..remote.clone()
        };
        assert_eq!(detail_lines(&local), [ensemblr_ui::updates::reopen_label()]);
        assert_eq!(
            detail_lines(&remote),
            [crate::strings::environments::mismatch("Mini", older)]
        );
    }
}
