//! The states of a GitHub or GitLab issue that last a moment, and the Issues
//! view over long names: paths, titles, people and labels.

use super::{
    AnyView, App, Chrome, ContainerId, Forge, ForgeIssueField, ForgeIssueList, ForgeIssueOutcome,
    ForgeListing, ForgeRepository, IssueContainerPick, IssuesModel, MAY_ALL, NamedChoice, Person,
    Window, accountless, all_repositories, editing_after, env, listed, open_first, repository,
    view,
};

/// Draws the view while the first list is on its way, in `chrome`, `window` and
/// `cx`.
pub(super) fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = accountless();
    model.forges.admit(&[env()], env());
    let _number = model.forges.begin_read(env(), false);
    view(model, chrome, window, cx)
}

/// Draws the editor while its text is on its way, in `chrome`, `window` and
/// `cx`.
pub(super) fn saving(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = editing_after(|model| model.begin_forge_write(1));
    view(model, chrome, window, cx)
}

/// Draws the editor after GitHub left a change of assignees out, in `chrome`,
/// `window` and `cx`.
pub(super) fn dropped(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = editing_after(|model| {
        if let Some(open) = &mut model.forge_open {
            open.outcome = Some(ForgeIssueOutcome::Partly {
                dropped: vec![ForgeIssueField::Assignee],
            });
        }
    });
    view(model, chrome, window, cx)
}

/// Draws every source with the repository of the longest path picked, in
/// `chrome`, `window` and `cx`.
pub(super) fn picked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = super::super::mixed_fixture(None);
    model.narrowed.clear();
    let mut model = listed(model, all_repositories(), &[], Vec::new());
    let id = "git.northstar.example/platform/infrastructure/terraform-modules";
    model.set_container(Some(IssueContainerPick::Repository(ContainerId::from(
        id.to_owned(),
    ))));
    view(model, chrome, window, cx)
}

/// Returns ten repositories, long paths and short.
fn ten_repositories() -> Vec<ForgeRepository> {
    let github = [
        "acme/billing-reconciliation-service",
        "acme/mobile",
        "northstar/design-tokens",
        "northstar/customer-notification-templates",
        "northstar/website",
    ]
    .map(|path| repository(Forge::Github, "github.com", path));
    all_repositories().into_iter().chain(github).collect()
}

/// Draws the issues of ten repositories, in `chrome`, `window` and `cx`.
pub(super) fn long_list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let model = listed(accountless(), ten_repositories(), &[], Vec::new());
    view(model, chrome, window, cx)
}

/// Draws a list of 3,000 forge rows, for what a frame of it costs, in
/// `chrome`, `window` and `cx`.
pub(super) fn large_list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let held = super::rows(&ten_repositories());
    let list = ForgeIssueList {
        rows: held
            .iter()
            .cycle()
            .zip(0..3_000)
            .map(|(row, number)| {
                let mut row = row.clone();
                row.id = Some(format!("large-{number}"));
                row.issue.url = format!("{}0{number}", row.issue.url);
                row
            })
            .collect(),
        repositories: ten_repositories(),
        ..ForgeIssueList::default()
    };
    let mut model = accountless();
    model.forges.admit(&[env()], env());
    if let Some(number) = model.forges.begin_read(env(), false) {
        model
            .forges
            .take_list(env(), number, Ok(ForgeListing::List { revision: 1, list }));
    }
    view(model, chrome, window, cx)
}

/// Returns the model of an issue with a long title, five people of long names
/// and thirty labels, being edited while `editing`.
fn long_issue(editing: bool) -> IssuesModel {
    let mut model = open_first(MAY_ALL, editing);
    if let Some(open) = &mut model.forge_open {
        open.assignees = [
            "Maximiliane Kernstorfer-Lindqvist",
            "Alexandros Papadimitropoulos",
            "Jo Lind",
            "Wilhelmina Featherstonehaugh",
            "Bartholomew Okonkwo-Sandoval",
        ]
        .into_iter()
        .map(|name| Person {
            id: name.to_lowercase(),
            name: name.to_owned(),
        })
        .collect();
    }
    if let Some(detail) = &mut model.detail {
        detail.issue.title = "Uploads that lose their connection on a train between two cells \
                              start again from the beginning and lose what was already sent"
            .into();
        if let Some(repository) = &mut detail.issue.container {
            repository.key = "platform-engineering/infrastructure-terraform-modules".into();
        }
        detail.labels = (1..=30)
            .map(|n| {
                let area = ["area/uploads", "priority/high", "needs reproduction"][n % 3];
                NamedChoice {
                    id: format!("label-{n}"),
                    name: format!("{area} {n}"),
                }
            })
            .collect();
    }
    model
}

/// Draws the long issue as it reads, in `chrome`, `window` and `cx`.
pub(super) fn long_detail(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(long_issue(false), chrome, window, cx)
}

/// Draws the long issue's editor, in `chrome`, `window` and `cx`.
pub(super) fn long_editor(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    view(long_issue(true), chrome, window, cx)
}
