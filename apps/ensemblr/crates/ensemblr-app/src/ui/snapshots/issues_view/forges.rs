//! The Issues view's GitHub and GitLab scenes (ADR 0314), with made-up
//! repositories and people.

mod stress;

use ensemblr_client::integrations::{
    ForgeIssueDetail, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome, ForgeIssueRights,
    ForgeIssueRow, ForgeListing, ForgeRepository, IssueComment, IssueDetail, NamedChoice,
    SourceFreshness, SourceProblem, TrackerSource,
};
use ensemblr_core::forge::Forge;
use ensemblr_core::integrations::{
    ContainerId, IssueContainer, IssueState, Person, TrackerIssue, TrackerKey,
};
use ensemblr_core::{EnvironmentId, ProjectId};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{fixture, main_saved, main_with};
use crate::model::View;
use crate::model::issues::IssuesModel;
use crate::model::issues::forge_open::Block;
use crate::model::issues::origin::{IssueContainerPick, IssueOrigin};
use crate::ui::snapshots::{Scene, scene};

/// Returns the forge scenes of the Issues view; takes no inputs.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("issues-view-forges", mixed),
        scene("issues-view-forges-repositories", repositories),
        scene("issues-view-github-only", one_repository),
        scene("issues-view-github-detail", detail_read),
        scene("issues-view-github-editor", editor),
        scene("issues-view-forges-loading", stress::loading),
        scene("issues-view-forges-saving", stress::saving),
        scene("issues-view-forges-dropped", stress::dropped),
        scene("issues-view-forges-picked", stress::picked),
        scene("issues-view-forges-long-list", stress::long_list),
        scene("issues-view-forges-large-list", stress::large_list),
        scene("issues-view-forges-switched", switched),
        scene("issues-view-forges-replaced", replaced),
        scene("issues-view-forges-long-detail", stress::long_detail),
        scene("issues-view-forges-long-editor", stress::long_editor),
        scene("issues-view-forges-conflict", conflict),
        scene("issues-view-forges-read-only", read_only),
        scene("issues-view-forges-failed", partial_failure),
        scene("issues-view-forges-capped", capped),
        scene("issues-view-forges-no-source", no_source),
        scene("issues-view-forges-disconnected", disconnected),
    ]
}

/// Returns the fixture's one Environment.
fn env() -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(7))
}

/// Returns the Project `n`.
fn project(n: u128) -> ProjectId {
    ProjectId::from_uuid(uuid::Uuid::from_u128(n))
}

/// Returns the repository `path` of `forge` on `host`.
fn repository(forge: Forge, host: &str, path: &str) -> ForgeRepository {
    ForgeRepository {
        forge,
        container: IssueContainer {
            id: format!("{host}/{path}").to_lowercase(),
            key: path.to_owned(),
            name: path.rsplit('/').next().unwrap_or(path).to_owned(),
        },
        viewer: None,
    }
}

/// Returns the repositories the scenes list: three on GitHub, one on GitLab and
/// a nested one on a self-managed GitLab.
fn all_repositories() -> Vec<ForgeRepository> {
    vec![
        repository(Forge::Github, "github.com", "acme/api"),
        repository(Forge::Github, "github.com", "acme/web"),
        repository(Forge::Github, "github.com", "northstar/docs-site"),
        repository(Forge::Gitlab, "gitlab.com", "platform/deploy/runner"),
        repository(
            Forge::Gitlab,
            "git.northstar.example",
            "platform/infrastructure/terraform-modules",
        ),
    ]
}

/// Returns issue `number` of `repository`, titled `title`, updated on day
/// `day`, held by `who` when given.
fn issue(
    repository: &ForgeRepository,
    number: u64,
    title: &str,
    day: u8,
    who: Option<&str>,
) -> ForgeIssueRow {
    let path = repository.container.key.clone();
    let host = repository
        .container
        .id
        .split('/')
        .next()
        .unwrap_or_default();
    let (key, url) = match repository.forge {
        Forge::Github => (
            TrackerKey::Github {
                repo: path.clone(),
                number,
            },
            format!("https://{host}/{path}/issues/{number}"),
        ),
        Forge::Gitlab => (
            TrackerKey::Gitlab {
                repo: path.clone(),
                iid: number,
            },
            format!("https://{host}/{path}/-/issues/{number}"),
        ),
    };
    let person = who.map(|name| Person {
        id: name.to_lowercase().replace(' ', "-"),
        name: name.to_owned(),
    });
    ForgeIssueRow {
        id: Some(format!("node-{path}-{number}")),
        issue: TrackerIssue {
            key,
            identifier: format!("#{number}"),
            title: title.to_owned(),
            url,
            container: Some(repository.container.clone()),
            project_name: None,
            priority: 0,
            state: IssueState::Open,
            state_name: String::new(),
            viewer: person.as_ref().map(|person| person.id.clone()),
            assignee: person,
            owner: None,
            account: None,
            takers: vec![project(1)],
            updated_at: format!("2026-03-{day:02}T09:00:00Z"),
        },
    }
}

/// Returns the rows of `repositories`, two of them `#42`.
fn rows(repositories: &[ForgeRepository]) -> Vec<ForgeIssueRow> {
    let titles = [
        (
            42,
            "Retry uploads after a dropped connection",
            Some("Mia Kern"),
        ),
        (
            42,
            "Keyboard focus is lost after closing the share dialog",
            None,
        ),
        (
            7,
            "Search misses pages with accented titles",
            Some("Jo Lind"),
        ),
        (128, "Cache the runner image between jobs", None),
        (
            19,
            "Terraform plan fails when two modules declare the same provider alias in one workspace",
            Some("Sam Ortiz"),
        ),
    ];
    repositories
        .iter()
        .zip(titles.into_iter().cycle())
        .enumerate()
        .map(|(at, (repository, (number, title, who)))| {
            let day = u8::try_from(20 - at).unwrap_or(1);
            issue(repository, number, title, day, who)
        })
        .collect()
}

/// Returns `model` with the list of `repositories`, `cut` among them capped, and
/// `sources` failed.
fn listed(
    mut model: IssuesModel,
    repositories: Vec<ForgeRepository>,
    cut: &[&str],
    sources: Vec<SourceFreshness>,
) -> IssuesModel {
    let list = ForgeIssueList {
        rows: rows(&repositories),
        repositories,
        sources,
        cut: cut
            .iter()
            .map(|id| ContainerId::from((*id).to_owned()))
            .collect(),
    };
    model.forges.admit(&[env()], env());
    if let Some(number) = model.forges.begin_read(env(), false) {
        model
            .forges
            .take_list(env(), number, Ok(ForgeListing::List { revision: 1, list }));
    }
    model
}

/// Returns a model with no Tracker account and nothing open.
fn accountless() -> IssuesModel {
    let mut model = fixture(false);
    if let Some(info) = model.info.as_mut() {
        info.linear.clear();
        info.kaneo.clear();
    }
    model.issues.clear();
    model.known_teams.clear();
    model.metadata.clear();
    model.narrowed.clear();
    model.open = None;
    model.detail = None;
    model
}

/// Returns the full issue of `row`, with two assignees, labels and a comment,
/// which the signed-in user may change as `may` says.
fn full(row: &ForgeIssueRow, may: ForgeIssueRights) -> ForgeIssueDetail {
    let people = |names: &[&str]| {
        names
            .iter()
            .map(|name| Person {
                id: name.to_lowercase().replace(' ', "-"),
                name: (*name).to_owned(),
            })
            .collect::<Vec<_>>()
    };
    ForgeIssueDetail {
        row: row.clone(),
        detail: IssueDetail {
            due_date: None,
            labels: ["bug", "uploads"]
                .into_iter()
                .map(|name| NamedChoice {
                    id: name.to_owned(),
                    name: name.to_owned(),
                })
                .collect(),
            issue: row.issue.clone(),
            state_id: String::new(),
            state_name: String::new(),
            description: Some(
                "## What happens\n\nAn upload that loses its connection starts again from the \
                 beginning.\n\n- Resume from the last acknowledged part\n- Say what was kept\n\n\
                 ![Upload trace after the drop]\
                 (https://github.com/user-attachments/assets/0f8fad5b-d9cb-469f-a165-70867728950e)"
                    .to_owned(),
            ),
            comments: vec![IssueComment {
                id: "comment-1".to_owned(),
                author: Some("Jo Lind".to_owned()),
                body: "Reproduced on a phone that switches from Wi-Fi to mobile data.".to_owned(),
                created_at: "2026-03-19T08:00:00Z".to_owned(),
            }],
            comments_incomplete: false,
            cycle: None,
            branch_name: None,
        },
        assignees: people(&["Mia Kern", "Jo Lind"]),
        assignable: people(&["Mia Kern", "Jo Lind", "Sam Ortiz", "Ada Vale"]),
        may,
    }
}

/// The picture in the open issue, which nobody could fetch.
const PICTURE: &str =
    "https://github.com/user-attachments/assets/0f8fad5b-d9cb-469f-a165-70867728950e";

/// Everything may be changed.
const MAY_ALL: ForgeIssueRights = ForgeIssueRights {
    text: true,
    state: true,
    assignees: true,
};

/// Returns a model of `repositories` with the first issue open, being edited
/// while `editing`, changeable as `may` says.
fn open_first(may: ForgeIssueRights, editing: bool) -> IssuesModel {
    let repositories = all_repositories();
    let first = rows(&repositories).remove(0);
    let mut held = listed(accountless(), repositories, &[], Vec::new());
    held.editing = editing;
    let answer = full(&first, may);
    held.take_forge_detail(env(), &answer);
    held.assets
        .insert(PICTURE.to_owned(), Err("unread".to_owned()));
    held
}

/// Draws the Issues view over `model`, its filters kept, in `chrome`, `window`
/// and `cx`.
fn view(model: IssuesModel, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let saved = model.saved();
    main_saved(model, saved, View::Issues, chrome, window, cx).0
}

/// Draws Linear, Kaneo, GitHub and GitLab issues together in `chrome`, `window`
/// and `cx`.
fn mixed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = super::mixed_fixture(None);
    model.narrowed.clear();
    let model = listed(model, all_repositories(), &[], Vec::new());
    view(model, chrome, window, cx)
}

/// Draws GitHub chosen with several repositories, in `chrome`, `window` and
/// `cx`.
fn repositories(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = listed(accountless(), all_repositories(), &[], Vec::new());
    model.set_origin(IssueOrigin::Forge(Forge::Github));
    view(model, chrome, window, cx)
}

/// Draws one GitHub repository alone, the shortest strip, in `chrome`, `window`
/// and `cx`.
fn one_repository(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut repositories = all_repositories();
    repositories.truncate(1);
    let model = listed(accountless(), repositories, &[], Vec::new());
    view(model, chrome, window, cx)
}

/// Draws an open GitHub issue, in `chrome`, `window` and `cx`.
fn detail_read(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(open_first(MAY_ALL, false), chrome, window, cx)
}

/// Draws the editor of a GitHub issue, in `chrome`, `window` and `cx`.
fn editor(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(open_first(MAY_ALL, true), chrome, window, cx)
}

/// Returns the model of the first issue's editor, everything changeable, once
/// `happened` has moved it on.
fn editing_after(happened: impl FnOnce(&mut IssuesModel)) -> IssuesModel {
    let mut model = open_first(MAY_ALL, true);
    happened(&mut model);
    model
}

/// Draws a draft blocked by a switch of sign-in, in `chrome`, `window` and
/// `cx`.
fn switched(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = editing_after(|model| {
        if let Some(open) = &mut model.forge_open {
            open.block = Some(Block::SignIn(None));
        }
    });
    view(model, chrome, window, cx)
}

/// Draws a draft blocked because another issue took its address, in `chrome`,
/// `window` and `cx`.
fn replaced(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = editing_after(IssuesModel::replace_forge_open);
    view(model, chrome, window, cx)
}

/// Draws the editor after somebody else changed both texts, in `chrome`,
/// `window` and `cx`. The fields fill from the issue as it was, on the first
/// frame, and the issue moves on after it.
fn conflict(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let before = open_first(MAY_ALL, true);
    let mut after = before.clone();
    if let Some(open) = &mut after.forge_open {
        open.outcome = Some(ForgeIssueOutcome::Conflict {
            changed: vec![ForgeIssueField::Title, ForgeIssueField::Description],
        });
    }
    if let Some(detail) = &mut after.detail {
        detail.issue.title = "Resume uploads after the connection drops".into();
        detail.description = Some(
            "## What happens\n\nAn upload that loses its connection starts again from the \
             beginning, on every network.\n\n- Resume from the last acknowledged part\n- Give up \
             after ten minutes offline\n- Say what was kept"
                .to_owned(),
        );
    }
    let (view, app) = main_with(before, View::Issues, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        window.defer(cx, move |_, cx| {
            app.update(cx, |app, cx| app.set_issues_fixture(after, cx));
        });
    });
    view
}

/// Draws an issue nobody here may change, in `chrome`, `window` and `cx`.
fn read_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(
        open_first(ForgeIssueRights::default(), false),
        chrome,
        window,
        cx,
    )
}

/// Draws an account that didn't load beside two repositories that didn't, in
/// `chrome`, `window` and `cx`.
fn partial_failure(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let failed = |repo: &str, failure| SourceFreshness {
        source: TrackerSource::Github {
            project: project(1),
            repo: Some(repo.to_owned()),
        },
        fetched_at: Some(1),
        refreshing: false,
        failure: Some(failure),
        failure_since: Some(1),
    };
    let model = listed(
        fixture(false),
        all_repositories(),
        &[],
        vec![
            failed("acme/api", SourceProblem::GhNotAuthenticated),
            failed("acme/web", SourceProblem::GhNotAuthenticated),
            failed("northstar/docs-site", SourceProblem::GhRateLimited),
        ],
    );
    view(model, chrome, window, cx)
}

/// Draws a list whose repositories have more issues than are listed, in
/// `chrome`, `window` and `cx`.
fn capped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = listed(
        accountless(),
        all_repositories(),
        &["github.com/acme/api", "gitlab.com/platform/deploy/runner"],
        Vec::new(),
    );
    view(model, chrome, window, cx)
}

/// Draws the view with no account and no repository, in `chrome`, `window` and
/// `cx`.
fn no_source(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    use gpui::AppContext as _;

    use crate::state::layout::Layout;
    use crate::ui::main_window::MainWindow;

    let app = cx.new(|_| crate::ui::snapshots::fixtures::empty());
    app.update(cx, |app, cx| {
        app.set_issues_fixture(accountless(), cx);
        app.show(View::Issues, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

/// Draws the editor of an issue whose Machine dropped, its draft kept, in
/// `chrome`, `window` and `cx`.
fn disconnected(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(
        editing_after(|model| model.lose_forge_env(env())),
        chrome,
        window,
        cx,
    )
}
