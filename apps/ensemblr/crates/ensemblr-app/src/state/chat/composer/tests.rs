//! The composer's state without a window: its popups, and what it refuses
//! to send.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ensemblr_client::{SlashCommandInfo, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::attachment::AttachmentKind;
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::followup::SendHow;
use gpui::{AppContext as _, Entity, TestAppContext};
use gpui_component::input::{InlineToken, InputContent};
use serde_json::{Value, json};

use super::{ComposerEvent, ComposerState, PopupItem};
use crate::model::chat::TabKey;
use crate::model::chat::composer::Sigil;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::config::ConfigModel;
use crate::state::fake_daemon::{FakeDaemon, wait_until};
use crate::strings::chat::composer as words;
use crate::ui::chat::view::tests::{connected, fake};

/// Builds in `cx` the composer of Workspace 1 on this Machine, whose Backlog
/// is loaded and empty.
fn composer(cx: &mut TestAppContext) -> Entity<ComposerState> {
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One")],
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    let own = app.environments.own_key();
    let app = cx.new(|_| app.with_backlog_in(own, Vec::new()));
    cx.new(|cx| ComposerState::new(app, workspace_id(1), TabKey::Draft(1), None, cx))
}

#[gpui::test]
fn the_popup_follows_the_word_at_the_caret(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let typed = |text: &str, cx: &mut TestAppContext| {
        let content = InputContent::new(text.to_owned());
        composer.update(cx, |state, cx| state.edited(&content, text.len(), cx));
        composer.read_with(cx, |state, _| state.popup().cloned())
    };
    let issues = typed("fix #4", cx).unwrap();
    assert_eq!(issues.trigger.sigil, Sigil::Issues);
    assert_eq!(issues.items, vec![PopupItem::Note(words::NO_TRACKER)]);
    assert!(!issues.has_items(), "a note can be picked");
    // A draft's agent has listed no commands yet: the note says so, not
    // that none match.
    let commands = typed("/co", cx).unwrap();
    assert_eq!(commands.items, vec![PopupItem::Note(words::NONE_LISTED)]);
    assert_eq!(typed("fix it", cx), None);
}

#[gpui::test]
fn a_drafts_slash_lists_the_commands_its_harness_offers_once_the_daemon_answers(
    cx: &mut TestAppContext,
) {
    let composer = composer(cx);
    let command = |name: &str| SlashCommandInfo {
        name: name.to_owned(),
        description: String::new(),
    };
    let typed = |text: &str, cx: &mut TestAppContext| {
        let content = InputContent::new(text.to_owned());
        composer.update(cx, |state, cx| state.edited(&content, text.len(), cx));
        composer.read_with(cx, |state, _| state.popup().cloned())
    };
    assert!(typed("/po", cx).is_some());

    // The answer refreshes the popup already open.
    composer.update(cx, |state, cx| {
        state.commands_listed(None, vec![command("ponytail"), command("deploy")], cx);
    });
    let open = composer
        .read_with(cx, |state, _| state.popup().cloned())
        .unwrap();
    let narrowed = typed("/dep", cx).unwrap();

    assert_eq!(open.items, vec![PopupItem::Command(command("ponytail"))]);
    assert_eq!(narrowed.items, vec![PopupItem::Command(command("deploy"))]);
}

/// Checks linked-issue picking using the test context; returns nothing.
#[gpui::test]
fn hash_lists_the_projects_issues_and_pull_requests_and_a_pick_attaches_a_link(
    cx: &mut TestAppContext,
) {
    use ensemblr_client::{IssueInfo, PullRequestInfo, PullRequestState};

    use crate::model::chat::composer::Found;

    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One")],
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    let issue = crate::ui::create_from::testing::github_issue(
        7,
        crate::model::workspaces::testing::project_id(1),
    );
    app.trackers.backlog.reset(vec![issue], Vec::new());
    let app = cx.new(|_| app);
    let composer =
        cx.new(|cx| ComposerState::new(app, workspace_id(1), TabKey::Draft(1), None, cx));
    let events: std::rc::Rc<std::cell::RefCell<Vec<ComposerEvent>>> = std::rc::Rc::default();
    let heard = std::rc::Rc::clone(&events);
    cx.update(|cx| {
        cx.subscribe(&composer, move |_, event: &ComposerEvent, _| {
            heard.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let text = "see #";
    let content = InputContent::new(text.to_owned());
    composer.update(cx, |state, cx| {
        state.edited(&content, text.len(), cx);
        state.found_issues(
            Some(Found {
                github: vec![IssueInfo {
                    number: 8,
                    title: "Assigned search bug".to_owned(),
                    url: "https://github.com/o/r/issues/8".to_owned(),
                    closed: false,
                    updated_at: String::new(),
                    forge: None,
                }],
                pulls: vec![PullRequestInfo {
                    number: 9,
                    title: "Speed up search".to_owned(),
                    author: "ada".to_owned(),
                    head: "fast".to_owned(),
                    base: "main".to_owned(),
                    url: "https://github.com/o/r/pull/9".to_owned(),
                    draft: false,
                    state: PullRequestState::Open,
                    cross_repository: false,
                    head_repository: None,
                    updated_at: String::new(),
                    forge: None,
                }],
                ..Found::default()
            }),
            cx,
        );
    });
    let popup = composer
        .read_with(cx, |state, _| state.popup().cloned())
        .unwrap();
    let labels: Vec<String> = popup
        .items
        .iter()
        .map(|item| super::popup_label(item).to_string())
        .collect();
    assert_eq!(
        labels,
        [
            "#7 Slow search on large repositories",
            "#8 Assigned search bug",
            "#9 Speed up search"
        ]
    );

    assert!(composer.update(cx, |state, cx| state.pick(2, cx)));
    let attached = the_picked_link(&composer, &events.borrow(), 4..5, cx);
    assert_eq!(attached.kind, AttachmentKind::PullRequest);
    assert_eq!(attached.name, "PR #9");
    assert_eq!(
        attached.path.to_str(),
        Some("https://github.com/o/r/pull/9")
    );
}

/// The link a `#` pick put over `range`: a token already attached, since a
/// link has nothing to store.
fn the_picked_link(
    composer: &Entity<ComposerState>,
    events: &[ComposerEvent],
    range: std::ops::Range<usize>,
    cx: &mut TestAppContext,
) -> ensemblr_core::attachment::Attachment {
    let token = events.iter().find_map(|event| match event {
        ComposerEvent::Token { range, token } => Some((range.clone(), token.clone())),
        _ => None,
    });
    let (put, token) = token.expect("the pick puts a token in the field");
    assert_eq!(put, Some(range));
    let attached = composer.read_with(cx, |state, _| {
        assert!(!state.is_storing(token.id()));
        state.attachment(token.id()).cloned()
    });
    let attached = attached.expect("the token carries its link");
    assert_eq!(token.text().as_ref(), attached.name);
    attached
}

#[gpui::test]
fn nothing_is_sent_while_an_attachment_is_stored(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let events: std::rc::Rc<std::cell::RefCell<Vec<ComposerEvent>>> = std::rc::Rc::default();
    let heard = std::rc::Rc::clone(&events);
    cx.update(|cx| {
        cx.subscribe(&composer, move |_, event: &ComposerEvent, _| {
            heard.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let token: InlineToken = composer.update(cx, |state, _| state.storing_token("shot.png"));
    let content = InputContent::new("see shot.png".to_owned())
        .with_token(4..12, token)
        .unwrap();

    composer.update(cx, |state, cx| state.send(SendHow::Auto, &content, cx));

    composer.read_with(cx, |state, _| {
        assert_eq!(
            state.problem().map(ToString::to_string),
            Some(words::STILL_STORING.to_string())
        );
        assert!(!state.is_sending());
    });
    assert!(
        !events.borrow().contains(&ComposerEvent::Sent),
        "the field was emptied"
    );
    // What is stored so far is the draft; the token on its way isn't.
    let saved = composer.update(cx, |state, cx| {
        state.edited(&content, 12, cx);
        state.draft(cx).message
    });
    assert_eq!(saved.text, "see ");
    assert_eq!(saved.tokens, Vec::new());
}

#[gpui::test]
fn a_plan_is_not_approved_while_an_attachment_is_stored(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let token: InlineToken = composer.update(cx, |state, _| state.storing_token("log.txt"));
    let content = InputContent::new("see log.txt".to_owned())
        .with_token(4..11, token)
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 11, cx));

    let waits = composer.update(cx, ComposerState::waits_for_storing);

    assert!(waits, "approval waits, as Send does");
    composer.read_with(cx, |state, _| {
        assert_eq!(
            state.problem().map(ToString::to_string),
            Some(words::STILL_STORING.to_string())
        );
    });
}

#[gpui::test]
fn a_tray_item_taken_out_while_stored_is_never_handed_on(cx: &mut TestAppContext) {
    let composer = composer(cx);
    composer.update(cx, |state, cx| {
        let pending = |id: &str| super::TrayItem {
            id: id.to_owned().into(),
            name: "a.log".into(),
            preview: "".into(),
            attachment: None,
        };
        state.tray.push(pending("t1"));
        state.tray.push(super::TrayItem {
            attachment: Some(stored("b.log")),
            ..pending("t2")
        });
        state.remove_tray("t1", cx);
        state.remove_tray("t2", cx);
        // Only the one on its way: its store finds it unwanted.
        let unwanted = state.unwanted.borrow();
        assert!(unwanted.contains("t1"));
        assert!(!unwanted.contains("t2"));
    });
}

#[gpui::test]
fn a_field_token_deleted_while_stored_is_never_handed_on(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let (kept, deleted): (InlineToken, InlineToken) = composer.update(cx, |state, _| {
        (state.storing_token("a.log"), state.storing_token("b.log"))
    });
    let content = InputContent::new("a.log b.log".to_owned())
        .with_token(0..5, kept.clone())
        .and_then(|content| content.with_token(6..11, deleted.clone()))
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 11, cx));
    // The user deletes the second chip; the first stays.
    let content = InputContent::new("a.log ".to_owned())
        .with_token(0..5, kept.clone())
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 6, cx));

    let unwanted = |token: &InlineToken, cx: &mut TestAppContext| {
        composer.read_with(cx, |state, _| {
            state
                .unwanted
                .borrow()
                .contains(token.id().to_string().as_str())
        })
    };
    assert!(unwanted(&deleted, cx));
    assert!(!unwanted(&kept, cx));
    // An undo brings it back, wanted again.
    let content = InputContent::new("a.log b.log".to_owned())
        .with_token(0..5, kept.clone())
        .and_then(|content| content.with_token(6..11, deleted.clone()))
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 11, cx));
    assert!(!unwanted(&deleted, cx));
}

fn stored(name: &str) -> ensemblr_core::attachment::Attachment {
    ensemblr_core::attachment::Attachment {
        kind: AttachmentKind::Diff,
        name: name.to_owned(),
        path: format!(".ensemblr/{name}").into(),
        bytes: 4,
        preview: None,
    }
}

#[gpui::test]
fn a_given_back_messages_tray_joins_the_tray_once(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let given = ensemblr_core::message::Message {
        tray: vec![stored("a.diff")],
        ..Default::default()
    };
    composer.update(cx, |state, _| {
        state.content_of(&given);
        state.content_of(&given);
    });
    composer.read_with(cx, |state, _| {
        let held: Vec<_> = state.tray().iter().map(|i| i.attachment.clone()).collect();
        assert_eq!(held, [Some(stored("a.diff"))]);
    });
}

/// What was typed or pasted while the request was in flight, an attachment
/// still being stored included, is kept.
#[gpui::test]
fn an_approved_plan_clears_the_carried_draft_and_its_tray_only_if_unchanged(
    cx: &mut TestAppContext,
) {
    let composer = composer(cx);
    let carried = ensemblr_core::message::Message {
        text: "go".to_owned(),
        tray: vec![stored("a.diff")],
        ..Default::default()
    };
    composer.update(cx, |state, cx| {
        state.content_of(&carried);
        let tab = state.tab();
        let edited = ensemblr_core::message::Message {
            text: "go on".to_owned(),
            ..carried.clone()
        };
        state.app().clone().update(cx, |app, _| {
            app.chat_mut().drafts.entry(tab).or_default().message = edited;
        });
        state.settle_approved(&carried, cx);
        assert_eq!(state.draft(cx).message.text, "go on");
        assert_eq!(state.tray().len(), 1);
        state.app().clone().update(cx, |app, _| {
            app.chat_mut().drafts.entry(tab).or_default().message = carried.clone();
        });
        state.tray.push(super::TrayItem {
            id: "pasted".into(),
            name: "a.log".into(),
            preview: "".into(),
            attachment: None,
        });
        state.settle_approved(&carried, cx);
        assert_eq!(
            state.draft(cx).message,
            ensemblr_core::message::Message::default()
        );
        let kept: Vec<_> = state
            .tray()
            .iter()
            .map(|item| item.id.to_string())
            .collect();
        assert_eq!(kept, ["pasted"]);
    });
}

#[gpui::test]
fn a_queued_message_is_not_taken_back_while_an_attachment_is_stored(cx: &mut TestAppContext) {
    let composer = composer(cx);
    let token: InlineToken = composer.update(cx, |state, _| state.storing_token("big.bin"));
    let content = InputContent::new("see big.bin".to_owned())
        .with_token(4..11, token)
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 11, cx));

    composer.update(cx, |state, cx| state.edit_queued((0, None), cx));

    composer.read_with(cx, |state, _| {
        assert_eq!(
            state.problem().map(ToString::to_string),
            Some(words::STILL_STORING.to_string())
        );
    });
}

#[gpui::test]
fn a_failed_prompt_is_not_taken_back_while_an_attachment_is_stored(cx: &mut TestAppContext) {
    use crate::model::chat::echo::EchoState;
    use crate::model::chat::failure::Recovery;
    let composer = composer(cx);
    let token: InlineToken = composer.update(cx, |state, _| state.storing_token("big.bin"));
    let content = InputContent::new("see big.bin".to_owned())
        .with_token(4..11, token)
        .unwrap();
    composer.update(cx, |state, cx| state.edited(&content, 11, cx));
    let id = composer.update(cx, |state, cx| {
        let tab = state.tab();
        state.app().clone().update(cx, |app, _| {
            let prompt_id = ensemblr_core::message::PromptId::from_uuid(uuid::Uuid::from_u128(1));
            app.chat_mut().echo(
                tab,
                ensemblr_core::message::Message::text("fix it"),
                (prompt_id, EchoState::Failed("Not connected".into())),
            )
        })
    });

    composer.update(cx, |state, cx| {
        state.recover_echo(Recovery::EditPrompt, id, cx);
    });

    composer.read_with(cx, |state, cx| {
        assert_eq!(
            state.problem().map(ToString::to_string),
            Some(words::STILL_STORING.to_string())
        );
        let echoes = state.app().read(cx).chat().echoes_of(state.tab());
        assert_eq!(echoes.len(), 1, "the failed prompt stays, to edit later");
    });
}

#[gpui::test]
fn a_failure_rows_continue_waits_for_the_send_on_its_way(cx: &mut TestAppContext) {
    use crate::model::chat::failure::Recovery;
    let mut app = AppState::offline();
    app.fold(Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![project(1, "ensemblr")],
        workspaces: vec![workspace(1, 1, "One")],
        sessions: Vec::new(),
        harnesses: Vec::new(),
    }));
    let app = cx.new(|_| app);
    let session = ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(0x5e));
    let composer =
        cx.new(|cx| ComposerState::new(app, workspace_id(1), TabKey::Session(session), None, cx));

    composer.update(cx, |state, cx| {
        state.sending = true;
        state.recover(Recovery::Continue, 1, cx);
    });

    // Offline, a send that went would say it isn't connected.
    composer.read_with(cx, |state, _| assert_eq!(state.problem(), None));
}

/// A Workspace on another Machine lists the issues that Machine's Backlog
/// holds for its clone, which this Machine's names no taker of.
#[gpui::test]
fn hash_in_a_workspace_on_another_machine_lists_that_machines_issues(cx: &mut TestAppContext) {
    use crate::ui::create_from::testing::{github_issue, long_backlog};

    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let mine = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let remote = crate::model::workspaces::testing::project_id(101);
    let app = cx.new(|_| {
        AppState::two_environments()
            .with_backlog_in(mine, long_backlog())
            .with_backlog_in(studio, vec![github_issue(12, remote)])
    });
    let composer =
        cx.new(|cx| ComposerState::new(app, workspace_id(101), TabKey::Draft(1), None, cx));
    let text = "see #";
    let content = InputContent::new(text.to_owned());
    composer.update(cx, |state, cx| state.edited(&content, text.len(), cx));
    let popup = composer
        .read_with(cx, |state, _| state.popup().cloned())
        .expect("the popup opens on #");
    assert!(
        popup.items.iter().any(|item| matches!(
            item,
            PopupItem::Reference(reference) if reference.identifier == "#12"
        )),
        "Studio's issue is listed: {:?}",
        popup.items
    );
}

/// `#` opened before another Machine's Backlog answered fills in when it
/// does, and takes what changes after, keeping the highlighted row.
#[gpui::test]
fn an_open_hash_popup_takes_a_late_snapshot_and_a_delta(cx: &mut TestAppContext) {
    use crate::state::trackers::Fed;
    use crate::ui::create_from::testing::github_issue;
    use ensemblr_client::integrations::TrackersEvent;

    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let remote = crate::model::workspaces::testing::project_id(101);
    let app = cx.new(|_| AppState::two_environments().with_backlog_in(studio, Vec::new()));
    let composer =
        cx.new(|cx| ComposerState::new(app.clone(), workspace_id(101), TabKey::Draft(1), None, cx));
    let content = InputContent::new("see #".to_owned());
    composer.update(cx, |state, cx| state.edited(&content, 5, cx));
    let said = |event: TrackersEvent, cx: &mut TestAppContext| {
        app.update(cx, |app, cx| {
            app.trackers.fold_elsewhere(studio, Fed::Event(event));
            cx.notify();
        });
        cx.run_until_parked();
    };
    let listed = |cx: &mut TestAppContext| {
        composer.read_with(cx, |state, _| {
            let popup = state.popup().expect("the popup stays open");
            let identifiers: Vec<_> = popup
                .items
                .iter()
                .filter_map(|item| match item {
                    PopupItem::Reference(reference) => Some(reference.identifier.clone()),
                    _ => None,
                })
                .collect();
            let selected = match popup.items.get(popup.selected) {
                Some(PopupItem::Reference(reference)) => Some(reference.identifier.clone()),
                _ => None,
            };
            (identifiers, selected)
        })
    };
    assert_eq!(listed(cx).0, Vec::<String>::new());

    said(
        TrackersEvent::Resubscribed {
            issues: vec![github_issue(12, remote)],
            freshness: Vec::new(),
        },
        cx,
    );
    assert_eq!(listed(cx).0, ["#12"]);

    said(
        TrackersEvent::Changed {
            upserts: vec![github_issue(13, remote)],
            removed: Vec::new(),
            freshness: None,
        },
        cx,
    );
    let (identifiers, selected) = listed(cx);
    assert_eq!(
        identifiers.len(),
        2,
        "the delta's issue joins: {identifiers:?}"
    );
    assert_eq!(selected.as_deref(), Some("#12"));
}

/// `#` with no rows says why the destination's Backlog holds none before it
/// says that nothing matches or no tracker is connected.
#[gpui::test]
fn an_empty_hash_popup_says_why_the_destinations_backlog_is_empty(cx: &mut TestAppContext) {
    use crate::state::trackers::Fed;
    use crate::strings::create_from as lists;

    let studio = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(2));
    let app = cx.new(|_| AppState::two_environments());
    let composer =
        cx.new(|cx| ComposerState::new(app.clone(), workspace_id(101), TabKey::Draft(1), None, cx));
    let content = InputContent::new("see #".to_owned());
    let items = |cx: &mut TestAppContext| {
        composer.update(cx, |state, cx| {
            state.edited(&content, 0, cx);
            state.edited(&content, 5, cx);
        });
        composer.read_with(cx, |state, _| {
            state.popup().expect("the popup opens on #").items.clone()
        })
    };
    assert_eq!(
        items(cx),
        [PopupItem::HeldBack(lists::issues_loading("Studio"))]
    );

    app.update(cx, |app, _| {
        *app = std::mem::take(app).with_backlog_in(studio, Vec::new());
        app.trackers.fold_elsewhere(studio, Fed::Failed);
    });
    assert_eq!(
        items(cx),
        [PopupItem::HeldBack(lists::issues_failed("Studio"))]
    );

    let app = cx.new(|_| {
        let mut app = AppState::two_environments();
        app.set_own_connection(crate::model::Connection::Unreachable);
        app
    });
    let own = cx.new(|cx| ComposerState::new(app, workspace_id(1), TabKey::Draft(1), None, cx));
    own.update(cx, |state, cx| state.edited(&content, 5, cx));
    own.read_with(cx, |state, _| {
        assert!(matches!(
            state.popup().expect("the popup opens on #").items.as_slice(),
            [PopupItem::HeldBack(note)] if note.ends_with("when it reconnects.")
        ));
    });
}

#[gpui::test]
fn an_open_hash_popup_says_its_machine_went_offline(cx: &mut TestAppContext) {
    use crate::strings::create_from as lists;

    let own = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(1));
    let app = cx.new(|_| AppState::two_environments().with_backlog_in(own, Vec::new()));
    let composer =
        cx.new(|cx| ComposerState::new(app.clone(), workspace_id(1), TabKey::Draft(1), None, cx));
    let content = InputContent::new("see #".to_owned());
    composer.update(cx, |state, cx| state.edited(&content, 5, cx));
    let items = |cx: &mut TestAppContext| {
        composer.read_with(cx, |state, _| {
            state.popup().expect("the popup stays open").items.clone()
        })
    };
    assert!(matches!(items(cx).as_slice(), [PopupItem::Note(_)]));

    app.update(cx, |app, cx| {
        app.set_own_connection(crate::model::Connection::Unreachable);
        cx.notify();
    });
    cx.run_until_parked();
    let machine = app.read_with(cx, |app, _| {
        app.project_environment_name(crate::model::workspaces::testing::project_id(1))
    });
    assert_eq!(
        items(cx),
        [PopupItem::HeldBack(lists::issues_offline(&machine))]
    );
}

/// What the daemon answers `list_models` with when Pi offers `models`.
fn listed(models: &[&str]) -> Value {
    let models: Vec<ModelEntry> = models
        .iter()
        .map(|id| ModelEntry {
            id: (*id).to_owned(),
            harness: HarnessId::Pi,
            provider: "mistral".to_owned(),
            display_name: (*id).to_owned(),
            levels: Vec::new(),
            default_level: None,
            is_default: false,
            context_window: None,
        })
        .collect();
    json!({"ok": {"type": "models", "catalogue": Catalogue::of(models)}})
}

/// How many models `catalogue` holds.
fn count(catalogue: Option<&Catalogue>) -> usize {
    catalogue.map_or(0, |catalogue| {
        catalogue
            .groups
            .iter()
            .map(|group| group.models.len())
            .sum()
    })
}

#[gpui::test]
fn an_open_composer_and_settings_take_a_new_list_of_models(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let signed_in = Arc::new(AtomicBool::new(false));
    let answers = Arc::clone(&signed_in);
    let fake = fake(Vec::new(), move |request| {
        (request["type"] == "list_models").then(|| {
            if answers.load(Ordering::SeqCst) {
                listed(&["small", "large"])
            } else {
                listed(&["small"])
            }
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let composer =
        cx.new(|cx| ComposerState::new(app.clone(), workspace_id(1), TabKey::Draft(1), None, cx));
    let io = app.read_with(cx, |app, _| app.io().cloned());
    let settings = cx.new(|cx| ConfigModel::new(app.clone(), io, cx));
    settings.update(cx, ConfigModel::load_catalogue);
    let both_list = |models: usize, cx: &TestAppContext| {
        composer.read_with(cx, |composer, _| count(composer.catalogue())) == models
            && settings.read_with(cx, |settings, _| count(settings.catalogue())) == models
    };
    wait_until(cx, |cx| both_list(1, cx));

    signed_in.store(true, Ordering::SeqCst);
    app.update(cx, |app, cx| {
        let harnesses = app.store().harnesses().to_vec();
        app.receive(
            Feed::Event(WorkspacesEvent::HarnessesChanged(harnesses)),
            cx,
        );
    });

    wait_until(cx, |cx| both_list(2, cx));
}

#[gpui::test]
fn a_model_list_dropped_with_the_connection_is_asked_for_again(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = crate::state::fake_daemon::gate();
    let first = AtomicBool::new(true);
    let fake = fake(Vec::new(), move |request| {
        (request["type"] == "list_models").then(|| {
            if first.swap(false, Ordering::SeqCst) {
                hold();
            }
            listed(&["small"])
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let composer =
        cx.new(|cx| ComposerState::new(app, workspace_id(1), TabKey::Draft(1), None, cx));
    wait_until(cx, |_| !fake.requests("list_models").is_empty());
    fake.drop_connections();
    release.send(()).unwrap();

    wait_until(cx, |cx| {
        composer.read_with(cx, |composer, _| count(composer.catalogue()) == 1)
    });
}
