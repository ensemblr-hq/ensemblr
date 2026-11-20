//! A draft tab whose Workspace an Environment switch made again stays on
//! screen as it was: the same tabs, strip and composer, re-keyed to the
//! new Workspace, with the text typed and the keyboard in place, rather
//! than new ones built from nothing.

use gpui::{Focusable as _, TestAppContext};

use super::{field, offline, tabs, window};
use crate::model::environment::UNKNOWN;
use crate::model::workspaces::testing::{workspace, workspace_id};

#[gpui::test]
fn a_draft_stays_put_when_its_workspace_is_made_again_on_another_environment(
    cx: &mut TestAppContext,
) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("half a thought");
    let before = tabs(&chat, cx);
    let composer = cx
        .update(|_, cx| before.read(cx).composer().cloned())
        .unwrap();

    app.update(cx, |app, cx| {
        app.switched(
            workspace_id(1),
            UNKNOWN,
            Ok(Some(workspace(3, 1, "One"))),
            None,
            cx,
        );
    });
    cx.run_until_parked();

    let after = tabs(&chat, cx);
    assert_eq!(
        after.entity_id(),
        before.entity_id(),
        "the tabs are the ones on screen, not new ones"
    );
    cx.update(|window, cx| {
        assert_eq!(app.read(cx).selected(), Some(workspace_id(3)));
        assert_eq!(after.read(cx).workspace(), workspace_id(3));
        let kept = after.read(cx).composer().cloned().unwrap();
        assert_eq!(kept.entity_id(), composer.entity_id());
        assert_eq!(kept.read(cx).workspace(), workspace_id(3));
        assert!(
            chat.read(cx)
                .composer()
                .unwrap()
                .focus_handle(cx)
                .contains_focused(window, cx),
            "the keyboard stays in the composer"
        );
        assert!(
            !app.read(cx)
                .chat()
                .workspaces
                .contains_key(&workspace_id(1)),
            "nothing is left under the removed Workspace's id"
        );
    });
    assert_eq!(field(&chat, cx), "half a thought");
}
