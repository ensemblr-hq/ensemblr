//! The pieces every Settings pane is built from: a section with its title,
//! a bordered group of rows, a row, a note, a status and key caps. The
//! Automation editor builds its form from the same section, group, row,
//! note and alert, so the two read alike.
//!
//! The generic ones are `ensemblr_ui::settings_parts`, which Ensemblr's
//! Settings are built from too (ADR 0116); what knows Concierge's model,
//! the Harness section, the status dot and the loading state, is here.

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
pub(crate) use ensemblr_ui::settings_parts::{
    alert, alert_of, caps_of_trigger, chips, code, dimmable_row, fact, group, key_caps, note,
    note_with_code, one_line_row, row, rules, section, sections, with_code,
};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Div, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div,
    px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};

use crate::model::diagnostics::status::{Status, Tone};
use crate::model::status::Connection;
use crate::state::app::NOT_CONNECTED;
use crate::state::loading::Loading;
use crate::ui::harness_mark::harness_mark;
use crate::ui::parts::muted;
use crate::words::{msg, tr_with};
use ensemblr_lang::Msg;

/// How wide a status dot is.
const DOT_SIZE: f32 = 7.;

/// The space between a status dot and its word.
const DOT_GAP: f32 = 8.;

/// One Harness's section: its mark before its name, as Skills shows a
/// Harness, then an optional line, over `body`. It is laid out as
/// [`section`] is.
pub(crate) fn harness_section(
    harness: Harness,
    line: Option<&'static str>,
    body: impl IntoElement,
    cx: &App,
) -> Div {
    let title = h_flex()
        .gap_2()
        .child(harness_mark(harness).small())
        .child(harness.to_string());
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .px_4()
                .gap_1()
                .child(title.text_section())
                .children(line.map(|line| note(line, cx))),
        )
        .child(body)
}

/// A status: a dot in its tone's colour and its word, with the reason, if
/// any, on a muted line under the word.
pub(super) fn status(status: &Status, cx: &App) -> AnyElement {
    let color = match status.tone {
        Tone::Good => cx.theme().success,
        Tone::Warning => cx.theme().warning,
        Tone::Danger => cx.theme().danger,
        Tone::Muted => cx.theme().muted_foreground,
    };
    v_flex()
        .gap_1()
        .child(
            h_flex()
                .gap(px(DOT_GAP))
                .child(
                    div()
                        .size(px(DOT_SIZE))
                        .flex_none()
                        .rounded_full()
                        .bg(color),
                )
                .child(status.word.clone()),
        )
        .children(
            status
                .reason
                .clone()
                .map(|reason| note(reason, cx).pl(px(DOT_SIZE + DOT_GAP))),
        )
        .children(status.command.clone().map(|command| {
            div()
                .pl(px(DOT_SIZE + DOT_GAP))
                .child(ensemblr_ui::parts::command_chip(
                    SharedString::from(format!("status-command-{command}")),
                    command,
                    cx,
                ))
        }))
        .into_any_element()
}

/// What a pane says while its model has nothing to show yet.
pub(crate) struct Waiting {
    /// The id of the button that loads again.
    pub(crate) retry: &'static str,
    /// What failed, before the reason.
    pub(crate) failed: Msg,
    /// What is happening while it loads.
    pub(crate) loading: Msg,
}

/// What a pane shows while `model` has nothing to show yet: that Concierge
/// isn't connected, why loading failed with a way to try again, or that it
/// is still loading.
pub(crate) fn waiting<M: Loading>(model: &Entity<M>, words: &Waiting, cx: &App) -> AnyElement {
    let read = model.read(cx);
    if *read.app().read(cx).connection() != Connection::Ready {
        return muted(NOT_CONNECTED, cx).into_any_element();
    }
    let Some(failed) = read.load_failed() else {
        return muted(words.loading.get(), cx).into_any_element();
    };
    let model = model.clone();
    let retry = Button::new(words.retry)
        .dense()
        .outline()
        .label(msg("settings-parts-try-again"))
        .on_click(move |_, _, cx| model.update(cx, M::load));
    v_flex()
        .gap_3()
        .child(alert(
            IconName::CircleAlert,
            cx.theme().danger,
            tr_with(
                "settings-parts-failed-with-reason",
                &[("what", words.failed.into()), ("reason", failed.into())],
            ),
            cx,
        ))
        // As wide as its label, at the start of the line, as Settings'
        // other recovery buttons are.
        .child(h_flex().child(retry))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use gpui::{
        AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _,
        Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px, size,
    };

    use super::{caps_of_trigger, group, row};

    /// The least room the shared row keeps for its words beside its control
    /// (`ensemblr_ui::settings_parts`' `WORDS_ROOM`).
    const WORDS_ROOM: f32 = 160.;

    /// A Settings pane `width` wide holding one row, its control a field
    /// as wide as Account's.
    struct Pane {
        width: f32,
    }

    impl Render for Pane {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let field: AnyElement = div()
                .debug_selector(|| "row-field".to_owned())
                .w(px(300.))
                .max_w_full()
                .h(px(24.))
                .into_any_element();
            div().w(px(self.width)).child(group(
                vec![row(
                    "Code",
                    Some("Six digits, from the email.".into()),
                    field,
                    None,
                    cx,
                )],
                cx,
            ))
        }
    }

    /// Where the row's words and its field were drawn, in a pane `width`
    /// wide.
    fn drawn(width: f32, cx: &mut TestAppContext) -> (Bounds<Pixels>, Bounds<Pixels>) {
        let (_, cx): (_, &mut VisualTestContext) = cx.add_window_view(|_, _| Pane { width });
        cx.simulate_resize(size(px(1200.), px(800.)));
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        (
            cx.debug_bounds("row-words").unwrap(),
            cx.debug_bounds("row-field").unwrap(),
        )
    }

    #[gpui::test]
    fn a_narrow_row_puts_its_control_under_its_label_rather_than_squeeze_it(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (words, field) = drawn(700., cx);
        assert!(field.left() >= words.right(), "wide: {words:?} {field:?}");
        assert!(field.top() < words.bottom(), "wide: {words:?} {field:?}");

        let (words, field) = drawn(260., cx);
        // The label keeps the row's width, not a sliver a letter wide.
        assert!(words.size.width >= px(WORDS_ROOM), "narrow: {words:?}");
        assert!(field.top() >= words.bottom(), "narrow: {words:?} {field:?}");
        // The field gives way to the pane rather than run past it.
        assert!(field.right() <= px(260.), "narrow: {field:?}");
    }

    #[test]
    fn a_desktops_trigger_splits_into_caps() {
        assert_eq!(caps_of_trigger("Ctrl+Alt+Space"), ["Ctrl", "Alt", "Space"]);
        assert_eq!(caps_of_trigger("Meta+ +"), ["Meta"]);
        assert_eq!(caps_of_trigger("F12"), ["F12"]);
        assert_eq!(caps_of_trigger("⌃⌥Space"), ["⌃", "⌥", "Space"]);
        assert_eq!(caps_of_trigger("⌘⇧S"), ["⌘", "⇧", "S"]);
        assert_eq!(caps_of_trigger(""), Vec::<String>::new());
    }
}
