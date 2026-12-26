//! A few short choices side by side in one track, the chosen one raised:
//! Theme's System, Light and Dark. It keys like [`super::radios`]: one Tab
//! stop, the arrows move the ring, Space or Enter chooses, a click chooses
//! at once. A choice's line, when it has one, is its tooltip.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, hsla, px,
};
use gpui_component::{ActiveTheme as _, ThemeStyled as _, h_flex};

use super::{Choice, Choose, Radios, keyed, ringed};
use crate::parts::DENSE_CONTROL;
use crate::tooltip::Tipped as _;
use crate::type_ramp::TypeRamp as _;

/// The room between the track's edge and the raised choice.
pub const INSET: f32 = 2.;

/// `choices` as segments of one track, `list.chosen` raised. `choose` runs
/// with the index the user picks.
pub fn segmented(
    list: Radios<'_>,
    choices: Vec<Choice>,
    choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> AnyElement {
    let Radios {
        id,
        focus,
        chosen,
        locked,
    } = list;
    let choose: Choose = Rc::new(choose);
    let enabled: Vec<bool> = choices
        .iter()
        .map(|choice| choice.enabled && !locked)
        .collect();
    let ringed = ringed(focus, &enabled, chosen, window);
    let (track, thumb) = fills(cx);
    let theme = cx.theme();
    let segments: Vec<AnyElement> = choices
        .into_iter()
        .enumerate()
        .map(|(index, choice)| {
            let checked = chosen == Some(index);
            let usable = enabled.get(index).copied().unwrap_or(false);
            let choose = choose.clone();
            let clicked = Rc::clone(&focus.ring);
            let ink = if !usable {
                theme.muted_foreground.opacity(0.6)
            } else if checked {
                theme.foreground
            } else {
                theme.muted_foreground
            };
            div()
                .id(ElementId::from((id, index)))
                .debug_selector(move || format!("segment-{id}-{index}"))
                .h_full()
                .px_3()
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme.radius - px(INSET))
                .text_body()
                .text_color(ink)
                .when(checked, |segment| {
                    segment
                        .bg(thumb)
                        .border_1()
                        .border_color(crate::chrome::raised_edge(cx))
                        .font_weight(FontWeight::MEDIUM)
                })
                .when(!checked && usable, |segment| {
                    segment.cursor_pointer().hover(|segment| {
                        segment
                            .text_color(theme.foreground)
                            .bg(crate::state::Fill::Hover.color(cx))
                    })
                })
                .when(ringed == Some(index), |segment| {
                    segment.focus_ring_style(window, cx)
                })
                .when(!choice.detail.is_empty(), |segment| {
                    segment.tip(choice.detail)
                })
                .when(usable, |segment| {
                    segment.on_click(move |_, window, cx| {
                        clicked.set(Some(index));
                        choose(index, window, cx);
                    })
                })
                .child(choice.label)
                .into_any_element()
        })
        .collect();
    keyed(id, focus, enabled, chosen, choose)
        .flex_none()
        .child(
            h_flex()
                .h(px(DENSE_CONTROL))
                .p(px(INSET))
                .gap(px(INSET))
                .rounded(theme.radius)
                .bg(track)
                // The track has no edge of its own at normal contrast.
                .when(crate::theme::contrast(cx) == crate::theme::Contrast::Increased, |t| {
                    t.border_1().border_color(crate::theme::control_edge(cx))
                })
                .children(segments),
        )
        .into_any_element()
}

/// The track's fill, a step under the card it sits on, and the raised
/// choice's, a step over it. A toolbar's two-way choice draws the same.
#[must_use]
pub fn fills(cx: &App) -> (gpui::Hsla, gpui::Hsla) {
    if cx.theme().is_dark() {
        (hsla(0., 0., 0., 0.28), hsla(0., 0., 1., 0.12))
    } else {
        (hsla(0., 0., 0., 0.06), cx.theme().background)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{
        AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _,
        TestAppContext, Window, px,
    };
    use gpui_component::Root;

    use super::super::{Choice, RadioFocus, Radios};
    use super::segmented;

    struct Track {
        focus: RadioFocus,
    }

    impl Render for Track {
        fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            let choices = ["System", "Light", "Dark"]
                .into_iter()
                .map(|label| Choice {
                    label: label.into(),
                    detail: "".into(),
                    enabled: true,
                })
                .collect();
            gpui_component::v_flex().items_start().child(segmented(
                Radios {
                    id: "theme",
                    focus: &self.focus,
                    chosen: Some(1),
                    locked: false,
                },
                choices,
                |_, _, _| {},
                window,
                cx,
            ))
        }
    }

    #[gpui::test]
    fn segments_sit_side_by_side_at_the_dense_control_height(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| Track {
                focus: RadioFocus::new(cx),
            });
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        let first = cx.debug_bounds("segment-theme-0").expect("a segment draws");
        let second = cx.debug_bounds("segment-theme-1").expect("a segment draws");
        let third = cx.debug_bounds("segment-theme-2").expect("a segment draws");
        assert_eq!(first.top(), second.top());
        assert!(second.left() >= first.right());
        assert!(third.left() >= second.right());
        assert_eq!(
            first.size.height + px(2. * super::INSET),
            px(crate::parts::DENSE_CONTROL)
        );
    }
}
