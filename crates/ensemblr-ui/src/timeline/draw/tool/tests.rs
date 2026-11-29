//! Interaction tests for a tool line's chat tab link and its path link.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, Window, div, px,
};

use super::call;
use crate::timeline::{
    Actions, CallState, ChatTab, Column, ControlIcon, Id, Preset, TabShown, ToolCall, ToolKind,
};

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

/// What a test's callbacks saw, in order.
type Seen = Rc<RefCell<Vec<String>>>;

/// `actions` that record a toggle as `toggle` and an open as the file and
/// what it shows, or no open at all when `with_open` is false.
fn recording(seen: &Seen, with_open: bool) -> Actions {
    let toggled = seen.clone();
    let opened = seen.clone();
    Actions {
        toggle: Some(Rc::new(move |_, _, _| {
            toggled.borrow_mut().push("toggle".into());
        })),
        open_tab: with_open.then(|| -> crate::timeline::OpenTab {
            Rc::new(move |_, path, shown, _, _| {
                opened
                    .borrow_mut()
                    .push(format!("{} {shown:?}", path.display()));
            })
        }),
        ..Actions::default()
    }
}

/// An edit of `src/lib.rs` in `state`, as the technical line draws it.
fn edit_line(state: CallState) -> ToolCall {
    let mut line = ToolCall::new(ToolKind::Edit, "Edited");
    line.target = Some("src/lib.rs".into());
    line.file = Some("/work/src/lib.rs".into());
    line.state = state;
    line
}

/// Draws `line` under `actions` in a window and returns it ready to click.
fn drawn(
    cx: &mut TestAppContext,
    actions: Actions,
    line: ToolCall,
) -> &mut gpui::VisualTestContext {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| ControlLine {
            column: Column::new(Preset::ensemblr(), actions),
            line,
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    cx
}

/// A click on a done edit's path opens its change and leaves the line shut.
#[gpui::test]
fn a_path_click_opens_the_change_without_toggling(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = drawn(cx, recording(&seen, true), edit_line(CallState::Done));
    let path = cx.debug_bounds("tool-path-start").expect("path is a link");
    cx.simulate_click(path.center(), Modifiers::none());
    assert_eq!(
        seen.borrow().as_slice(),
        [format!(
            "/work/src/lib.rs {:?}",
            TabShown::Change { line: None }
        )]
    );
}

/// A click on the line's chevron folds the line and opens nothing.
#[gpui::test]
fn a_click_elsewhere_toggles_without_opening(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = drawn(cx, recording(&seen, true), edit_line(CallState::Done));
    let row = cx.debug_bounds("tool-start").expect("call row is present");
    let mut chevron = row.center();
    chevron.x = row.right() - px(15.);
    cx.simulate_click(chevron, Modifiers::none());
    assert_eq!(seen.borrow().as_slice(), ["toggle"]);
}

/// Without an open action the path is plain text: no link, and a click on
/// it toggles the line.
#[gpui::test]
fn without_an_open_action_the_path_is_not_a_link(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = drawn(cx, recording(&seen, false), edit_line(CallState::Done));
    assert!(cx.debug_bounds("tool-path-start").is_none());
    let row = cx.debug_bounds("tool-start").expect("call row is present");
    cx.simulate_click(row.center(), Modifiers::none());
    assert_eq!(seen.borrow().as_slice(), ["toggle"]);
}

/// An edit that hasn't finished opens the file as it is.
#[gpui::test]
fn a_running_edits_path_opens_the_file(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = drawn(cx, recording(&seen, true), edit_line(CallState::Running));
    let path = cx.debug_bounds("tool-path-start").expect("path is a link");
    cx.simulate_click(path.center(), Modifiers::none());
    assert_eq!(
        seen.borrow().as_slice(),
        [format!(
            "/work/src/lib.rs {:?}",
            TabShown::File { line: None }
        )]
    );
}

/// An opened image read of `/work/shot.png`, whose picture was drawn from
/// `/cache/thumb.png`.
fn picture_line() -> ToolCall {
    use crate::timeline::{ImageShown, ReadImage};
    use gpui::RenderImage;
    use image::{Frame, RgbaImage};

    let picture = std::sync::Arc::new(RenderImage::new(vec![Frame::new(RgbaImage::new(40, 30))]));
    let mut line = ToolCall::new(ToolKind::Read, "Read");
    line.target = Some("shot.png".into());
    line.file = Some("/work/shot.png".into());
    line.state = CallState::Done;
    line.open = true;
    line.image = Some(ReadImage {
        name: "shot.png".into(),
        shown: ImageShown::Picture {
            picture,
            path: "/cache/thumb.png".into(),
            size: (40, 30),
        },
        details_open: false,
    });
    line
}

/// A click on an opened image read's picture opens the file the agent
/// read, as the file, in a tab.
#[gpui::test]
fn a_picture_click_opens_the_read_file_in_a_tab(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = drawn(cx, recording(&seen, true), picture_line());
    let shot = cx
        .debug_bounds("read-picture-start")
        .expect("picture is drawn");
    cx.simulate_click(shot.center(), Modifiers::none());
    assert_eq!(
        seen.borrow().as_slice(),
        [format!(
            "/work/shot.png {:?}",
            TabShown::File { line: None }
        )]
    );
}

/// The picture is handed to the app's wrapper with the path it was drawn
/// from and the picture place, and keeps its own click.
#[gpui::test]
fn a_pictures_wrapper_gets_the_picture_place_and_keeps_its_click(cx: &mut TestAppContext) {
    use crate::timeline::actions::FilePlace;

    let seen = Seen::default();
    let wrapped = seen.clone();
    let mut actions = recording(&seen, true);
    actions.wrap_file = Some(Rc::new(move |_, path, place, element, _| {
        if place == FilePlace::Picture {
            wrapped
                .borrow_mut()
                .push(format!("wrap {} {place:?}", path.display()));
        }
        element
    }));
    let cx = drawn(cx, actions, picture_line());
    let shot = cx
        .debug_bounds("read-picture-start")
        .expect("picture is drawn");
    cx.simulate_click(shot.center(), Modifiers::none());
    let seen = seen.borrow();
    assert!(seen.contains(&"wrap /cache/thumb.png Picture".to_owned()));
    assert!(seen.contains(&format!(
        "/work/shot.png {:?}",
        TabShown::File { line: None }
    )));
}
