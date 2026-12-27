//! The chat tabs across an Environment switch.

use gpui::{AppContext as _, TestAppContext};

use super::TabsModel;
use crate::command::failures::FailureCommand;
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::tests::{remote, remote_session};
use crate::state::chat::timeline::tests::{feed, view};

#[gpui::test]
fn tabs_rekeyed_to_a_remade_workspace_still_answer_for_its_commands(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let app = remote.app.clone();
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(1), app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.rekey(workspace_id(2), cx));
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    cx.run_until_parked();
    tabs.update(cx, |tabs, cx| {
        tabs.activate(TabKey::Session(remote_session()), cx);
    });
    let timeline = tabs
        .read_with(cx, |tabs, _| tabs.timeline().cloned())
        .expect("the Session's tab in front");
    feed(&timeline, view(Vec::new(), Vec::new(), false), cx);

    assert!(app.read_with(cx, |app, cx| {
        app.focused_failures(cx).permits(FailureCommand::Restart)
    }));
}

#[gpui::test]
fn only_the_draft_the_strip_opens_itself_is_automatic(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let app = remote.app.clone();
    let workspace = workspace_id(77);
    let tabs = cx.new(|cx| TabsModel::new(workspace, app.clone(), cx));
    cx.run_until_parked();
    let held = |cx: &mut TestAppContext| {
        app.read_with(cx, |app, _| {
            let tabs = &app.chat().workspaces[&workspace];
            (tabs.drafts.clone(), tabs.auto)
        })
    };
    let (drafts, auto) = held(cx);
    assert_eq!(auto, drafts.first().copied());
    assert_eq!(drafts.len(), 1);

    tabs.update(cx, TabsModel::new_tab);
    let (drafts, unchanged) = held(cx);
    assert_eq!((drafts.len(), unchanged), (2, auto));
}
