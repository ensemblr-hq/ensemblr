//! Open repository's scenes (phase 28): one dialog for every forge, so each
//! scene is a different mix of signed-in forges, and the same dialog.

use std::path::PathBuf;

use ensemblr_client::settings::{CloneLine, ForgeRepoInfo, ForgeVisibility};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::{Chromes, GITLAB_HOSTS, Scene, window_with_targets};
use crate::ui::projects::{self, OpenProjectDialog, Source};

/// The scenes, each at every size, both chromes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("projects-open-hosts", hosts),
        scene("projects-open-typed-gitlab", typed_gitlab),
        scene("projects-open-typed-github", typed_github),
        scene("projects-open-github-only", github_only),
        scene("projects-open-gitlab-only", gitlab_only),
        scene("projects-open-signed-out", signed_out),
        scene("projects-open-cloning", cloning),
        scene("projects-open-offline", offline),
        scene("projects-open-problem", problem),
        scene("projects-open-empty", empty),
    ]
}

/// Where the scenes clone to.
const LOCATION: &str = "/home/you/code";

/// Every forge the scenes can be signed in to: GitHub, then the GitLab hosts.
fn everything() -> Vec<Source> {
    std::iter::once(Source::github())
        .chain(GITLAB_HOSTS.iter().map(|host| Source::gitlab(host)))
        .collect()
}

/// A repository as a forge lists it.
fn repository(path: &str, description: Option<&str>, visibility: ForgeVisibility) -> ForgeRepoInfo {
    ForgeRepoInfo {
        path: path.to_owned(),
        description: description.map(str::to_owned),
        visibility,
        updated_at: None,
    }
}

/// GitHub's repositories: the user's own and an organization's.
fn github_repositories() -> Vec<ForgeRepoInfo> {
    vec![
        repository("you/dotfiles", None, ForgeVisibility::Public),
        repository(
            "ensemblr-hq/ensemblr",
            Some("The desktop app for running coding agents side by side"),
            ForgeVisibility::Private,
        ),
        repository("ensemblr-hq/website", None, ForgeVisibility::Private),
        repository(
            "ensemblr-hq/infra",
            Some("Terraform for the production cluster"),
            ForgeVisibility::Private,
        ),
    ]
}

/// A long GitHub list, some private, some without a description, to scroll.
fn many_github_repositories() -> Vec<ForgeRepoInfo> {
    let names = [
        "ensemblr",
        "concierge",
        "website",
        "infra",
        "mobile-app",
        "design-system",
        "docs",
        "billing-service",
        "data-pipeline",
        "playground",
        "dotfiles",
        "nixfiles",
    ];
    let describe = [
        Some("The desktop app for running coding agents side by side"),
        Some("Claude for work outside code repositories"),
        None,
        Some("Terraform for the production cluster"),
        Some("iOS and Android client"),
        None,
    ];
    (0..120_usize)
        .map(|n| {
            let owner = ["you", "ensemblr-hq", "ledgerline"][n % 3];
            let suffix = if n < names.len() {
                String::new()
            } else {
                format!("-{}", n / names.len())
            };
            repository(
                &format!("{owner}/{}{suffix}", names[n % names.len()]),
                describe[n % describe.len()],
                if n % 4 == 1 {
                    ForgeVisibility::Public
                } else {
                    ForgeVisibility::Private
                },
            )
        })
        .collect()
}

/// A GitLab host's projects: nested groups, a private and an internal one.
fn gitlab_projects() -> Vec<ForgeRepoInfo> {
    vec![
        repository(
            "acme/platform/api",
            Some("The public API"),
            ForgeVisibility::Private,
        ),
        repository(
            "acme/platform/tools/deploy",
            None,
            ForgeVisibility::Internal,
        ),
        repository(
            "sam/dotfiles",
            Some("Shell and editor settings"),
            ForgeVisibility::Public,
        ),
    ]
}

/// A self-managed GitLab's projects.
fn self_managed_projects() -> Vec<ForgeRepoInfo> {
    vec![
        repository(
            "team/app",
            Some("The internal admin app"),
            ForgeVisibility::Internal,
        ),
        repository("team/runbooks", None, ForgeVisibility::Private),
    ]
}

/// The dialog open, signed in to `found`, each host's repositories in, the
/// Location chosen and `build` run on it, in front of the main window.
fn with(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    found: Vec<Source>,
    build: impl FnOnce(&mut OpenProjectDialog, &mut Window, &mut gpui::Context<'_, OpenProjectDialog>)
    + 'static,
) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        let dialog = projects::show_open_project(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(found.clone(), cx);
            for source in &found {
                dialog.receive(source, listed_by(source), cx);
            }
            dialog.set_location(PathBuf::from(LOCATION), cx);
            build(dialog, window, cx);
        });
    });
    main.into()
}

/// What `source` lists in the scenes.
fn listed_by(source: &Source) -> Vec<ForgeRepoInfo> {
    match (source.forge, source.host.as_str()) {
        (ensemblr_core::forge::Forge::Github, _) => github_repositories(),
        (_, "gitlab.com") => gitlab_projects(),
        _ => self_managed_projects(),
    }
}

/// GitHub and two GitLab hosts, the rows grouped by host, nothing typed: two
/// repositories of each of the first two hosts and one of the third show
/// together.
fn hosts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, everything(), |dialog, _, cx| {
        let first_two = |mut listed: Vec<ForgeRepoInfo>| {
            listed.truncate(2);
            listed
        };
        for source in everything() {
            let listed = match source.host.as_str() {
                "github.com" => first_two(github_repositories()),
                "gitlab.com" => first_two(gitlab_projects()),
                _ => self_managed_projects().into_iter().take(1).collect(),
            };
            dialog.receive(&source, listed, cx);
        }
    })
}

/// A nested GitLab group typed: its row first, GitLab's mark on it.
fn typed_gitlab(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, everything(), |dialog, window, cx| {
        dialog.type_text("acme/platform/tools/lint", window, cx);
    })
}

/// `owner/name` typed with GitHub signed in: its row first, GitHub's mark.
fn typed_github(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, everything(), |dialog, window, cx| {
        dialog.type_text("ensemblr-hq/ensemblr-cli", window, cx);
    })
}

/// Only `gh` signed in, 120 repositories to scroll.
fn github_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        chrome,
        window,
        cx,
        vec![Source::github()],
        |dialog, _, cx| {
            dialog.receive(&Source::github(), many_github_repositories(), cx);
        },
    )
}

/// Only `glab` signed in, to gitlab.com.
fn gitlab_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        chrome,
        window,
        cx,
        vec![Source::gitlab("gitlab.com")],
        |_, _, _| {},
    )
}

/// Signed in to no forge: one calm line, and an address still works.
fn signed_out(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, Vec::new(), |_, _, _| {})
}

/// Signed in, and nothing to list.
fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        chrome,
        window,
        cx,
        vec![Source::github()],
        |dialog, _, cx| {
            dialog.receive(&Source::github(), Vec::new(), cx);
        },
    )
}

/// A GitHub repository cloning: the command, then git's progress, whose 12%
/// the 45% replaced.
fn cloning(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, everything(), |dialog, _, cx| {
        dialog.show_cloning(2, github_log(), cx);
    })
}

/// A GitLab clone that failed: its last log line in red.
fn problem(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(chrome, window, cx, everything(), |dialog, _, cx| {
        dialog.show_cloning(4, gitlab_log(), cx);
    })
}

/// No daemon to ask: the list says so instead of loading for ever.
fn offline(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (app, main) = window_with_targets(chrome, window, cx);
    window.defer(cx, move |window, cx| {
        projects::show_open_project(&app, window, cx);
    });
    main.into()
}

/// A line of a clone's log as the daemon sends it.
fn line(text: &str, open: bool, problem: bool) -> CloneLine {
    CloneLine {
        text: text.to_owned(),
        open,
        problem,
    }
}

/// A GitHub clone's log so far.
fn github_log() -> Vec<CloneLine> {
    vec![
        line(
            "gh repo clone ensemblr-hq/website /home/you/code/website -- --progress",
            false,
            false,
        ),
        line("Cloning into '/home/you/code/website'...", false, false),
        line("remote: Enumerating objects: 4211, done.", false, false),
        line(
            "remote: Counting objects: 100% (4211/4211), done.",
            false,
            false,
        ),
        line("Receiving objects:  12% (506/4211)", true, false),
        line(
            "Receiving objects:  45% (1895/4211), 12.40 MiB | 8.10 MiB/s",
            true,
            false,
        ),
    ]
}

/// A GitLab clone's log, ending in a failure.
fn gitlab_log() -> Vec<CloneLine> {
    vec![
        line(
            "glab repo clone acme/platform/api /home/you/code/api",
            false,
            false,
        ),
        line("Cloning into '/home/you/code/api'...", false, false),
        line(
            "glab can't reach gitlab.com. Check the connection.",
            false,
            true,
        ),
    ]
}
