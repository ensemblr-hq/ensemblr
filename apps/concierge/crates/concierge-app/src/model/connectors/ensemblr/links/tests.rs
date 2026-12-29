use concierge_client::{EnsemblrProjectInfo, EnsemblrState};

use super::{LinkRow, SUGGESTED, link_rows, more_line, suggestions, toggled, unavailable_line};
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn info(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

fn row(id: &str, name: &str, checked: bool) -> LinkRow {
    LinkRow {
        project: info(id, name),
        inherited: false,
        own: checked,
        missing: false,
    }
}

#[test]
fn the_rows_list_the_links_first_then_the_rest_of_this_machines_projects() {
    let own = [info("api", "API")];
    let listed = [info("web", "Website"), info("api", "API")];

    let rows = link_rows(&[], &own, Some(&listed));

    assert_eq!(
        rows,
        [row("api", "API", true), row("web", "Website", false)]
    );
}

#[test]
fn a_link_this_machine_lacks_stays_checked_and_says_so() {
    let own = [info("old", "Old site")];

    let rows = link_rows(&[], &own, Some(&[info("web", "Website")]));

    assert_eq!(
        rows,
        [
            LinkRow {
                missing: true,
                ..row("old", "Old site", true)
            },
            row("web", "Website", false),
        ]
    );
}

#[test]
fn without_this_machines_list_only_the_links_show_and_none_is_called_missing() {
    let own = [info("api", "API")];

    assert_eq!(link_rows(&[], &own, None), [row("api", "API", true)]);
}

#[test]
fn a_tasks_rows_lead_with_its_projects_links_checked_and_inherited() {
    let project = [info("web", "Website")];
    // The Task links the Project's one again, and one of its own.
    let own = [info("web", "Website"), info("api", "API")];
    let listed = [
        info("api", "API"),
        info("web", "Website"),
        info("docs", "Docs"),
    ];

    let rows = link_rows(&project, &own, Some(&listed));

    assert_eq!(
        rows,
        [
            LinkRow {
                inherited: true,
                ..row("web", "Website", true)
            },
            row("api", "API", true),
            row("docs", "Docs", false),
        ]
    );
}

#[test]
fn a_link_shows_the_name_ensemblr_has_now() {
    let own = [info("web", "Site")];

    let rows = link_rows(&[], &own, Some(&[info("web", "Website")]));

    assert_eq!(rows, [row("web", "Website", true)]);
}

/// Verifies checking a project adds it last and unchecking removes it.
#[test]
fn checking_a_project_adds_it_last_and_unchecking_removes_it() {
    let own = vec![info("web", "Website")];

    let added = toggled(&own, &info("api", "API"), true, None);
    assert_eq!(added, [info("web", "Website"), info("api", "API")]);

    let removed = toggled(&added, &info("web", "Website"), false, None);
    assert_eq!(removed, [info("api", "API")]);
}

/// Checking an existing link keeps its stored name.
#[test]
fn checking_a_linked_project_again_keeps_its_stored_name() {
    let own = vec![info("web", "Site")];

    assert_eq!(
        toggled(&own, &info("web", "Website"), true, None),
        [info("web", "Site")]
    );
}

#[test]
fn only_a_running_ensemblr_offers_new_links() {
    assert_eq!(unavailable_line(&EnsemblrState::Running), None);
    assert_eq!(
        unavailable_line(&EnsemblrState::NotRunning).as_deref(),
        Some("Ensemblr isn't running. Open it to link another of its Projects.")
    );
    assert_eq!(
        unavailable_line(&EnsemblrState::VersionMismatch {
            ensemblr: "0.4.0".to_owned(),
            concierge: "0.5.0".to_owned(),
        })
        .as_deref(),
        Some(
            "Ensemblr 0.4.0 and Concierge 0.5.0 must match. Update both. Then you can link \
             another of its Projects."
        )
    );
    assert_eq!(
        unavailable_line(&EnsemblrState::NotAnswering {
            reason: "it refused the token".to_owned(),
        })
        .as_deref(),
        Some("Ensemblr didn't answer. Open it to link another of its Projects.")
    );
}

#[test]
fn the_field_offers_a_few_unlinked_projects_until_a_search_narrows_them() {
    let rows: Vec<LinkRow> = std::iter::once(row("a", "Website", true))
        .chain((0..8).map(|n| row(&format!("p{n}"), &format!("Project {n}"), false)))
        .collect();
    let (offered, hidden) = suggestions(&rows, "");
    assert_eq!(offered.len(), SUGGESTED);
    assert!(offered.iter().all(|row| !row.checked()));
    assert_eq!(hidden, 8 - SUGGESTED);
    assert_eq!(more_line(hidden), "3 more. Type to find them.");
    assert_eq!(more_line(1), "1 more. Type to find it.");
}

#[test]
fn a_search_offers_every_unlinked_match_ignoring_case() {
    let rows = vec![
        row("a", "ensemblr", true),
        row("b", "ensemblr-dev", false),
        row("c", "Ensemblr site", false),
        row("d", "concierge", false),
    ];
    let names = |search: &str| -> Vec<String> {
        suggestions(&rows, search)
            .0
            .into_iter()
            .map(|row| row.project.name)
            .collect()
    };
    assert_eq!(names("ENSEM"), ["ensemblr-dev", "Ensemblr site"]);
    assert_eq!(names("zzz"), Vec::<String>::new());
    assert_eq!(suggestions(&rows, "e").1, 0);
}

#[test]
fn a_project_named_just_the_search_comes_first_so_enter_links_it() {
    let rows = vec![
        row("a", "a-api", false),
        row("b", "api", false),
        row("c", "api-docs", false),
    ];
    let names = |search: &str| -> Vec<String> {
        suggestions(&rows, search)
            .0
            .into_iter()
            .map(|row| row.project.name)
            .collect()
    };
    assert_eq!(names(" API "), ["api", "a-api", "api-docs"]);
    assert_eq!(names("ap"), ["a-api", "api", "api-docs"]);
}

/// A remote link resolves to one checked local row.
#[test]
fn a_link_from_another_machine_shows_once() {
    let origin = Some("github.com/owner/repo".to_owned());
    let remote = EnsemblrProjectInfo {
        origin: origin.clone(),
        ..info("a", "Website")
    };
    let local = EnsemblrProjectInfo {
        origin,
        ..info("b", "Website")
    };
    let rows = link_rows(&[], &[remote], Some(std::slice::from_ref(&local)));
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].project, local);
    assert!(rows[0].checked());
    assert!(!rows[0].missing);
}

/// Makes a named link with `id` and `origin` for identity tests.
fn originated(id: &str, origin: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: Some(origin.to_owned()),
        ..info(id, "Website")
    }
}

/// Duplicate remote links resolve to one chip and are both removed.
#[test]
fn duplicate_links_can_be_unchecked_together() {
    let own = [originated("a", "host/o/r"), originated("b", "host/o/r")];
    let listed = [originated("b", "host/o/r")];
    assert_eq!(link_rows(&[], &own, Some(&listed)).len(), 1);
    assert_eq!(
        toggled(&own, &listed[0], false, Some(&listed)),
        Vec::<EnsemblrProjectInfo>::new()
    );
}

/// Two local clones retain their own rows even with one origin.
#[test]
fn two_listed_clones_keep_two_rows() {
    let listed = [originated("b", "host/o/r"), originated("c", "host/o/r")];
    let rows = link_rows(&[], &listed, Some(&listed));
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(LinkRow::checked));
}

/// Equal names never merge repositories with distinct origins.
#[test]
fn equal_names_with_different_origins_stay_separate() {
    let own = [originated("a", "host/o/r")];
    let listed = [originated("b", "host/o/other")];
    let rows = link_rows(&[], &own, Some(&listed));
    assert_eq!(rows.len(), 2);
    assert!(rows[0].missing);
    assert!(!rows[1].checked());
}

/// Changing a list supplies origins for legacy links known locally.
#[test]
fn a_list_change_heals_legacy_links() {
    let legacy = [info("b", "Website")];
    let listed = [originated("b", "host/o/r"), originated("c", "host/o/other")];
    assert_eq!(toggled(&legacy, &listed[1], true, Some(&listed)), listed);
}

/// Adding `extra` preserves a remote link and fills a known legacy origin.
#[test]
fn adding_a_link_preserves_stored_ids_and_names_and_fills_missing_origins() {
    let remote = EnsemblrProjectInfo {
        name: "Stored website".to_owned(),
        ..originated("a", "host/o/r")
    };
    let legacy = info("legacy", "Stored legacy");
    let listed = [
        originated("b", "host/o/r"),
        originated("legacy", "host/o/legacy"),
        originated("extra", "host/o/extra"),
    ];
    let expected = vec![
        remote.clone(),
        EnsemblrProjectInfo {
            origin: Some("host/o/legacy".to_owned()),
            ..legacy.clone()
        },
        listed[2].clone(),
    ];
    assert_eq!(
        toggled(&[remote, legacy], &listed[2], true, Some(&listed)),
        expected
    );
}

/// Checking a resolved remote link again preserves its stored identity.
#[test]
fn checking_a_remote_link_again_preserves_the_stored_link() {
    let remote = originated("a", "host/o/r");
    let listed = [originated("b", "host/o/r")];
    assert_eq!(
        toggled(
            std::slice::from_ref(&remote),
            &listed[0],
            true,
            Some(&listed)
        ),
        vec![remote]
    );
}

#[test]
fn dual_link_survives_origin_resolution() {
    let project = [originated("a", "host/o/r")];
    let own = [originated("c", "host/o/r")];
    let listed = [originated("b", "host/o/r")];

    for listed in [Some(listed.as_slice()), None] {
        let own = if listed.is_some() {
            own.as_slice()
        } else {
            project.as_slice()
        };

        let rows = link_rows(&project, own, listed);

        assert_eq!(rows.len(), 1);
        assert!(rows[0].inherited && rows[0].own && rows[0].checked());
    }
}

#[test]
fn remove_own_leaves_inherited_chip() {
    let project = [info("web", "Website")];
    let own = [info("web", "Website")];
    let listed = [info("web", "Website")];
    let both = link_rows(&project, &own, Some(&listed));

    let left = toggled(&own, &both[0].project, false, Some(&listed));
    let rows = link_rows(&project, &left, Some(&listed));

    assert_eq!(left, []);
    assert_eq!(
        rows,
        [LinkRow {
            inherited: true,
            own: false,
            ..row("web", "Website", true)
        }]
    );
    let unlinked_from_project = link_rows(&[], &own, Some(&listed));
    assert_eq!(unlinked_from_project, [row("web", "Website", true)]);
}
