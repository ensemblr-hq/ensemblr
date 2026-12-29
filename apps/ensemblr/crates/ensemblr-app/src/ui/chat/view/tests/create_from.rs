//! A Workspace made from an issue (Create from…) opens on one draft tab,
//! seeded with the issue; sending it turns that tab into the Session's and
//! leaves no other tab behind.

use std::path::PathBuf;
use std::sync::Arc;

use ensemblr_client::integrations::IssueSeed;
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use gpui::TestAppContext;

use super::{Named, connected, field, opens_named, run, settle, tab_state, window};
use crate::command::chat::ChatTabCommand;
use crate::model::chat::TabKey;
use crate::model::trackers::seed_message;
use crate::model::workspaces::testing::workspace_id;
use crate::state::fake_daemon::FakeDaemon;
use crate::state::trackers::seed_draft;

fn seed() -> IssueSeed {
    IssueSeed {
        prompt: "Work on ENG-1: Fix it.".to_owned(),
        attachments: vec![Attachment {
            kind: AttachmentKind::Issue,
            name: "issue-ENG-1.md".to_owned(),
            path: PathBuf::from(".context/attachments/abc/issue-ENG-1.md"),
            bytes: 40,
            preview: None,
        }],
    }
}

#[gpui::test]
fn sending_the_seeded_draft_leaves_exactly_the_sessions_tab(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let named = Named::default();
    let fake = opens_named(Arc::clone(&named), || {});
    let (app, _runtime) = connected(&fake, 0, cx);
    app.update(cx, |app, _| {
        let seed = seed();
        seed_draft(
            app,
            workspace_id(1),
            seed_message(&seed.prompt, &seed.attachments),
        );
    });
    let (chat, cx) = window(&app, cx);
    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!(order.len(), 1, "the Workspace opens on one tab: {order:?}");
    assert_eq!(active, order.first().copied());
    assert!(matches!(order[0], TabKey::Draft(_)));
    assert!(field(&chat, cx).contains("ENG-1"), "{:?}", field(&chat, cx));

    cx.simulate_keystrokes("enter");
    settle(cx, |cx| {
        matches!(tab_state(&chat, cx).1, Some(TabKey::Session(_)))
    });
    let opened = TabKey::Session(named.lock().unwrap().unwrap());
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
}

/// The daemon tells every client of the new Workspace before it answers
/// Create from…, so the Workspace is already open on its blank draft tab
/// when the seed arrives.
#[gpui::test]
fn a_seed_landing_on_the_blank_draft_leaves_one_tab_after_sending(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let named = Named::default();
    let fake = opens_named(Arc::clone(&named), || {});
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    assert_eq!(tab_state(&chat, cx).0.len(), 1, "the blank draft is open");

    app.update(cx, |app, cx| {
        {
            let seed = seed();
            seed_draft(
                app,
                workspace_id(1),
                seed_message(&seed.prompt, &seed.attachments),
            );
        };
        cx.notify();
    });
    cx.run_until_parked();
    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!(order.len(), 1, "only the seeded draft remains: {order:?}");
    assert_eq!(active, order.first().copied());

    run(&chat, ChatTabCommand::FocusComposer, cx);
    assert!(field(&chat, cx).contains("ENG-1"), "{:?}", field(&chat, cx));
    cx.simulate_keystrokes("enter");
    settle(cx, |cx| {
        matches!(tab_state(&chat, cx).1, Some(TabKey::Session(_)))
    });
    let opened = TabKey::Session(named.lock().unwrap().unwrap());
    assert_eq!(tab_state(&chat, cx), (vec![opened], Some(opened), true));
}

/// The user's own New chat, opened while the issue's prompt was on its way.
#[gpui::test]
fn a_seed_keeps_the_new_chat_the_user_opened(cx: &mut TestAppContext) {
    let app = super::offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    run(&chat, ChatTabCommand::NewTab, cx);
    let opened = tab_state(&chat, cx).1.unwrap();

    app.update(cx, |app, cx| {
        {
            let seed = seed();
            seed_draft(
                app,
                workspace_id(1),
                seed_message(&seed.prompt, &seed.attachments),
            );
        };
        cx.notify();
    });
    cx.run_until_parked();

    let (order, _, _) = tab_state(&chat, cx);
    assert_eq!(
        order.len(),
        2,
        "the New chat and the seeded draft: {order:?}"
    );
    assert!(order.contains(&opened), "{order:?}");
}
