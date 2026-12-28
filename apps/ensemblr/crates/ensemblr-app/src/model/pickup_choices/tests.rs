use super::testing::{container, read, table};
use super::*;

/// Two Linear organizations, both with a team `WEB`.
fn sources() -> Sources {
    Sources {
        linear: read(vec![
            table(
                "Acme",
                vec![
                    container("team-web", "WEB", "Website", &["Todo", "Ready for agent"]),
                    container(
                        "team-api",
                        "API",
                        "API Platform",
                        &["ready for Agent", "Done"],
                    ),
                ],
                &[("p1", "Website")],
            ),
            table(
                "Other",
                vec![container("team-other", "WEB", "Web too", &["Todo"])],
                &[("p2", "Website"), ("p3", "Mobile")],
            ),
        ]),
        ..Sources::default()
    }
}

/// The links the file's `scope` makes, with nothing picked in the app.
fn filed(scope: &PickupScope) -> Links {
    Links::of(scope, &[])
}

/// The links in effect once `links` are picked for `tracker` in the app, over
/// a file that names the Linear team `API`; `None` for a pick that can't be
/// read.
fn picked(tracker: LinkTracker, links: Option<Vec<IssueLink>>) -> Links {
    let row = |link: IssueLink| LinkRow {
        teams: link.teams,
        ..crate::model::pickup::testing::link(link.kind, &link.id, &[])
    };
    let rows = links.map(|links| links.into_iter().map(row).collect());
    let picks = PickupLinks {
        tracker,
        picked: true,
        rows,
    };
    Links::of(&scope(&["API"]), &[picks])
}

/// A scope naming the Linear teams `keys`.
fn scope(keys: &[&str]) -> PickupScope {
    PickupScope {
        linear_teams: keys.iter().map(|key| (*key).to_owned()).collect(),
        ..PickupScope::default()
    }
}

#[test]
fn a_status_of_two_teams_is_one_choice() {
    let groups = marker_groups(&sources(), &filed(&scope(&["team-web", "API"])));

    let [linear] = groups.as_slice() else {
        panic!("one group: {groups:?}");
    };
    let ready: Vec<&Marker> = linear
        .markers
        .iter()
        .filter(|marker| marks(&marker.name, "ready for agent"))
        .collect();
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].keys, ["WEB", "API"]);
}

#[test]
fn a_key_of_two_organizations_is_written_as_its_id() {
    let sources = sources();
    let offered = addable(List::LinearTeams, &sources, &PickupScope::default());

    let values: Vec<(&str, &str)> = offered
        .iter()
        .map(|candidate| (candidate.value.as_str(), candidate.detail.as_str()))
        .collect();
    assert_eq!(
        values,
        [("team-web", "Acme"), ("API", ""), ("team-other", "Other")]
    );
    let projects = addable(List::LinearProjects, &sources, &PickupScope::default());
    let values: Vec<&str> = projects.iter().map(|c| c.value.as_str()).collect();
    assert_eq!(values, ["p1", "p2", "Mobile"]);
}

#[test]
fn a_chip_shows_an_id_as_its_name_and_drops_it_from_the_menu() {
    let sources = sources();
    let scope = scope(&["team-web", "API", "GONE"]);

    let shown = chips(List::LinearTeams, &sources, &scope);

    let labels: Vec<(&str, bool)> = shown
        .iter()
        .map(|chip| (chip.label.as_str(), chip.unknown))
        .collect();
    assert_eq!(
        labels,
        [
            ("WEB Website", false),
            ("API API Platform", false),
            ("GONE", true)
        ]
    );
    assert_eq!(addable(List::LinearTeams, &sources, &scope).len(), 1);
}

#[test]
fn an_unread_list_never_says_missing() {
    let marker = "Nowhere";
    let teams = scope(&["API"]);
    let read = sources();
    let failed = Sources {
        linear: Tracker {
            failed: true,
            ..read.linear.clone()
        },
        forge: Some((
            Forge::Github,
            Labels::Read {
                names: vec!["bug".to_owned()],
                truncated: true,
            },
        )),
        ..Sources::default()
    };

    assert_eq!(
        missing(&read, &filed(&teams), marker),
        [Missing::Status(IssueSource::Linear)]
    );
    assert_eq!(missing(&failed, &filed(&teams), marker), []);
    assert_eq!(
        chips(List::LinearTeams, &failed, &scope(&["GONE"]))[0],
        Chip {
            label: "GONE".to_owned(),
            unknown: false
        }
    );
}

#[test]
fn a_shared_key_is_ambiguous_and_a_cut_off_list_knows_of_no_absence() {
    let unknown = |list, sources: &Sources, scope: &PickupScope| {
        let chips = chips(list, sources, scope);
        chips.iter().map(|chip| chip.unknown).collect::<Vec<_>>()
    };
    let listed = scope(&["WEB", "NONE"]);
    assert_eq!(
        unknown(List::LinearTeams, &sources(), &listed),
        [false, true]
    );

    let written = PickupScope {
        linear_projects: vec!["Elsewhere".to_owned()],
        ..PickupScope::default()
    };
    let holding = |projects: usize| {
        let ids: Vec<String> = (0..projects).map(|n| format!("p{n}")).collect();
        let projects: Vec<(&str, &str)> = ids.iter().map(|id| (id.as_str(), id.as_str())).collect();
        Sources {
            linear: read(vec![table("Acme", Vec::new(), &projects)]),
            ..Sources::default()
        }
    };
    let whole = holding(PROJECTS_AT_MOST - 1);
    assert_eq!(unknown(List::LinearProjects, &whole, &written), [true]);
    let cut_off = holding(PROJECTS_AT_MOST);
    assert_eq!(unknown(List::LinearProjects, &cut_off, &written), [false]);
}

#[test]
fn a_marker_in_some_teams_names_the_others() {
    assert_eq!(
        missing(&sources(), &filed(&scope(&["team-web", "API"])), "todo"),
        [Missing::Partly {
            source: IssueSource::Linear,
            keys: vec!["API".to_owned()]
        }]
    );
}

/// The keys of the containers whose statuses the marker menu offers by
/// `links`, and why a group is short.
fn offered(sources: &Sources, links: &Links) -> (BTreeSet<String>, Vec<Held>) {
    let groups = marker_groups(sources, links);
    let markers = groups.iter().flat_map(|group| &group.markers);
    (
        markers.flat_map(|marker| marker.keys.clone()).collect(),
        groups.iter().filter_map(|group| group.held).collect(),
    )
}

#[test]
fn a_status_is_offered_of_what_the_links_in_effect_take_alone() {
    let sources = sources();
    let keys = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect();
    let linear = |links| offered(&sources, &picked(LinkTracker::Linear, links));
    let owned = |text: &str| vec![text.to_owned()];

    let api = scope(&["API"]);
    assert_eq!(offered(&sources, &filed(&api)), (keys(&["API"]), vec![]));
    assert_eq!(
        linear(Some(file_links(&owned("team-web")))),
        (keys(&["WEB"]), vec![]),
        "the pick counts and the file doesn't"
    );
    let narrowed = linear_file_links(&owned("API"), &owned("p1"));
    assert_eq!(linear(Some(narrowed)), (keys(&["API"]), vec![]));
    let anywhere = linear_file_links(&[], &owned("p1"));
    assert_eq!(linear(Some(anywhere)), (keys(&["API", "WEB"]), vec![]));
    assert_eq!(linear(Some(vec![])), (keys(&[]), vec![Held::NonePicked]));
    assert_eq!(linear(None), (keys(&[]), vec![Held::LinksUnreadable]));
    assert_eq!(
        offered(&sources, &filed(&PickupScope::default())),
        (keys(&[]), vec![Held::NoTeam])
    );
}

#[test]
fn a_kaneo_status_is_offered_of_the_picked_projects_alone() {
    let project = |id, key, state| container(id, key, key, &[state]);
    let sources = Sources {
        kaneo: read(vec![
            table(
                "Acme",
                vec![project("k1", "WEB", "Todo"), project("k2", "API", "Ready")],
                &[],
            ),
            table("Other", vec![project("k3", "WEB", "Next")], &[]),
        ]),
        ..Sources::default()
    };
    let by = |id: &str| {
        let links = Some(file_links(&[id.to_owned()]));
        offered(&sources, &picked(LinkTracker::Kaneo, links)).0
    };
    assert_eq!(by("k2"), BTreeSet::from(["API".to_owned()]));
    assert_eq!(by("WEB"), BTreeSet::new(), "a key two projects share");
}

#[test]
fn a_status_is_missing_from_the_picked_teams_and_not_from_the_files() {
    let sources = sources();
    let said = |links: &Links| missing(&sources, links, "Done");
    let linear = |links| picked(LinkTracker::Linear, Some(links));
    assert_eq!(said(&filed(&scope(&["API"]))), []);
    assert_eq!(
        said(&linear(file_links(&["team-web".to_owned()]))),
        [Missing::Status(IssueSource::Linear)]
    );
    assert_eq!(said(&linear(vec![])), []);
    assert_eq!(
        said(&linear(linear_file_links(&[], &["p1".to_owned()]))),
        [],
        "which teams a Linear project is in isn't known"
    );
}

#[test]
fn a_missing_label_is_said_of_a_whole_list_only() {
    let sources = Sources {
        forge: Some((
            Forge::Github,
            Labels::Read {
                names: vec!["ready".to_owned()],
                truncated: false,
            },
        )),
        ..Sources::default()
    };
    let none = filed(&PickupScope::default());

    assert_eq!(missing(&sources, &none, "Ready"), []);
    assert_eq!(
        missing(&sources, &none, "triaged"),
        [Missing::Label(IssueSource::Github)]
    );
    assert_eq!(marker_kind(&sources, &none), MarkerKind::Label);
    assert_eq!(
        marker_kind(&sources, &filed(&scope(&["WEB"]))),
        MarkerKind::StatusOrLabel
    );
}

/// A Linear team `key` with `states`, each a status's name and whether it
/// is closed.
fn team(key: &str, states: &[(&str, bool)]) -> ContainerChoice {
    let names: Vec<&str> = states.iter().map(|(name, _)| *name).collect();
    let mut team = container(&format!("team-{key}"), key, key, &names);
    for (choice, (_, closed)) in team.states.iter_mut().zip(states) {
        choice.closed = *closed;
    }
    team
}

#[test]
fn closed_statuses_are_not_offered_and_a_saved_one_is_reported_missing() {
    let web = team(
        "WEB",
        &[
            ("Todo", false),
            ("Ready", false),
            ("Done", true),
            ("Duplicate", true),
            ("Parked", true),
        ],
    );
    let api = team("API", &[("Parked", false)]);
    let sources = Sources {
        linear: read(vec![table("Acme", vec![web, api], &[])]),
        ..Sources::default()
    };
    let links = filed(&scope(&["WEB", "API"]));

    let groups = marker_groups(&sources, &links);
    let offered: Vec<(&str, Vec<&str>)> = groups[0]
        .markers
        .iter()
        .map(|marker| {
            (
                marker.name.as_str(),
                marker.keys.iter().map(String::as_str).collect(),
            )
        })
        .collect();

    assert_eq!(
        offered,
        [
            ("Todo", vec!["WEB"]),
            ("Ready", vec!["WEB"]),
            ("Parked", vec!["API"]),
        ]
    );
    assert_eq!(
        missing(&sources, &links, "Done"),
        [Missing::Status(IssueSource::Linear)]
    );
}

#[test]
fn a_tracker_with_only_closed_statuses_has_no_group() {
    let sources = Sources {
        linear: read(vec![table(
            "Acme",
            vec![team("WEB", &[("Done", true)])],
            &[],
        )]),
        ..Sources::default()
    };

    assert_eq!(marker_groups(&sources, &filed(&scope(&["WEB"]))), []);
}
