//! The observer behind the automation notices (ADR 0317): it shows
//! [`NoticeState`] what every Machine declares, keeps what was said in a file
//! beside the layout, and words each notice. The app delivers them.

use std::path::{Path, PathBuf};

use ensemblr_client::AutomationList;
use ensemblr_core::{AutomationName, EnvironmentId, ProjectId};
use gpui::Entity;
use gpui_component::button::Button;
use gpui_component::notification::Notification;

use super::app::AppState;
use super::automation_overview::Stamp;
use crate::model::View;
use crate::model::automations::notices::{Heard, Kind, Notice, NoticeState};
use crate::model::environment::UNKNOWN;
use crate::model::settings::{Pane, Route};
use crate::strings::notifications as words;

/// The file that remembers what was said.
const FILE: &str = "automation-notices.json";

/// What was said, and where it is kept.
#[derive(Debug, Default)]
pub(crate) struct Observer {
    state: NoticeState,
    /// `None` keeps it in memory only, as in tests.
    file: Option<PathBuf>,
    /// The app as it was last looked at.
    seen: Option<Stamp>,
}

impl Observer {
    /// The observer of `app`, with what an earlier run said.
    pub(crate) fn open(app: &AppState) -> Self {
        let file = app
            .places
            .as_ref()
            .map(|places| places.app_layout().with_file_name(FILE));
        Self {
            state: file.as_deref().map(read).unwrap_or_default(),
            file,
            seen: None,
        }
    }

    /// Looks at `app` at `now`, milliseconds since the Unix epoch, saves what
    /// changed and returns what to say. With the app as it was at the last
    /// look and no wait over, there is nothing to look at.
    pub(crate) fn observe(&mut self, app: &AppState, now: i64) -> Vec<Notice> {
        let stamp = app.automations_stamp();
        if self.seen.as_ref() == Some(&stamp) && self.wakes_at().is_none_or(|at| at > now) {
            return Vec::new();
        }
        self.seen = Some(stamp);
        let before = self.state.saved().clone();
        let overview = app.automation_overview(now);
        let notices = self.state.observe(&heard(app), &overview.repositories, now);
        if let Some(file) = &self.file
            && *self.state.saved() != before
        {
            write(file, &self.state);
        }
        notices
    }

    /// When to look again though nothing changed, milliseconds since the Unix
    /// epoch.
    pub(crate) fn wakes_at(&self) -> Option<i64> {
        self.state.wakes_at()
    }
}

/// Every Project of each Environment of `app` that has said what it declares.
fn heard(app: &AppState) -> Vec<Heard> {
    app.environments
        .all()
        .filter(|(_, conn)| conn.duplicate_of.is_none())
        .map(|(_, conn)| (conn.id.unwrap_or(UNKNOWN), conn))
        .filter(|(env, _)| app.declares_known(*env))
        .flat_map(|(env, conn)| {
            conn.store.projects().map(move |project| Heard {
                env,
                project: project.id,
                key: project.origin.clone(),
                names: conn.store.automations(project.id).and_then(names),
            })
        })
        .collect()
}

/// The automations `list` declares; `None` when the daemon couldn't read them.
fn names(list: &AutomationList) -> Option<Vec<AutomationName>> {
    let unreadable = list.automations.is_empty() && list.fetch_error.is_some();
    (!unreadable).then(|| list.automations.iter().map(|view| view.name).collect())
}

/// What `file` remembers; nothing when there is none or it can't be read.
fn read(file: &Path) -> NoticeState {
    let text = match std::fs::read(file) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, "couldn't read which automation notices were shown");
            }
            return NoticeState::default();
        }
    };
    serde_json::from_slice(&text).unwrap_or_else(|error| {
        tracing::warn!(%error, "couldn't read which automation notices were shown");
        NoticeState::default()
    })
}

/// Saves `state` to `file`; a failure is logged.
fn write(file: &Path, state: &NoticeState) {
    let written = serde_json::to_vec(state)
        .map_err(std::io::Error::other)
        .and_then(|text| ensemblr_desktop::files::write_atomically(file, &text));
    if let Err(error) = written {
        tracing::warn!(%error, "couldn't remember which automation notices were shown");
    }
}

/// The title and body of `notice`. A `private` one is for a lock screen and
/// holds no name.
pub(crate) fn text(notice: &Notice, private: bool) -> (String, String) {
    if private {
        let title = match notice.kind {
            Kind::CantRun(_) => words::CANT_RUN_PRIVATE,
            Kind::FetchFailed | Kind::Failing => words::FAILING_PRIVATE,
            Kind::Ready => words::READY_PRIVATE,
        };
        return (title.get().to_owned(), String::new());
    }
    let name = notice.name.to_string();
    let repository = notice.repository.as_str();
    let many = notice.count > 1;
    match &notice.kind {
        Kind::CantRun(cause) => {
            let title = if many {
                words::cant_run_many(notice.count)
            } else {
                words::cant_run(&name, repository)
            };
            (title, crate::strings::automations_page::status(cause))
        }
        Kind::FetchFailed => {
            let title = if many {
                words::cant_run_many(notice.count)
            } else {
                words::cant_run(&name, repository)
            };
            (title, words::FETCH_FAILED_BODY.get().to_owned())
        }
        Kind::Failing if many => (
            words::failing_many(notice.count, repository),
            words::FAILING_MANY_BODY.get().to_owned(),
        ),
        Kind::Failing => (
            words::failing(&name, repository),
            words::FAILING_BODY.get().to_owned(),
        ),
        Kind::Ready if many => (
            words::ready_many(notice.count, repository),
            words::READY_MANY_BODY.get().to_owned(),
        ),
        Kind::Ready => (
            words::ready(&name, repository),
            words::READY_BODY.get().to_owned(),
        ),
    }
}

/// The page a notice about `at` opens: the Automations of that Environment's
/// Project, else You → Automations.
pub(crate) const fn route(at: Option<(EnvironmentId, ProjectId)>) -> Route {
    match at {
        Some((env, project)) => Route {
            pane: Pane::RepoAutomations,
            project: Some(project),
            env: Some(env),
        },
        None => Route {
            pane: Pane::Automations,
            project: None,
            env: None,
        },
    }
}

/// `notice` as a toast, whose Review button shows its page in `app`.
pub(crate) fn toast(app: &Entity<AppState>, notice: &Notice) -> Notification {
    let (title, body) = text(notice, false);
    let route = route(notice.at);
    let app = app.clone();
    let note = match notice.kind {
        Kind::Ready => Notification::info(body),
        Kind::CantRun(_) | Kind::FetchFailed | Kind::Failing => Notification::warning(body),
    };
    note.title(title).action(move |_, _, cx| {
        let app = app.clone();
        Button::new("automation-notice-review")
            .label(words::REVIEW.get())
            .on_click(cx.listener(move |note, _, window, cx| {
                app.update(cx, |app, cx| app.show(View::Settings(route), cx));
                note.dismiss(window, cx);
            }))
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_client::WorkspacesEvent;
    use ensemblr_core::automation::state::AutomationState;
    use ensemblr_core::{EnvironmentId, ProjectId};
    use uuid::Uuid;

    use super::{Observer, read, text, write};
    use crate::model::automations::notices::{Kind, Notice, NoticeState};
    use crate::model::automations::status::Cause;
    use crate::model::automations::testing::{command, declared, list};
    use crate::model::workspaces::testing::project_id;
    use crate::state::app::{AppState, Feed};
    use crate::state::automation_overview::Overviewed;

    /// A notice of `kind` about `implement` in `website`.
    fn notice(kind: Kind) -> Notice {
        Notice {
            at: Some((
                EnvironmentId::from_uuid(Uuid::from_u128(1)),
                ProjectId::from_uuid(Uuid::from_u128(2)),
            )),
            count: 1,
            name: "implement".parse().expect("an automation name"),
            repository: "website".to_owned(),
            runner: EnvironmentId::from_uuid(Uuid::from_u128(1)),
            kind,
        }
    }

    #[test]
    fn a_lock_screen_notice_names_nothing() {
        let kinds = [
            Kind::CantRun(Cause::Waiting {
                machines: "build-box".to_owned(),
            }),
            Kind::FetchFailed,
            Kind::Failing,
            Kind::Ready,
        ];
        for kind in kinds {
            let (title, body) = text(&notice(kind), true);
            let said = format!("{title}{body}");
            assert_ne!(title, "");
            for name in ["implement", "website", "build-box"] {
                assert!(!said.contains(name), "{said}");
            }
        }
    }

    #[test]
    fn a_notice_elsewhere_names_the_automation_and_the_repository() {
        let (title, _) = text(&notice(Kind::Failing), false);
        assert!(
            title.contains("implement") && title.contains("website"),
            "{title}"
        );
    }

    #[test]
    fn a_notice_of_several_says_how_many() {
        let many = Notice {
            count: 3,
            ..notice(Kind::Ready)
        };

        let (title, _) = text(&many, false);

        assert!(title.contains('3') && title.contains("website"), "{title}");
        assert!(!title.contains("implement"), "{title}");
    }

    #[test]
    fn a_wait_that_is_over_is_looked_at_though_the_app_is_unchanged() {
        let mut app = AppState::two_environments();
        let block = command("just triage", "1h");
        let changed = declared("triage", &block, AutomationState::Changed);
        let mut triage = list(vec![changed], false);
        triage.project = project_id(1);
        app.fold(Feed::Event(WorkspacesEvent::AutomationsChanged(triage)));
        app.overviewed.insert(
            EnvironmentId::from_uuid(Uuid::from_u128(1)),
            Overviewed::Known,
        );
        let mut observer = Observer::default();
        assert_eq!(observer.observe(&app, 0), Vec::new());

        let said = observer.observe(&app, observer.wakes_at().expect("a wait"));

        assert_eq!(said.len(), 1);
    }

    #[test]
    fn an_unreadable_file_remembers_nothing_and_is_replaced() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("app").join("automation-notices.json");
        assert_eq!(read(&file), NoticeState::default());
        write(&file, &NoticeState::default());
        assert_eq!(read(&file), NoticeState::default());
        std::fs::write(&file, b"not json").expect("writes");
        assert_eq!(read(&file), NoticeState::default());
    }
}
