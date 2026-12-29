//! The chat tabs' scenes of part C (phase 8): attachments and the tray, the @ popup's files and chats, the / popup, the model picker, the queue, the preview, a drop, the gauge (C1–C8).
//!
//! Each is the Main window on the crowded fixtures with the selected
//! Workspace's chat tabs set up through `AppState` (its Sessions, the open
//! tab, the tab's draft) and its open tab's composer driven the way the
//! user's keys and the daemon's answers drive it, without a runtime. The
//! timeline above shows part B's rows of every kind.

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use std::path::PathBuf;

use ensemblr_client::{
    ContextUsage, FileMatch, IndexState, QueuedMessage, SessionDetail, SessionState,
    SessionSummary, SlashCommandInfo, WorkspacesEvent,
};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::catalogue::{Catalogue, ModelEntry};
use ensemblr_core::integrations::IssueState;
use ensemblr_core::message::{Message, Token};
use ensemblr_core::timeline::TurnFailure;
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::super::{Scene, fixtures, scene};
use crate::model::chat::TabKey;
use crate::model::chat::composer::{ChatRef, PullState, Reference, ReferenceKind, Sigil, Trigger};
use crate::model::chat::draft::Draft;
use crate::model::chat::sub_agent::Kind;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::{Popup, PopupItem};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::ui::chat::composer::ComposerView;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("composer-kaneo", kaneo_attachments),
        scene("composer-attachments", attachments),
        scene("composer-gitlab-attachments", gitlab_attachments),
        scene("composer-issue-loading", issue_loading),
        scene("composer-gitlab-references", gitlab_references),
        scene("composer-at-files", at_files),
        scene("composer-at-chats", at_chats),
        scene("composer-slash", slash),
        scene("composer-model-picker", model_picker),
        scene("composer-queue", queue),
        scene("composer-queue-parked", queue_parked),
        scene("composer-drop", drop),
        scene("composer-gauge", gauge),
        scene("composer-new-chat", new_chat),
        scene("composer-summaries", summaries),
        scene("composer-shell", shell),
    ]
}

/// The open Session of the selected Workspace, the tab every scene opens.
pub(in crate::ui::snapshots) fn open_session() -> SessionId {
    session_id(1)
}

/// Session `n` of the selected Workspace.
pub(super) fn session_id(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

/// A Session of the selected Workspace named `name` in `state`, ranked
/// `n`th.
pub(super) fn session(n: u128, name: &str, state: SessionState, unread: u32) -> SessionSummary {
    SessionSummary {
        name: Some(name.to_owned()),
        rank: format!("{n:0>4}"),
        unread,
        thinking: Some(ThinkingLevel::High),
        context: Some(ContextUsage {
            used: 142_318,
            window: 200_000,
        }),
        ..SessionSummary::new(
            session_id(n),
            workspace_id(fixtures::SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            state,
        )
    }
}

/// Three tabs: the open one working, one finished and unread, one failed.
pub(in crate::ui::snapshots) fn three_tabs() -> Vec<SessionSummary> {
    vec![
        session(1, "Fix the dock height", SessionState::Running, 0),
        session(2, "Review the diff", SessionState::Idle, 4),
        session(
            3,
            "Rate limit handling",
            SessionState::Failed {
                failure: TurnFailure::RateLimit { resets_at: None },
            },
            1,
        ),
    ]
}

/// The crowded fixtures with `sessions` in the selected Workspace, `open`
/// its open tab and `draft` that tab's draft.
pub(in crate::ui::snapshots) fn app_with(
    sessions: Vec<SessionSummary>,
    open: TabKey,
    draft: Option<Draft>,
) -> AppState {
    let mut app = fixtures::crowded();
    // The fixtures' own Session of the Workspace makes way for these.
    let theirs = SessionId::from_uuid(workspace_id(fixtures::SELECTED).uuid());
    let closed = app
        .store()
        .sessions
        .get(&theirs)
        .cloned()
        .map(|summary| SessionSummary {
            state: SessionState::Closed,
            ..summary
        });
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(
        closed.into_iter().chain(sessions).collect(),
    )));
    let chat = app.chat_mut();
    chat.workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .active = Some(open);
    if let Some(draft) = draft {
        chat.drafts.insert(open, draft);
    }
    app
}

/// `app` with the marks of `session`'s tab and Agents row read off
/// `activity`, as the daemon's summary would carry them: the tab says what
/// the strip over its composer says.
pub(in crate::ui::snapshots) fn with_marks(
    mut app: AppState,
    session: SessionId,
    activity: &ensemblr_client::SessionActivity,
) -> AppState {
    let workspace = workspace_id(fixtures::SELECTED);
    let brief = ensemblr_client::ActivityBrief {
        background: u16::try_from(activity.background.len()).unwrap_or(u16::MAX),
        goal: activity.goal.as_ref().map(|goal| goal.status.clone()),
        stale: activity.stale,
    };
    let sessions: Vec<SessionSummary> = app
        .store()
        .sessions_of(workspace)
        .cloned()
        .map(|mut summary| {
            if summary.id == session {
                summary.activity = brief.clone();
            }
            summary
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(sessions)));
    app
}

/// Makes the open tab's timeline for its Session.
pub(in crate::ui::snapshots) type MakeTimeline =
    Box<dyn FnOnce(SessionId, &mut App) -> Entity<SessionTimeline>>;

/// The Main window on `app` in `chrome`, its open tab's views made, B's
/// rows of every kind above the composer with `detail` when given; `then`
/// sets the composer up.
pub(in crate::ui::snapshots) fn chat_window(
    app: AppState,
    detail: Option<SessionDetail>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<ChatTabsView>, Option<&Entity<ComposerView>>, &mut Window, &mut App),
) -> AnyView {
    let make = detail.map(|detail| -> MakeTimeline {
        Box::new(move |session, cx| {
            let rows = super::fixtures::kinds();
            cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), Some(detail)))
        })
    });
    timeline_window(app, make, chrome, window, cx, then)
}

/// The Main window on `app` in `chrome`, its open tab showing the
/// timeline `make` makes, when given; `then` sets the views up.
pub(in crate::ui::snapshots) fn timeline_window(
    app: AppState,
    make: Option<MakeTimeline>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<ChatTabsView>, Option<&Entity<ComposerView>>, &mut Window, &mut App),
) -> AnyView {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    open_tab(&main, make, window, cx, then);
    main.into()
}

/// Shows the timeline `make` makes, when given, in `main`'s open tab and
/// makes the tab's views; `then` sets them up.
pub(in crate::ui::snapshots) fn open_tab(
    main: &Entity<MainWindow>,
    make: Option<MakeTimeline>,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<ChatTabsView>, Option<&Entity<ComposerView>>, &mut Window, &mut App),
) {
    let chat = main.read(cx).chat().clone();
    let tabs = chat.read(cx).current().cloned();
    if let (Some(tabs), Some(make)) = (tabs, make) {
        let session = match tabs.read(cx).active() {
            Some(TabKey::Session(session)) => session,
            _ => open_session(),
        };
        let timeline = make(session, cx);
        tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
    }
    chat.update(cx, |chat, cx| chat.build_views(window, cx));
    let composer = chat.read(cx).composer().cloned();
    // The models the daemon would have answered with.
    if let Some(composer) = &composer {
        let state = composer.read(cx).state().clone();
        state.update(cx, |state, _| state.set_catalogue(catalogue()));
    }
    then(&chat, composer.as_ref(), window, cx);
}

/// A file of the worktree.
fn file(name: &str, path: &str, kind: AttachmentKind) -> Attachment {
    Attachment {
        kind,
        name: name.to_owned(),
        path: PathBuf::from(path),
        bytes: 2_048,
        preview: None,
    }
}

/// Stored text in the tray.
fn stored(name: &str, preview: &str) -> Attachment {
    Attachment {
        kind: AttachmentKind::Text,
        name: name.to_owned(),
        path: PathBuf::from(format!(".context/attachments/3f9a/{name}")),
        bytes: 18_400,
        preview: Some(preview.to_owned()),
    }
}

/// The token over `word` in `text`.
fn token(text: &str, word: &str, attachment: Attachment) -> Token {
    let start = text.find(word).unwrap_or(0);
    let range = u32::try_from(start).unwrap()..u32::try_from(start + word.len()).unwrap();
    Token { range, attachment }
}

/// C1: a file, a picture, a folder, a pull request, a Linear issue and
/// another Session inline, one still storing, two stored texts in the tray, the send key's
/// hint.
fn attachments(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let text = "Compare lib.rs against shot.png and keep the docs layout of PR #42 for TSC-326, \
                as Review the diff said. Also ";
    let message = Message {
        text: text.to_owned(),
        tokens: vec![
            token(
                text,
                "lib.rs",
                file(
                    "lib.rs",
                    "crates/ensemblr-ui/src/lib.rs",
                    AttachmentKind::File,
                ),
            ),
            token(
                text,
                "shot.png",
                file(
                    "shot.png",
                    ".context/attachments/9c1e/shot.png",
                    AttachmentKind::Image,
                ),
            ),
            token(text, "docs", file("docs", "docs", AttachmentKind::Folder)),
            token(
                text,
                "PR #42",
                file(
                    "PR #42",
                    "https://github.com/acme/app/pull/42",
                    AttachmentKind::PullRequest,
                ),
            ),
            token(
                text,
                "TSC-326",
                file(
                    "TSC-326",
                    "https://linear.app/acme/issue/TSC-326/align-the-title-band",
                    AttachmentKind::LinearIssue,
                ),
            ),
            token(
                text,
                "Review the diff",
                file(
                    "Review the diff",
                    &session_id(2).to_string(),
                    AttachmentKind::Session,
                ),
            ),
        ],
        tray: vec![
            stored(
                "Pasted text.txt",
                "thread 'main' panicked at crates/ensemblr-app/src/ui/chat/view.rs:212:9:\nassertion failed: shown.composer_height > 0.",
            ),
            stored(
                "Run · dev-server",
                "error[E0599]: no method named `background_spawn` found\n  --> src/state/chat/composer/attach.rs:90:26",
            ),
        ],
    };
    let draft = Draft {
        cursor: text.len(),
        message,
        ..Draft::default()
    };
    let app = app_with(three_tabs(), TabKey::Session(open_session()), Some(draft));
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            let Some(composer) = composer else {
                return;
            };
            composer.update(cx, |composer, cx| {
                let token = composer
                    .state()
                    .update(cx, |state, _| state.storing_token("notes.md"));
                composer.input().update(cx, |input, cx| {
                    let end = input.value().len();
                    let _ = input.replace_range_with_token(end..end, token, window, cx);
                });
            });
        },
    )
}

/// Draws the chat in `chrome`, `window` and `cx` with a draft of `text`,
/// each of `chips` (its word, address and kind) as a chip over that word.
fn draft_window(
    text: &str,
    chips: &[(&str, &str, AttachmentKind)],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let message = Message {
        text: text.to_owned(),
        tokens: chips
            .iter()
            .map(|&(word, url, kind)| token(text, word, file(word, url, kind)))
            .collect(),
        tray: Vec::new(),
    };
    let draft = Draft {
        cursor: text.len(),
        message,
        ..Draft::default()
    };
    let app = app_with(three_tabs(), TabKey::Session(open_session()), Some(draft));
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// A GitHub issue's chip clicked while its issue is still being read: the
/// mark in its place, on the sent prompt's chip and on the composer's.
fn issue_loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    const PAGE: &str = "https://github.com/acme/app/issues/12";
    let text = "Fix #12 as it describes. ";
    let chip = file("#12", PAGE, AttachmentKind::GithubIssue);
    let message = Message {
        text: text.to_owned(),
        tokens: vec![token(text, "#12", chip.clone())],
        tray: vec![chip],
    };
    let draft = Draft {
        cursor: text.len(),
        message: message.clone(),
        ..Draft::default()
    };
    let key = TabKey::Session(open_session());
    let mut app = app_with(three_tabs(), key, Some(draft));
    let prompt = crate::model::chat::echo::new_prompt_id();
    let echoed = (prompt, crate::model::chat::echo::EchoState::Sending);
    app.chat_mut().echo(key, message, echoed);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, composer, _, cx| {
            let Some(composer) = composer else {
                return;
            };
            let app = composer.read(cx).state().read(cx).app().clone();
            app.update(cx, |app, cx| {
                app.set_issues_fixture(crate::model::issues::IssuesModel::clicked(PAGE), cx);
            });
        },
    )
}

/// A GitLab issue and a merge request as chips inside the message: their
/// marks are the issue's and the pull-request's, their names `#iid` and
/// `MR !iid`.
fn gitlab_attachments(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let text = "Fix #12 the way MR !7 does, and see MR !9 for what was merged. Also ";
    let chips = [
        (
            "#12",
            "https://gitlab.com/acme/app/-/issues/12",
            AttachmentKind::GitlabIssue,
        ),
        (
            "MR !7",
            "https://gitlab.com/acme/app/-/merge_requests/7",
            AttachmentKind::MergeRequest,
        ),
        (
            "MR !9",
            "https://gitlab.com/acme/app/-/merge_requests/9",
            AttachmentKind::MergeRequest,
        ),
    ];
    draft_window(text, &chips, chrome, window, cx)
}

/// The `#` popup on a GitLab Project: merge requests open, draft, merged and
/// closed, then an open issue, a closed one and a closed one on a
/// self-managed host.
/// In `chrome` and `window`, through `cx`.
fn gitlab_references(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let merge = |iid: u64, title: &str, state: PullState| Reference {
        kind: ReferenceKind::MergeRequest(state),
        identifier: format!("!{iid}"),
        title: title.to_owned(),
        url: format!("https://gitlab.com/acme/app/-/merge_requests/{iid}"),
        organization: None,
        state: None,
        state_name: String::new(),
    };
    let issue = |iid: u64, title: &str, state: IssueState| Reference {
        kind: ReferenceKind::GitlabIssue,
        identifier: format!("#{iid}"),
        title: title.to_owned(),
        url: format!("https://gitlab.com/acme/app/-/issues/{iid}"),
        organization: None,
        state: Some(state),
        state_name: String::new(),
    };
    let rows = vec![
        merge(
            7,
            "Keep the sidebar's order across restarts",
            PullState::Open,
        ),
        merge(
            9,
            "Drop the Account file before a sign-out",
            PullState::Draft,
        ),
        merge(5, "Fix a typo in the README", PullState::Merged),
        merge(3, "Try a second sidebar", PullState::Closed),
        issue(
            12,
            "The strip overflows on narrow windows",
            IssueState::Open,
        ),
        issue(8, "Crash on an empty Backlog", IssueState::Completed),
        Reference {
            url: "https://git.acme.dev/acme/app/-/issues/4".to_owned(),
            ..issue(4, "Search forgets its filter", IssueState::Completed)
        },
    ];
    filled(chrome, window, cx, move |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("Look at #", window, cx);
            let popup = Popup {
                trigger: Trigger {
                    sigil: Sigil::Issues,
                    at: 8,
                    query: String::new(),
                },
                items: rows.into_iter().map(PopupItem::Reference).collect(),
                selected: 0,
                index: None,
            };
            composer
                .state()
                .update(cx, |state, cx| state.show_popup(popup, cx));
        });
    })
}

/// C2: the `@` popup with the matched characters in 600: the query's
/// characters, matched at each path's last "tabs".
/// In `chrome` and `window`, through `cx`.
fn at_files(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let found = |path: &str, dir: bool| {
        let at = u32::try_from(path.rfind("tabs").unwrap_or(0)).unwrap();
        PopupItem::File(FileMatch {
            path: PathBuf::from(path),
            dir,
            positions: (at..at + 4).collect(),
        })
    };
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("Why does the strip overflow? Look at @tabs", window, cx);
            let popup = Popup {
                trigger: Trigger {
                    sigil: Sigil::Files,
                    at: 37,
                    query: "tabs".to_owned(),
                },
                items: vec![
                    found(
                        "apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs.rs",
                        false,
                    ),
                    found("apps/ensemblr/crates/ensemblr-app/src/ui/chat/tabs", true),
                    found(
                        "apps/ensemblr/crates/ensemblr-app/src/model/chat/tabs.rs",
                        false,
                    ),
                    found(
                        "apps/ensemblr/crates/ensemblr-app/src/state/chat/tabs.rs",
                        false,
                    ),
                    found(
                        "apps/ensemblr/crates/ensemblr-app/src/strings/chat/tabs.rs",
                        false,
                    ),
                    found("docs/plan/ensemblr/design/tabs.md", false),
                ],
                selected: 0,
                index: Some(IndexState::Ready),
            };
            composer
                .state()
                .update(cx, |state, cx| state.show_popup(popup, cx));
        });
    })
}

/// The `@` popup's chats above its files: a chat, a Leaf and a closed
/// Manager whose names hold "re", then the files that match.
/// In `chrome` and `window`, through `cx`.
fn at_chats(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let chat = |n: u128, name: &str, kind: Kind, closed: bool| {
        PopupItem::Chat(ChatRef {
            session: session_id(n),
            name: name.to_owned(),
            kind,
            closed,
        })
    };
    let file = |path: &str| {
        PopupItem::File(FileMatch {
            path: PathBuf::from(path),
            dir: false,
            positions: Vec::new(),
        })
    };
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("What did @re", window, cx);
            let popup = Popup {
                trigger: Trigger {
                    sigil: Sigil::Files,
                    at: 9,
                    query: "re".to_owned(),
                },
                items: vec![
                    chat(2, "Review the diff", Kind::Chat, false),
                    chat(4, "Read the renderer", Kind::Leaf, false),
                    chat(5, "Refactor plan", Kind::Manager, true),
                    file("apps/ensemblr/crates/ensemblr-app/src/ui/chat/view/render.rs"),
                    file("README.md"),
                ],
                selected: 0,
                index: Some(IndexState::Ready),
            };
            composer
                .state()
                .update(cx, |state, cx| state.show_popup(popup, cx));
        });
    })
}

/// The slash commands a Claude Code Session offers.
fn commands() -> Vec<SlashCommandInfo> {
    let command = |name: &str, description: &str| SlashCommandInfo {
        name: name.to_owned(),
        description: description.to_owned(),
    };
    vec![
        command(
            "compact",
            "Clear the conversation but keep a summary in context",
        ),
        command("review", "Review a pull request"),
        command("pr-comments", "Get the comments from a GitHub pull request"),
        command(
            "init",
            "Write a CLAUDE.md with the codebase's documentation",
        ),
        command("security-review", "Review the pending changes for security"),
    ]
}

/// C3: the `/` popup over the Session's commands.
fn slash(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let detail = SessionDetail {
        commands: commands(),
        ..SessionDetail::default()
    };
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(detail),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                composer.update(cx, |composer, cx| composer.fill("/re", window, cx));
            }
        },
    )
}

/// Returns the Main window on three tabs, the open one's Session idle with
/// rows of every kind, in `chrome` and `window` through `cx`, after `then`
/// ran on its composer.
pub(in crate::ui::snapshots) fn filled(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&Entity<ComposerView>, &mut Window, &mut App),
) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                then(composer, window, cx);
            }
        },
    )
}

/// The models the Harnesses offer.
pub(in crate::ui::snapshots) fn catalogue() -> Catalogue {
    let model =
        |id: &str, harness, provider: &str, name: &str, levels: &[ThinkingLevel], default: bool| {
            ModelEntry {
                id: id.to_owned(),
                harness,
                provider: provider.to_owned(),
                display_name: name.to_owned(),
                levels: levels.to_vec(),
                default_level: levels.get(levels.len().saturating_sub(1).min(2)).copied(),
                is_default: default,
                context_window: Some(200_000),
            }
        };
    let all = [
        ThinkingLevel::Low,
        ThinkingLevel::Medium,
        ThinkingLevel::High,
        ThinkingLevel::Xhigh,
        ThinkingLevel::Max,
    ];
    Catalogue::of([
        model(
            "claude-opus-4-1",
            HarnessId::ClaudeCode,
            "Anthropic",
            "Opus 4.1",
            &all,
            true,
        ),
        model(
            "claude-sonnet-4-5",
            HarnessId::ClaudeCode,
            "Anthropic",
            "Sonnet 4.5",
            &all[..3],
            false,
        ),
        model(
            "claude-haiku-4-5",
            HarnessId::ClaudeCode,
            "Anthropic",
            "Haiku 4.5",
            &[],
            false,
        ),
        model(
            "gpt-5.2",
            HarnessId::Codex,
            "OpenAI",
            "GPT-5.2",
            &all[..4],
            false,
        ),
        model(
            "gpt-5.2-codex",
            HarnessId::Codex,
            "OpenAI",
            "GPT-5.2 Codex",
            &all[..4],
            false,
        ),
    ])
}

/// C4: the model picker open, by provider, Codex's models disabled in a
/// Claude Code Session that has sent.
/// In `chrome` and `window`, through `cx`.
fn model_picker(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| composer.toggle_picker(window, cx));
    })
}

/// Two queued messages, held or not.
fn queued(parked: bool) -> SessionDetail {
    let text = "Then run the snapshot harness at 960 and 2560 and look at both";
    SessionDetail {
        queue: vec![
            QueuedMessage {
                prompt_id: None,
                message: Message::text("Also keep the tray when a turn is stopped"),
                parked,
            },
            QueuedMessage {
                prompt_id: None,
                message: Message {
                    text: text.to_owned(),
                    tokens: Vec::new(),
                    tray: vec![stored("Run · snapshots", "warning: 2 scenes changed")],
                },
                parked,
            },
        ],
        ..SessionDetail::default()
    }
}

/// C5: the follow-up queue's strip while a turn runs.
fn queue(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    chat_window(
        app,
        Some(queued(false)),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                composer.update(cx, |composer, cx| composer.fill("And the", window, cx));
            }
        },
    )
}

/// C5: the queue held after a stop, with Resume.
fn queue_parked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut sessions = three_tabs();
    sessions[0].state = SessionState::Idle;
    let app = app_with(sessions, TabKey::Session(open_session()), None);
    chat_window(app, Some(queued(true)), chrome, window, cx, |_, _, _, _| {})
}

/// The same held queue once Resume was refused because the plan tool isn't
/// connected: the strip says why.
pub(in crate::ui::snapshots) fn resume_refused(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut sessions = three_tabs();
    sessions[0].state = SessionState::Idle;
    let app = app_with(sessions, TabKey::Session(open_session()), None);
    let refused = |_: &_, composer: Option<&Entity<ComposerView>>, _: &mut _, cx: &mut App| {
        let state = composer.map(|composer| composer.read(cx).state().clone());
        if let Some(state) = state {
            let why = crate::strings::tr("agent-failure-plan-tool-disconnected");
            state.update(cx, |state, cx| state.show_problem(why, cx));
        }
    };
    chat_window(app, Some(queued(true)), chrome, window, cx, refused)
}

/// C7: files dragged over the composer light its border.
/// In `chrome` and `window`, through `cx`.
fn drop(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, window, cx| {
        composer.update(cx, |composer, cx| {
            composer.fill("Here are the logs from last night:", window, cx);
            composer.show_drop(cx);
        });
    })
}

/// C8: the gauge's popover: the window's count, bar and share.
/// In `chrome` and `window`, through `cx`.
fn gauge(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    filled(chrome, window, cx, |composer, _, cx| {
        composer.update(cx, ComposerView::show_gauge);
    })
}

/// The `!` (ADR 0188): a shell command in the field with its cue under it,
/// below the prompt an earlier one sent, its terminal's chip.
fn shell(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = app_with(three_tabs(), TabKey::Session(open_session()), None);
    let make: MakeTimeline = Box::new(|session, cx| {
        let rows = super::fixtures::kinds()
            .into_iter()
            .chain([super::fixtures::shell_prompt(
                60,
                3,
                "cargo test -p ensemblr-core",
            )])
            .collect();
        let detail = Some(SessionDetail::default());
        cx.new(|_| SessionTimeline::with_rows(session, rows, Vec::new(), detail))
    });
    timeline_window(
        app,
        Some(make),
        chrome,
        window,
        cx,
        |_, composer, window, cx| {
            if let Some(composer) = composer {
                composer.update(cx, |composer, cx| {
                    composer.fill("!just ui-snapshots-fast ensemblr", window, cx);
                });
            }
        },
    )
}

/// A draft tab: no Session yet, the placeholder that says so, the picker
/// on the Harness's default.
fn new_chat(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut app = app_with(three_tabs(), TabKey::Draft(9_001), None);
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .drafts
        .push(9_001);
    chat_window(app, None, chrome, window, cx, |_, _, _, _| {})
}

/// A new chat with three earlier chats' summaries to suggest, one title
/// too long for its chip.
fn summaries(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    #[expect(
        clippy::cast_possible_wrap,
        reason = "a fixed instant in 2026 fits an i64"
    )]
    let now = ensemblr_ui::snapshots::FROZEN_AT as i64;
    let saved = |n: u128, title: &str, hours: i64| ensemblr_client::SavedSummary {
        session: Some(session_id(n)),
        title: title.to_owned(),
        captured_at: now - hours * 3_600_000,
        path: PathBuf::from(format!(".context/summaries/{n}.md")),
    };
    let summaries = vec![
        saved(7, "Whole-repo audit and fixes for its twenty findings", 2),
        saved(8, "Fleet and integrations audit", 5),
        saved(9, "Lean apps build", 26),
    ];
    let mut app = app_with(three_tabs(), TabKey::Draft(9_001), None);
    app.chat_mut()
        .workspaces
        .entry(workspace_id(fixtures::SELECTED))
        .or_default()
        .drafts
        .push(9_001);
    chat_window(app, None, chrome, window, cx, |_, composer, _, cx| {
        if let Some(composer) = composer {
            let state = composer.read(cx).state().clone();
            state.update(cx, |state, cx| state.set_summaries(summaries, cx));
        }
    })
}

/// Renders a draft with a Kaneo issue chip in `chrome`, `window` and `cx`.
fn kaneo_attachments(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let text = "Work on APP-30 and keep the selected card visible. ";
    let chips = [(
        "APP-30",
        "https://cloud.kaneo.app/dashboard/organization/org-acme/project/app/task/issue-30",
        AttachmentKind::KaneoIssue,
    )];
    draft_window(text, &chips, chrome, window, cx)
}
