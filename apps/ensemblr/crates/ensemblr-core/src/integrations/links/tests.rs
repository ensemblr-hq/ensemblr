use super::*;
use crate::integrations::LinearTeamId;

/// Returns the Project numbered `n`.
fn project(n: u8) -> ProjectId {
    format!("0192f2a0-7c1e-7d3a-9b4e-0000000000{n:02}")
        .parse()
        .unwrap()
}

/// Returns the team `ENG`.
fn eng() -> TeamRef {
    TeamRef {
        id: LinearTeamId::new("team-uuid"),
        key: "ENG".to_owned(),
    }
}

/// Returns a link of `kind` to `id`.
fn link(kind: LinkKind, id: &str) -> IssueLink {
    IssueLink {
        kind,
        id: id.to_owned(),
        name: String::new(),
        teams: Vec::new(),
    }
}

/// Returns the Linear project with this `id`, called `name`.
fn in_project(id: &str, name: &str) -> LinearProjectRef {
    LinearProjectRef {
        id: Some(id.to_owned()),
        name: Some(name.to_owned()),
    }
}

#[test]
fn a_team_is_named_by_its_key_in_any_case_or_its_exact_id() {
    let names = |id: &str| links_name(&[link(LinkKind::Container, id)], &eng(), None);
    assert!(names("eng"));
    assert!(names("team-uuid"));
    assert!(!names("TEAM-UUID"));
    assert!(!names("OPS"));
}

#[test]
fn a_linear_project_is_named_by_its_exact_id_or_its_name_in_any_case() {
    let (this, other) = (
        in_project("project-uuid", "Überblick"),
        in_project("other", "Else"),
    );
    let next = [link(LinkKind::Project, "project-uuid")];
    assert!(links_take(&next, &eng(), Some(&this)));
    assert!(!links_take(&next, &eng(), Some(&other)));
    assert!(!links_take(&next, &eng(), None));
    let named = [link(LinkKind::Project, "ÜBERBLICK")];
    assert!(links_take(&named, &eng(), Some(&this)));
    assert!(!links_take(&named, &eng(), Some(&other)));
    let cached = LinearProjectRef { id: None, ..this };
    assert!(
        links_take(&named, &eng(), Some(&cached)),
        "cached before ids"
    );
    assert!(!links_take(
        &[link(LinkKind::Project, "team-uuid")],
        &eng(),
        None
    ));
}

#[test]
fn either_a_team_or_a_project_is_enough() {
    let both = [
        link(LinkKind::Container, "ops-uuid"),
        link(LinkKind::Project, "project-uuid"),
    ];
    let ops = TeamRef {
        id: LinearTeamId::new("ops-uuid"),
        key: "OPS".to_owned(),
    };
    let project = in_project("project-uuid", "Website");
    assert!(links_take(&both, &eng(), Some(&project)));
    assert!(links_take(&both, &ops, None));
    assert!(!links_take(&both, &eng(), None));
}

#[test]
fn a_files_projects_are_narrowed_by_its_teams_and_stay_so_in_a_pick() {
    let (teams, projects) = (["eng".to_owned()], ["website".to_owned()]);
    let ops = TeamRef {
        id: LinearTeamId::new("ops-uuid"),
        key: "OPS".to_owned(),
    };
    let website = in_project("project-uuid", "Website");
    let file = linear_file_links(&teams, &projects);
    let picked = LinkChange::Add {
        link: link(LinkKind::Container, "design-uuid"),
    }
    .apply(&file)
    .unwrap();
    for links in [&file, &picked] {
        assert!(links_take(links, &eng(), Some(&website)));
        assert!(!links_take(links, &eng(), None), "the team alone");
        assert!(
            !links_take(links, &ops, Some(&website)),
            "the project alone"
        );
        assert!(LinkTracker::Linear.accepts(links));
    }

    let alone = linear_file_links(&[], &projects);
    assert!(links_take(&alone, &ops, Some(&website)));
    assert!(!links_take(&alone, &ops, None));
    assert_eq!(linear_file_links(&teams, &[]), file_links(&teams));
    let on_a_team = IssueLink {
        kind: LinkKind::Container,
        ..file[0].clone()
    };
    assert!(!LinkTracker::Linear.accepts(&[on_a_team]));
}

#[test]
fn a_repository_with_no_link_takes_every_issue() {
    let ops = file_links(&["OPS".to_owned()]);
    let eng_too = file_links(&["ENG".to_owned()]);
    let repos = [
        (project(1), &ops[..]),
        (project(2), &[][..]),
        (project(3), &eng_too[..]),
    ];
    assert_eq!(takers(repos, &eng(), None), [project(2), project(3)]);
    assert_eq!(
        takers([(project(1), &ops[..])], &eng(), None),
        Vec::<ProjectId>::new()
    );
}

#[test]
fn a_list_with_an_empty_id_a_kaneo_team_or_too_many_links_is_refused() {
    let named = link(LinkKind::Container, "a");
    assert!(LinkTracker::Linear.accepts(&[]));
    assert!(LinkTracker::Kaneo.accepts(std::slice::from_ref(&named)));
    assert!(LinkTracker::Linear.accepts(&[link(LinkKind::Project, "a")]));
    assert!(!LinkTracker::Kaneo.accepts(&[link(LinkKind::Project, "a")]));
    assert!(!LinkTracker::Linear.accepts(&[link(LinkKind::Container, " ")]));
    assert!(LinkTracker::Linear.accepts(&vec![named.clone(); MAX_ISSUE_LINKS]));
    assert!(!LinkTracker::Linear.accepts(&vec![named; MAX_ISSUE_LINKS + 1]));
}

#[test]
fn a_kaneo_key_two_projects_have_names_neither_until_one_is_named_by_id() {
    let projects = [("one", "WEB"), ("two", "web"), ("ops", "OPS")];
    let named = |id: &str| link(LinkKind::Container, id).kaneo_project(projects);
    assert_eq!(named("web"), KaneoNamed::Several);
    assert_eq!(named("two"), KaneoNamed::One("two"));
    assert_eq!(named("ops"), KaneoNamed::One("ops"));
    assert_eq!(named("gone"), KaneoNamed::Nothing);
    assert_eq!(
        link(LinkKind::Container, "web").kaneo_project([("one", "WEB"), ("one", "WEB")]),
        KaneoNamed::One("one"),
        "one project two accounts reach"
    );
}

#[test]
fn adding_keeps_every_other_entry_as_it_was_written() {
    let file = file_links(&["ENG".to_owned(), "web".to_owned()]);
    let added = link(LinkKind::Container, "team-uuid");
    let change = LinkChange::Add {
        link: added.clone(),
    };
    let list = change.apply(&file).unwrap();
    assert_eq!(list, [file[0].clone(), file[1].clone(), added]);
    assert_eq!(change.apply(&list).unwrap(), list, "it is there already");
}

#[test]
fn removing_takes_out_the_entry_with_exactly_that_kind_and_id() {
    let project = link(LinkKind::Project, "same");
    let list = [link(LinkKind::Container, "same"), project.clone()];
    let remove = |id: &str| LinkChange::Remove {
        kind: LinkKind::Container,
        id: id.to_owned(),
    };
    assert_eq!(remove("same").apply(&list).unwrap(), [project]);
    assert_eq!(remove("SAME").apply(&list).unwrap(), list);
    assert_eq!(
        remove("same").apply(&list[..1]).unwrap(),
        [],
        "an empty list takes every issue and doesn't follow the file"
    );
}

#[test]
fn following_the_file_leaves_no_list_and_sharing_leaves_the_same_one() {
    let file = file_links(&["ENG".to_owned()]);
    assert_eq!(LinkChange::FollowFile.apply(&file), None);
    assert_eq!(LinkChange::Share.apply(&file), Some(file));
}

#[test]
fn a_team_is_reached_by_its_own_link_and_by_a_project_not_narrowed_to_others() {
    let owned = |text: &str| vec![text.to_owned()];
    let reaches = |links: &[IssueLink]| links_reach_team(links, "team-uuid", "ENG");
    let narrowed = linear_file_links(&owned("eng"), &owned("Website"));
    assert!(reaches(&file_links(&owned("team-uuid"))));
    assert!(reaches(&narrowed));
    assert!(reaches(&linear_file_links(&[], &owned("Website"))));
    assert!(!reaches(&linear_file_links(
        &owned("OPS"),
        &owned("Website")
    )));
    assert!(!reaches(&file_links(&owned("OPS"))));
    assert!(!reaches(&[]), "an empty pick starts nothing");

    let both = [narrowed, file_links(&["OPS".to_owned(), "eng".to_owned()])].concat();
    assert_eq!(teams_named(&both), ["eng", "OPS"], "each once");
}
