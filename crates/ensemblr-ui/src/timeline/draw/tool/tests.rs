//! Interaction tests for the chat tab action on a control call.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, Window, div, px,
};

use super::call;
use crate::timeline::{Actions, ChatTab, Column, ControlIcon, Id, Preset, ToolCall, ToolKind};

/// The control call and the two independent actions it offers.
struct ControlLine {
    column: Column,
    line: ToolCall,
}

impl Render for ControlLine {
    /// Draws the control call with space beside the title for opening the row.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .px(px(12.))
            .child(call(&self.column, &Id::new("start", 1), &self.line, cx))
    }
}

/// A press on the title focuses the tab without opening the raw input and output.
#[gpui::test]
fn a_chat_tab_link_focuses_the_tab_without_toggling_the_line(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let seen: Rc<RefCell<Vec<SharedString>>> = Rc::default();
    let focus = seen.clone();
    let toggled = seen.clone();
    let actions = Actions {
        focus_chat_tab: Some(Rc::new(move |id, _, _| focus.borrow_mut().push(id.clone()))),
        toggle: Some(Rc::new(move |_, _, _| {
            toggled.borrow_mut().push("toggle".into());
        })),
        ..Actions::default()
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| {
            let mut tab = ChatTab::new("target-id", Some("Inspect cache".into()));
            tab.open = true;
            ControlLine {
                column: Column::new(Preset::ensemblr(), actions),
                line: ToolCall::new(
                    ToolKind::Control {
                        icon: ControlIcon::Agent,
                        tab: Some(Box::new(tab)),
                    },
                    "Started sub-agent",
                ),
            }
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let title = cx
        .debug_bounds("tool-tab-start")
        .expect("chat tab button is present");
    cx.simulate_click(title.center(), Modifiers::none());
    assert_eq!(seen.borrow().as_slice(), [SharedString::from("target-id")]);
    let row = cx.debug_bounds("tool-start").expect("call row is present");
    let mut chevron = row.center();
    chevron.x = row.right() - px(15.);
    cx.simulate_click(chevron, Modifiers::none());
    assert_eq!(
        seen.borrow().as_slice(),
        [
            SharedString::from("target-id"),
            SharedString::from("toggle")
        ]
    );
}
