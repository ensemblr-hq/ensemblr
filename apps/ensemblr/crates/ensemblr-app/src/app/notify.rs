//! Desktop notifications (phase 7 §2.8; phase 8 §1.7): each Session that
//! finished, needs the user or failed, its tab's name over its
//! Workspace's, while the Main window isn't the one the user is in or the
//! Session's tab isn't the one on screen; a script that waits for a
//! password; that the app stays in the tray, and how many agents keep
//! working after Quit. config.json's `desktopNotifications` turns the
//! Sessions' off and `notificationSound` asks the server for its sound.
//! Linux raises them over `org.freedesktop.Notifications`, where a click
//! opens its Workspace and tab. macOS uses the app bundle's system
//! notification center; activating one reopens the app. macOS agent notices
//! keep names and transcript-derived text out of the lock screen (Concierge
//! ADR 0063; phase 7 Q8).

mod automations;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod sessions;

#[cfg(target_os = "linux")]
pub(super) use linux::Notifier;
#[cfg(target_os = "macos")]
pub(super) use macos::Notifier;

use ensemblr_client::SessionSummary;
use ensemblr_core::activity::NeedsYou;
use ensemblr_core::{EnvironmentId, ProjectId, SessionId, WorkspaceId};
use gpui::{App, Global};

use super::{Ensemblr, show_main};
use crate::command::{OpenNotification, OpenWorkspaceById};
use crate::model::View;
use crate::model::chat::TabKey;
use crate::model::tray as tray_model;
use crate::runtime::Io;
use crate::state::app::AppState;
use crate::strings;
use crate::strings::chat::tabs as words;
use sessions::{Happened, Seen, Silent};

/// One notification: what it says, and what a click on it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Notice {
    /// Its first line.
    pub(super) summary: String,
    /// What it says under that.
    pub(super) body: String,
    /// What a click opens; `None` opens nothing.
    pub(super) opens: Option<Opens>,
}

/// What a click on a notification opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Opens {
    /// A Workspace, and a Session's tab in it.
    Workspace {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The tab to open there, a Session's.
        session: Option<SessionId>,
    },
    /// Settings → Repository → Automations of a Project, else You →
    /// Automations.
    Automations {
        /// The Environment whose clone the page shows, and the Project; `None`
        /// for every repository's.
        at: Option<(EnvironmentId, ProjectId)>,
    },
}

impl Global for Seen {}

impl Global for Silent {}

/// Starts the notifier, and opens what a click on one names.
pub(super) fn start(io: &Io, cx: &mut App) {
    #[cfg(target_os = "linux")]
    let (notifier, mut clicks) = Notifier::start(io);
    #[cfg(target_os = "macos")]
    let (notifier, mut clicks) = Notifier::start(io, cx);
    cx.global_mut::<Ensemblr>().notifier = Some(notifier);
    cx.on_action(|action: &OpenNotification, cx| {
        let id = action.id.clone();
        cx.defer(move |cx| open_notification(&id, cx));
    });
    #[cfg(target_os = "linux")]
    cx.spawn(async move |cx| {
        while let Some(opens) = clicks.recv().await {
            cx.update(|cx| open(opens, cx));
        }
    })
    .detach();
    #[cfg(target_os = "macos")]
    cx.spawn(async move |cx| {
        while let Some(opens) = clicks.recv().await {
            cx.update(|cx| match opens {
                Some(opens) => open(opens, cx),
                None => {
                    show_main(cx);
                }
            });
        }
    })
    .detach();
}

/// Opens notification `id`: asks the daemon to clear it, then shows its sender's Workspace and
/// Session tab. One cleared in the meantime opens nothing.
fn open_notification(id: &crate::model::notifications::NotificationId, cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.clone();
    let target = app.update(cx, |app, cx| app.open_notification(id, cx));
    if let Some(target) = target {
        open(
            Opens::Workspace {
                workspace: target.workspace,
                session: target.session,
            },
            cx,
        );
    }
}

/// Opens `opens`: a Session's tab first, so the Workspace shows it, or a
/// page of Automations with the Main window in front.
fn open(opens: Opens, cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.clone();
    let (workspace, session) = match opens {
        Opens::Workspace { workspace, session } => (workspace, session),
        Opens::Automations { at } => {
            show_main(cx);
            let route = crate::state::automation_notices::route(at);
            app.update(cx, |app, cx| app.show(View::Settings(route), cx));
            return;
        }
    };
    if let Some(session) = session {
        app.update(cx, |app, cx| {
            let tabs = app.chat_mut().workspaces.entry(workspace).or_default();
            tabs.active = Some(TabKey::Session(session));
            cx.notify();
        });
    }
    // `command::handlers::app_actions` handles it, as for the tray.
    cx.dispatch_action(&OpenWorkspaceById { workspace });
}

/// Posts what the summaries' change says: each Session that finished,
/// needs the user or failed, each Workspace whose script newly waits
/// for a password, and what became of the automations.
pub(super) fn announce(cx: &mut App) {
    announce_passwords(cx);
    announce_sessions(cx);
    automations::changed(cx);
}

/// Posts a notification for each Workspace whose script newly waits for a
/// password while the Main window is hidden or in the background (a
/// Session's approvals and Questions come per Session).
fn announce_passwords(cx: &mut App) {
    let ensemblr = cx.global::<Ensemblr>();
    let store = ensemblr.app.read(cx).store();
    if store.revision() == 0 {
        return;
    }
    let now = tray_model::needing_you(store);
    let newly = ensemblr
        .needing
        .as_ref()
        .map(|before| tray_model::newly_needing(before, &now))
        .unwrap_or_default();
    let notices: Vec<Notice> = newly
        .into_iter()
        .filter(|(_, why)| *why == NeedsYou::Password)
        .filter_map(|(workspace, why)| {
            Some(Notice {
                summary: store.workspace(workspace)?.name.to_string(),
                body: strings::tray::needs_you(why).to_owned(),
                opens: Some(Opens::Workspace {
                    workspace,
                    session: None,
                }),
            })
        })
        .collect();
    cx.global_mut::<Ensemblr>().needing = Some(now);
    if notices.is_empty() || main_in_front(cx) {
        return;
    }
    post(notices, false, cx);
}

/// Posts a notification for each Session that finished, needs the user,
/// failed or went silent (Not responding, once per silence), unless the user is looking at its tab.
fn announce_sessions(cx: &mut App) {
    let app = cx.global::<Ensemblr>().app.clone();
    if app.read(cx).store().revision() == 0 {
        return;
    }
    let mut seen = std::mem::take(cx.default_global::<Seen>());
    let changes = seen.changes(app.read(cx).store().sessions.values());
    cx.set_global(seen);
    let mut silences = std::mem::take(cx.default_global::<Silent>());
    let newly_silent: Vec<SessionId> = app
        .read(cx)
        .store()
        .sessions
        .values()
        .filter(|summary| silences.see(summary.id, summary.unresponsive_since.is_some()))
        .map(|summary| summary.id)
        .collect();
    cx.set_global(silences);
    let notifications = app.read(cx).chat().preferences.notifications;
    if (changes.is_empty() && newly_silent.is_empty()) || !notifications.desktop {
        return;
    }
    let in_front = main_in_front(cx);
    let state = app.read(cx);
    let happenings = changes
        .into_iter()
        .map(|(session, happened)| (session, Some(happened)))
        .chain(newly_silent.into_iter().map(|session| (session, None)));
    let notices: Vec<Notice> = happenings
        .filter_map(|(session, happened)| {
            let summary = state.store().sessions.get(&session)?;
            if in_front && on_screen(state, summary) {
                return None;
            }
            match happened {
                Some(happened) => notice(state, summary, happened),
                None => silence_notice(state, summary),
            }
        })
        .collect();
    post(notices, notifications.sound, cx);
}

/// The Not responding notification for `summary`'s Session, none for a
/// sub-agent, which reports to its parent.
fn silence_notice(state: &AppState, summary: &SessionSummary) -> Option<Notice> {
    if summary.depth > 0 {
        return None;
    }
    let workspace = state.store().workspace(summary.workspace)?.name.to_string();
    Some(Notice {
        summary: words::label(Some(summary)).to_owned(),
        body: words::not_responding(&workspace),
        opens: Some(Opens::Workspace {
            workspace: summary.workspace,
            session: Some(summary.id),
        }),
    })
}

/// Whether `summary`'s tab is the one the Main window shows.
fn on_screen(state: &AppState, summary: &SessionSummary) -> bool {
    state.view() == View::Workspace
        && state.selected() == Some(summary.workspace)
        && state
            .chat()
            .workspaces
            .get(&summary.workspace)
            .and_then(|tabs| tabs.active)
            == Some(TabKey::Session(summary.id))
}

/// The notification for what happened to `summary`'s Session.
fn notice(state: &AppState, summary: &SessionSummary, happened: Happened) -> Option<Notice> {
    let workspace = state.store().workspace(summary.workspace)?.name.to_string();
    let body = match happened {
        Happened::Finished => words::finished(&workspace),
        Happened::NeedsYou { question } => words::needs_you(&workspace, question),
        Happened::Failed(failure) => words::failed(&workspace, failure),
    };
    Some(Notice {
        summary: words::label(Some(summary)).to_owned(),
        body,
        opens: Some(Opens::Workspace {
            workspace: summary.workspace,
            session: Some(summary.id),
        }),
    })
}

/// Raises `notices`, each with the sound when `sound`.
fn post(notices: Vec<Notice>, sound: bool, cx: &App) {
    if let Some(notifier) = &cx.global::<Ensemblr>().notifier {
        for notice in notices {
            // Raised on the I/O runtime; nothing waits for it here.
            drop(notifier.post_with(notice, sound));
        }
    }
}

/// Whether the Main window is open and the one the user is in.
fn main_in_front(cx: &mut App) -> bool {
    cx.global::<Ensemblr>().main.is_some_and(|main| {
        main.update(cx, |_, window, _| window.is_window_active())
            .unwrap_or(false)
    })
}

/// Text safe to put on macOS's lock screen. A Workspace or Session name may
/// have come from a repository or prompt, so an agent notice says only that
/// an update exists. App-lifecycle notices contain only Ensemblr's own copy,
/// and an automation's is worded without names when it is made.
#[cfg(any(target_os = "macos", test))]
fn private_text(notice: &Notice) -> (&str, &str) {
    if matches!(notice.opens, Some(Opens::Workspace { .. })) {
        (strings::tray::APP_NAME, strings::tr("tray-agent-update"))
    } else {
        (&notice.summary, &notice.body)
    }
}

/// The opaque notification tag for what a click opens. It carries
/// identifiers only, never notification text.
#[cfg(any(target_os = "macos", test))]
fn opens_tag(opens: Opens) -> String {
    match opens {
        Opens::Workspace { workspace, session } => {
            let session = session.map_or_else(|| "-".to_owned(), |session| session.to_string());
            format!("ensemblr:{workspace}:{session}")
        }
        Opens::Automations {
            at: Some((env, project)),
        } => format!("ensemblr:automations:{env}:{project}"),
        Opens::Automations { at: None } => "ensemblr:automations:all".to_owned(),
    }
}

/// Reads what a click opens back from the tag of a native
/// notification response. Invalid or unrelated tags open nothing.
#[cfg(any(target_os = "macos", test))]
fn opens_from_tag(tag: &str) -> Option<Opens> {
    let tagged = tag.strip_prefix("ensemblr:")?;
    if let Some(page) = tagged.strip_prefix("automations:") {
        if page == "all" {
            return Some(Opens::Automations { at: None });
        }
        let (env, project) = page.split_once(':')?;
        return Some(Opens::Automations {
            at: Some((env.parse().ok()?, project.parse().ok()?)),
        });
    }
    let (workspace, session) = tagged.split_once(':')?;
    Some(Opens::Workspace {
        workspace: workspace.parse().ok()?,
        session: match session {
            "-" => None,
            session => Some(session.parse().ok()?),
        },
    })
}

#[cfg(test)]
mod privacy_tests {
    use ensemblr_core::{SessionId, WorkspaceId};

    use super::{Notice, Opens, opens_from_tag, opens_tag, private_text};

    #[test]
    fn an_agent_notification_doesnt_expose_workspace_or_session_text() {
        let notice = Notice {
            summary: "secret session title".to_owned(),
            body: "Finished in confidential-client".to_owned(),
            opens: Some(Opens::Workspace {
                workspace: WorkspaceId::from_uuid(uuid::Uuid::from_u128(1)),
                session: Some(SessionId::from_uuid(uuid::Uuid::from_u128(2))),
            }),
        };

        let (title, body) = private_text(&notice);

        assert_eq!(title, crate::strings::tray::APP_NAME);
        assert_eq!(body, "An agent has an update.");
        assert!(!format!("{title}{body}").contains("secret"));
        assert!(!format!("{title}{body}").contains("confidential"));
    }

    #[test]
    fn a_native_tag_contains_ids_and_nothing_else() {
        let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(3));
        let session = SessionId::from_uuid(uuid::Uuid::from_u128(4));
        let opens = Opens::Workspace {
            workspace,
            session: Some(session),
        };

        let tag = opens_tag(opens);

        assert!(tag.contains(&workspace.to_string()));
        assert!(tag.contains(&session.to_string()));
        assert!(!tag.contains("secret"));
        assert_eq!(opens_from_tag(&tag), Some(opens));
        assert_eq!(opens_from_tag("gpui-component/notification/other"), None);
    }

    #[test]
    fn an_automation_notification_opens_its_page_again_from_its_tag() {
        let at = (
            ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(5)),
            ensemblr_core::ProjectId::from_uuid(uuid::Uuid::from_u128(6)),
        );

        for at in [Some(at), None] {
            let opens = Opens::Automations { at };
            assert_eq!(opens_from_tag(&opens_tag(opens)), Some(opens));
        }
    }
}
