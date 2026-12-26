//! Open repository's behaviours: the rows' order, what a typed address
//! clones, one click and a double click, and closing mid-clone.

use gpui::{AppContext as _, TestAppContext};
use gpui_component::WindowExt as _;

use super::{Entry, ForgeRepoInfo, ForgeVisibility, OpenProjectDialog, Operand, Source};
use crate::state::app::AppState;

fn project(path: &str) -> ForgeRepoInfo {
    ForgeRepoInfo {
        path: path.to_owned(),
        description: None,
        visibility: ForgeVisibility::Private,
        updated_at: None,
    }
}

fn listed(dialog: &OpenProjectDialog) -> Vec<(String, String)> {
    dialog
        .shown
        .iter()
        .filter_map(|entry| match entry {
            Entry::Listed { source, repository } => {
                Some((source.host.clone(), repository.path.clone()))
            }
            Entry::Address => None,
        })
        .collect()
}

fn open(
    cx: &mut TestAppContext,
    found: Vec<Source>,
) -> (gpui::VisualTestContext, gpui::Entity<OpenProjectDialog>) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let mut window = window.clone();
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let dialog = window.update(|window, cx| {
        let dialog = super::super::show_open_project(&app, window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.as_online(found, cx);
            dialog.receive(
                &Source::github(),
                vec![project("octocat/hello"), project("octocat/spoon")],
                cx,
            );
            dialog.receive(
                &Source::gitlab("gitlab.com"),
                vec![project("acme/platform/api"), project("sam/dotfiles")],
                cx,
            );
        });
        dialog
    });
    window.run_until_parked();
    (window, dialog)
}

fn both(cx: &mut TestAppContext) -> (gpui::VisualTestContext, gpui::Entity<OpenProjectDialog>) {
    open(
        cx,
        vec![
            Source::github(),
            Source::gitlab("gitlab.com"),
            Source::gitlab("git.corp.example"),
        ],
    )
}

#[gpui::test]
fn the_rows_are_grouped_by_host_github_first(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|_, cx| {
        let hosts: Vec<String> = listed(dialog.read(cx))
            .into_iter()
            .map(|(host, _)| host)
            .collect();
        assert_eq!(
            hosts,
            ["github.com", "github.com", "gitlab.com", "gitlab.com"]
        );
        assert_eq!(
            dialog.read(cx).target(0),
            Some(Operand::Hosted {
                host: "github.com".to_owned(),
                path: "octocat/hello".to_owned()
            }),
            "a GitHub row clones by its owner/name"
        );
        assert_eq!(
            dialog.read(cx).target(2),
            Some(Operand::Hosted {
                host: "gitlab.com".to_owned(),
                path: "acme/platform/api".to_owned()
            })
        );
    });
}

#[gpui::test]
fn one_host_failing_keeps_the_rows_of_the_others(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.fail(&Source::gitlab("git.corp.example"), "no".to_owned(), cx);
        });
        assert_eq!(listed(dialog.read(cx)).len(), 4);
    });
}

#[gpui::test]
fn a_nested_group_path_offers_a_typed_row_first(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("acme/platform/tools/lint", window, cx);
        });
    });
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert!(matches!(dialog.shown.first(), Some(Entry::Address)));
        assert_eq!(
            dialog.target(0),
            Some(Operand::Hosted {
                host: "gitlab.com".to_owned(),
                path: "acme/platform/tools/lint".to_owned()
            }),
            "the first signed-in GitLab host takes a bare group path"
        );
    });
}

#[gpui::test]
fn a_self_managed_url_clones_from_its_own_host(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("https://git.corp.example/team/app.git", window, cx);
        });
    });
    window.update(|_, cx| {
        assert_eq!(
            dialog.read(cx).target(0),
            Some(Operand::Typed(
                "https://git.corp.example/team/app.git".to_owned()
            ))
        );
    });
}

#[gpui::test]
fn bad_input_offers_no_typed_row_and_a_listed_project_stays_the_only_row(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.type_text("has space/x", window, cx));
    });
    window.update(|_, cx| assert!(dialog.read(cx).shown.is_empty()));
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("acme/platform/api", window, cx);
        });
    });
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert_eq!(
            listed(dialog),
            [("gitlab.com".to_owned(), "acme/platform/api".to_owned())]
        );
        assert_eq!(dialog.shown.len(), 1);
        assert_eq!(
            dialog.target(0),
            Some(Operand::Hosted {
                host: "gitlab.com".to_owned(),
                path: "acme/platform/api".to_owned()
            })
        );
    });
}

#[gpui::test]
fn a_typed_owner_and_name_clones_bare_when_github_is_signed_in(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("octocat/new-thing", window, cx);
        });
    });
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert!(matches!(dialog.shown.first(), Some(Entry::Address)));
        assert_eq!(
            dialog.target(0),
            Some(Operand::Hosted {
                host: "github.com".to_owned(),
                path: "octocat/new-thing".to_owned()
            })
        );
    });
}

#[gpui::test]
fn an_owner_and_name_goes_to_gitlab_when_only_gitlab_is_signed_in(cx: &mut TestAppContext) {
    let (mut window, dialog) = open(cx, vec![Source::gitlab("gitlab.com")]);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.type_text("sam/tool", window, cx));
    });
    window.update(|_, cx| {
        assert_eq!(
            dialog.read(cx).target(0),
            Some(Operand::Hosted {
                host: "gitlab.com".to_owned(),
                path: "sam/tool".to_owned()
            })
        );
    });
}

#[gpui::test]
fn one_click_selects_a_repository_and_a_double_click_clones_it(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.pick(1, 1, window, cx));
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|_, cx| assert_eq!(dialog.read(cx).selected, 1));
    assert!(
        window.debug_bounds("dialog-reason").is_none(),
        "nothing was tried"
    );
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.pick(1, 2, window, cx)));
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        window.debug_bounds("dialog-reason").is_some(),
        "offline, the double click tries and says why it can't"
    );
}

#[gpui::test]
fn closing_mid_clone_says_the_clone_goes_on(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.show_cloning(0, Vec::new(), window, cx);
        });
    });
    window.run_until_parked();
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    window.update(|window, cx| {
        assert!(!window.has_active_dialog(cx));
        assert_eq!(window.notifications(cx).len(), 1);
    });
}

#[gpui::test]
fn a_pasted_address_stays_selectable_when_its_repository_is_listed(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    for (pasted, sent) in [
        (
            "https://github.com/octocat/hello",
            "https://github.com/octocat/hello",
        ),
        (
            "git@github.com:octocat/hello.git",
            "git@github.com:octocat/hello.git",
        ),
        ("github.com/octocat/hello", "github.com/octocat/hello"),
    ] {
        window.update(|window, cx| {
            dialog.update(cx, |dialog, cx| dialog.type_text(pasted, window, cx));
        });
        window.update(|_, cx| {
            let dialog = dialog.read(cx);
            assert!(
                matches!(dialog.shown.first(), Some(Entry::Address)),
                "{pasted} offers its own row"
            );
            assert_eq!(dialog.target(0), Some(Operand::Typed(sent.to_owned())));
        });
    }
}

#[gpui::test]
fn a_late_listing_keeps_the_pasted_address(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    let pasted = "https://git.corp.example/team/app";
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.type_text(pasted, window, cx));
    });
    window.update(|_, cx| {
        assert_eq!(
            dialog.read(cx).target(0),
            Some(Operand::Typed(pasted.to_owned()))
        );
    });
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.receive(
                &Source::gitlab("git.corp.example"),
                vec![project("team/app")],
                cx,
            );
        });
    });
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        assert!(matches!(dialog.shown.first(), Some(Entry::Address)));
        assert_eq!(dialog.target(0), Some(Operand::Typed(pasted.to_owned())));
    });
}

#[gpui::test]
fn the_sign_ins_of_the_environment_picked_replace_the_hosts_listed(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    let env = window.update(|_, cx| dialog.read(cx).env);
    let stale = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(9));
    let hosts = |window: &mut gpui::VisualTestContext| {
        window.update(|_, cx| {
            dialog
                .read(cx)
                .listings
                .iter()
                .map(|listing| (listing.source.forge, listing.source.host.clone()))
                .collect::<Vec<_>>()
        })
    };
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            let report = super::super::signed_in::glab_report(&["elsewhere.example"]);
            dialog.discovered(stale, Ok(report), cx);
        });
    });
    assert_eq!(
        hosts(&mut window).len(),
        3,
        "a stale answer changes nothing"
    );
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            let report = super::super::signed_in::glab_report(&["git.corp.example"]);
            dialog.discovered(env, Ok(report), cx);
        });
    });
    assert_eq!(
        hosts(&mut window),
        [(
            ensemblr_core::forge::Forge::Gitlab,
            "git.corp.example".to_owned()
        )],
        "an Environment with only glab lists only its GitLab host"
    );
}

#[gpui::test]
fn an_unsettled_report_keeps_open_loading_not_signed_out(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    let env = window.update(|_, cx| dialog.read(cx).env);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.discovered(
                env,
                Ok(super::super::signed_in::pending_glab_report(&[])),
                cx,
            );
        });
    });
    assert!(
        window.update(|_, cx| dialog.read(cx).discovering),
        "the dialog keeps loading until the checks settle"
    );
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.discovered(env, Ok(super::super::signed_in::glab_report(&[])), cx);
        });
    });
    assert!(!window.update(|_, cx| dialog.read(cx).discovering));
}

/// Returns the operand of the row selected in `dialog`, read through
/// `window`.
fn selected(
    window: &mut gpui::VisualTestContext,
    dialog: &gpui::Entity<OpenProjectDialog>,
) -> Option<Operand> {
    window.update(|_, cx| {
        let dialog = dialog.read(cx);
        dialog.target(dialog.selected)
    })
}

#[gpui::test]
fn a_later_answer_keeps_the_repository_picked(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| dialog.pick(1, 1, window, cx));
    });
    let chosen = selected(&mut window, &dialog);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.fail(&Source::gitlab("git.corp.example"), "no".to_owned(), cx);
        });
    });
    assert_eq!(selected(&mut window, &dialog), chosen);
}

#[gpui::test]
fn a_picked_address_becomes_the_listed_repository_that_covers_it(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("team/app", window, cx);
            dialog.pick(0, 1, window, cx);
            dialog.receive(
                &Source::github(),
                vec![project("team/app-tools"), project("team/app")],
                cx,
            );
        });
    });
    assert_eq!(
        window.update(|_, cx| dialog.read(cx).target(dialog.read(cx).selected)),
        Some(Operand::Hosted {
            host: "github.com".to_owned(),
            path: "team/app".to_owned()
        })
    );
}

#[gpui::test]
fn a_setup_feed_failing_with_no_host_is_said(cx: &mut TestAppContext) {
    let (mut window, dialog) = both(cx);
    let env = window.update(|_, cx| dialog.read(cx).env);
    window.update(|_, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.listings.clear();
            dialog.discovered(env, Err(ensemblr_client::ClientError::Disconnected), cx);
        });
    });
    assert!(window.update(|_, cx| dialog.read(cx).failed.is_some()));
}

#[gpui::test]
fn a_switched_environment_never_gets_the_old_hosts(cx: &mut TestAppContext) {
    let (mut window, dialog) = open(cx, vec![Source::gitlab("git.corp.example")]);
    let other = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(9));
    window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.type_text("team/app", window, cx);
            dialog.switch_env(other, cx);
            dialog.discovered(
                other,
                Ok(super::super::signed_in::pending_glab_report(&[])),
                cx,
            );
        });
    });
    assert_eq!(selected(&mut window, &dialog), None);
}
