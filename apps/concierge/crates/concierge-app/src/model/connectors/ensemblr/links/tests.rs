use concierge_client::{EnsemblrProjectInfo, EnsemblrState};

use super::{LinkRow, SUGGESTED, link_rows, more_line, suggestions, toggled, unavailable_line};

fn info(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

fn row(id: &str, name: &str, checked: bool) -> LinkRow {
    LinkRow {
        project: info(id, name),
        checked,
        inherited: false,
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

#[test]
fn checking_a_project_adds_it_last_and_unchecking_removes_it() {
    let own = vec![info("web", "Website")];

    let added = toggled(&own, &info("api", "API"), true);
    assert_eq!(added, [info("web", "Website"), info("api", "API")]);

    let removed = toggled(&added, &info("web", "Website"), false);
    assert_eq!(removed, [info("api", "API")]);
}

#[test]
fn checking_a_linked_project_again_keeps_one_link_with_its_new_name() {
    let own = vec![info("web", "Site")];

    assert_eq!(
        toggled(&own, &info("web", "Website"), true),
        [info("web", "Website")]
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
    assert!(offered.iter().all(|row| !row.checked));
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
