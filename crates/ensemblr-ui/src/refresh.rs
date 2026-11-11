//! A refresh button whose own icon turns while its work runs. gpui-
//! component's `Button::loading` swaps the icon for a separate spinner;
//! this keeps the button's icon, size, tooltip and focus ring and only
//! turns the icon, on the state marks' synced 30 frames a second
//! ([`status_mark`](crate::status_mark)). Under reduced motion it holds
//! still, set an eighth of a turn off upright, so a refresh under way
//! still shows. A click while it turns does nothing, as a loading
//! button's.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, App, ClickEvent, ElementId, IntoElement, RenderOnce,
    Transformation, Window, percentage,
};
use gpui_component::button::Button;
use gpui_component::{Icon, IconName};

use crate::status_mark;

/// A click handler.
type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Where a turning icon holds under reduced motion: an eighth of a turn.
const HELD: f32 = 0.125;

/// A refresh button: build it with [`Refresh::new`], style its [`Button`]
/// with [`Refresh::map`], then give it [`Refresh::on_click`].
#[must_use]
#[derive(IntoElement)]
pub struct Refresh {
    id: ElementId,
    button: Button,
    spinning: bool,
}

impl std::fmt::Debug for Refresh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Refresh")
            .field("id", &self.id)
            .field("spinning", &self.spinning)
            .finish_non_exhaustive()
    }
}

impl Refresh {
    /// A button `id` with the refresh icon, turning while `spinning`.
    pub fn new(id: impl Into<ElementId>, spinning: bool) -> Self {
        let id = id.into();
        Self {
            // The icon goes on as it renders, turned or not.
            button: Button::new(id.clone()),
            id,
            spinning,
        }
    }

    /// Styles the button: its variant, size, label, tooltip.
    pub fn map(mut self, style: impl FnOnce(Button) -> Button) -> Self {
        self.button = style(self.button);
        self
    }

    /// What a click does, skipped while the icon turns.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let spinning = self.spinning;
        let handler: OnClick = Rc::new(handler);
        self.button = self.button.on_click(move |event, window, cx| {
            if !spinning {
                handler(event, window, cx);
            }
        });
        self
    }

    /// The animation: the marks' synced turn while spinning, otherwise one
    /// that ends at once, so an idle button asks for no frames. The button
    /// sits under the same animation either way, so its focus and hover
    /// state survive a refresh starting.
    fn animation(&self) -> Animation {
        if self.spinning {
            status_mark::turning()
        } else {
            Animation::new(Duration::from_millis(1))
        }
    }
}

/// The refresh icon `turn` of the way round.
fn icon(turn: f32) -> Icon {
    Icon::new(IconName::RefreshCw).transform(Transformation::rotate(percentage(turn)))
}

impl RenderOnce for Refresh {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let animation = self.animation();
        let spinning = self.spinning;
        let held = cx.reduce_motion();
        let id = ElementId::NamedChild(Arc::new(self.id), "refresh-turn".into());
        self.button
            .with_animation(id, animation, move |button, turned| {
                let turn = match (spinning, held) {
                    (false, _) => 0.,
                    (true, true) => HELD,
                    (true, false) => turned,
                };
                button.icon(icon(turn))
            })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers,
        ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div,
    };
    use gpui_component::{Root, h_flex};

    use super::Refresh;
    use crate::parts::Dense;

    /// An idle and a turning refresh button, each counting its clicks.
    struct Pair {
        idle: Rc<Cell<usize>>,
        turning: Rc<Cell<usize>>,
    }

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let button = |name: &'static str, spinning: bool, clicks: Rc<Cell<usize>>| {
                div()
                    .flex_none()
                    .debug_selector(move || name.to_owned())
                    .child(
                        Refresh::new(name, spinning)
                            .map(Dense::dense)
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
            };
            h_flex()
                .items_start()
                .child(button("idle", false, self.idle.clone()))
                .child(button("turning", true, self.turning.clone()))
        }
    }

    fn pair(cx: &mut TestAppContext) -> (Rc<Cell<usize>>, Rc<Cell<usize>>, &mut VisualTestContext) {
        cx.update(gpui_component::init);
        let (idle, turning) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let held = (idle.clone(), turning.clone());
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let view = cx.new(|_| Pair {
                idle: held.0,
                turning: held.1,
            });
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        (idle, turning, cx)
    }

    #[gpui::test]
    fn an_idle_refresh_runs_its_click_and_a_turning_one_ignores_it(cx: &mut TestAppContext) {
        let (idle, turning, cx) = pair(cx);
        for name in ["idle", "turning"] {
            let at = cx.debug_bounds(name).unwrap().center();
            cx.simulate_click(at, Modifiers::none());
        }
        assert_eq!((idle.get(), turning.get()), (1, 0));
    }

    #[gpui::test]
    fn a_refresh_keeps_its_size_while_it_turns(cx: &mut TestAppContext) {
        let (_, _, cx) = pair(cx);
        let idle = cx.debug_bounds("idle").unwrap().size;
        let turning = cx.debug_bounds("turning").unwrap().size;
        assert_eq!(idle, turning);
    }
}
