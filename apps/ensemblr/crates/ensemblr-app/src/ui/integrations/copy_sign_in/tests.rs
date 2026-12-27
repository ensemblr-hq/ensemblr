//! The Copy sign-in dialog's row names, marks and account selection.
use gpui::TestAppContext;

use super::*;

#[test]
fn each_sign_in_is_named_and_explained_by_what_it_is() {
    let infisical = What::Infisical {
        account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(
            1,
        )),
        label: "Acme".to_owned(),
    };
    assert_eq!(SignInView::what_name(&What::Gh), "GitHub");
    assert_eq!(SignInView::what_name(&infisical), "Infisical: Acme");
    assert!(SignInView::notes_of(&What::Linear)[0].contains("Tokens are never copied"));
    assert!(SignInView::notes_of(&What::Gh)[0].contains("never saved"));
}

#[test]
fn gitlab_is_named_by_its_host_and_carries_two_notes_more_than_a_token_note() {
    let gitlab = What::Glab {
        host: "git.acme.dev".to_owned(),
    };
    assert_eq!(SignInView::what_name(&gitlab), "GitLab (git.acme.dev)");
    let notes = SignInView::notes_of(&gitlab);
    assert_eq!(notes.len(), 3);
    assert!(notes[1].contains("expires within hours"));
    assert!(notes[2].contains("GITLAB_TOKEN"));
}

/// A forge row reads the forge's name, whatever account its CLI holds, with a
/// self-managed host beside it; takes and returns nothing.
#[test]
fn a_forge_row_is_named_by_its_forge_and_a_self_managed_host() {
    let gitlab = What::Glab {
        host: DEFAULT_GITLAB_HOST.to_owned(),
    };
    let row = |what: &What, typed| {
        let row = row_of(what, typed);
        (row.name, row.host.map(|(_, host)| host), row.beside)
    };
    let named = |name: &str, host: &str, beside: Option<&str>| {
        (
            name.to_owned(),
            Some(host.to_owned()),
            beside.map(str::to_owned),
        )
    };
    assert_eq!(row(&What::Gh, ""), named("GitHub", "github.com", None));
    assert_eq!(row(&gitlab, ""), named("GitLab", "gitlab.com", None));
    assert_eq!(
        row(&gitlab, "https://git.acme.dev/"),
        named("GitLab", "git.acme.dev", Some("git.acme.dev"))
    );
}

/// An Infisical row reads its identity's label, its mark saying the brand, and
/// a screen reader still hears it; takes and returns nothing.
#[test]
fn an_infisical_row_is_named_by_its_identity() {
    let infisical = What::Infisical {
        account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(
            1,
        )),
        label: "Acme".to_owned(),
    };
    let row = row_of(&infisical, "");
    assert_eq!(row.name, "Acme");
    assert!(row.host.is_none() && row.beside.is_none());
    assert_eq!(SignInView::spoken(&infisical, &row), "Infisical: Acme");
}

/// Every row draws its provider's mark beside its name; `cx` is the test
/// app.
#[gpui::test]
fn every_row_draws_its_mark(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let app = cx.new(|_| AppState::offline());
    let from = app.read_with(cx, |app, _| app.environment_choices().remove(0));
    let mut shown = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let route = Route::new(app.clone(), from, Vec::new());
        let view = cx.new(|cx| SignInView::new(route, window, cx));
        shown = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    let kaneo = What::Kaneo {
        account: ensemblr_core::integrations::KaneoAccountId::default(),
        label: "Northstar".to_owned(),
        expires_at: None,
    };
    let gitlab = What::Glab {
        host: DEFAULT_GITLAB_HOST.to_owned(),
    };
    let infisical = What::Infisical {
        account: ensemblr_core::integrations::InfisicalAccountId::from_uuid(uuid::Uuid::from_u128(
            1,
        )),
        label: "Acme".to_owned(),
    };
    if let Some(view) = &shown {
        view.update(cx, |view, cx| {
            let what = vec![What::Gh, gitlab, What::Linear, kaneo, infisical];
            view.fixture(what, 0, false, cx);
        });
    }
    cx.run_until_parked();
    for mark in [
        "copy-sign-in-mark-0",
        "copy-sign-in-mark-1",
        "copy-sign-in-mark-2",
        "copy-sign-in-mark-3",
        "copy-sign-in-mark-4",
    ] {
        let size = cx.debug_bounds(mark).map(|bounds| bounds.size.width);
        assert!(size.is_some_and(|width| width > gpui::px(0.)), "{mark}");
    }
}

/// A vanished preferred account cannot select another credential; returns nothing.
#[test]
fn kaneo_copy_missing_account_has_no_fallback() {
    let preferred = What::Kaneo {
        account: ensemblr_core::integrations::KaneoAccountId::default(),
        label: "Alex".into(),
        expires_at: Some(1_801_000_000_000),
    };
    assert_eq!(
        select_sign_ins(vec![What::Gh, What::Linear], Some(&preferred)),
        vec![]
    );
}

/// Selection compares stable account ids and retains current expiry; returns nothing.
#[test]
fn kaneo_copy_uses_current_identity_and_expiry() {
    let preferred = What::Kaneo {
        account: ensemblr_core::integrations::KaneoAccountId::default(),
        label: "Old name".into(),
        expires_at: None,
    };
    let current = What::Kaneo {
        account: ensemblr_core::integrations::KaneoAccountId::default(),
        label: "Alex".into(),
        expires_at: Some(1_801_000_000_000),
    };
    assert_eq!(
        select_sign_ins(vec![What::Gh, current.clone()], Some(&preferred)),
        vec![current]
    );
}

#[test]
fn a_fleet_member_isnt_offered_linear_kaneo_or_infisical_and_an_ssh_target_is() {
    use ensemblr_client::{FleetMember, FleetView, ListenSetting};
    use ensemblr_core::EnvironmentId;
    use ensemblr_core::fleet::{FleetList, MachineKey};

    use crate::state::environments::copy::{offered, same_fleet};

    let member = |n: u8| FleetMember {
        key: MachineKey([n; 32]),
        environment: EnvironmentId::from_uuid(uuid::Uuid::from_u128(u128::from(n))),
        name: format!("machine-{n}"),
        added_by: MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 1,
    };
    let (here, there) = (member(1), member(2));
    let view = FleetView {
        me: Some(here.clone()),
        list: FleetList {
            members: [here.clone(), there.clone()]
                .into_iter()
                .map(|member| (member.key, member))
                .collect(),
            removed: std::collections::BTreeMap::new(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };
    let held = [What::Gh, What::Linear];
    let to = |target| offered(&held, same_fleet(Some(&view), here.environment, target));
    assert_eq!(to(there.environment), vec![What::Gh]);
    assert_eq!(to(EnvironmentId::from_uuid(uuid::Uuid::from_u128(9))), held);
}

/// Copying a Kaneo account skips the targets in the source's Fleet, which
/// would offer no sign-in; `cx` is the test app.
#[gpui::test]
fn copying_a_kaneo_account_starts_on_a_target_outside_the_fleet(cx: &mut TestAppContext) {
    use ensemblr_client::{FleetMember, FleetView, ListenSetting};
    use ensemblr_core::EnvironmentId;
    use ensemblr_core::fleet::{FleetList, MachineKey};

    use crate::model::workspaces::Everything;

    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
    });
    let env = |n: u128| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let member = |n: u8| FleetMember {
        key: MachineKey([n; 32]),
        environment: env(u128::from(n)),
        name: format!("machine-{n}"),
        added_by: MachineKey([1; 32]),
        revision: 1,
        addresses: Vec::new(),
        hostnames: Vec::new(),
        port: 1,
    };
    let view = FleetView {
        me: Some(member(1)),
        list: FleetList {
            members: [member(1), member(2)]
                .into_iter()
                .map(|member| (member.key, member))
                .collect(),
            removed: std::collections::BTreeMap::new(),
            ..FleetList::default()
        },
        listening: Vec::new(),
        setting: ListenSetting::default(),
        listen_problem: None,
    };
    let app = cx.new(|_| {
        AppState::offline()
            .with_own_environment(env(1))
            .with_ready_environment(env(2), "Peer", Everything::default())
            .with_ready_environment(env(3), "Server", Everything::default())
            .with_fleet(view)
    });
    let route = cx.read(|cx| {
        let shown = app.read(cx);
        let from = shown
            .environment_choices()
            .into_iter()
            .find(|choice| choice.id == env(1))
            .expect("this computer is listed");
        Route::new(app.clone(), from, shown.copy_targets(env(1)))
    });
    assert_eq!(route.selected, Some(env(2)));
    let (view, cx) = cx.add_window_view(|window, cx| SignInView::new(route, window, cx));

    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            let account =
                ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(1));
            view.prefer_kaneo(account, "Kaneo".to_owned(), None, cx);
        });
    });

    cx.update(|_, cx| {
        let route = &view.read(cx).route;
        assert_eq!(route.selected, Some(env(3)));
        assert_eq!(route.targets.len(), 1);
    });
}
