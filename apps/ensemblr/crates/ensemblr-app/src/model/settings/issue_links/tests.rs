use ensemblr_core::integrations::{LinearAccountId, file_links};

use super::*;

/// Returns a Linear project `name` of `organization`.
fn project(name: &str, organization: &str) -> IssueChoice {
    IssueChoice {
        kind: LinkKind::Project,
        id: format!("project-{}-of-{organization}", name.to_lowercase()),
        key: String::new(),
        name: name.to_owned(),
        organization: organization.to_owned(),
    }
}

/// Returns the team `name` with `key`, of `organization`.
fn team(name: &str, key: &str, organization: &str) -> IssueChoice {
    IssueChoice {
        kind: LinkKind::Container,
        id: format!("team-{key}-of-{organization}"),
        key: key.to_owned(),
        name: name.to_owned(),
        organization: organization.to_owned(),
    }
}

/// Returns the Linear account numbered `n`, whose list stands at `listed`.
fn account(n: u128, listed: Listed) -> AccountList {
    AccountList {
        account: LinearAccountId::from_uuid(uuid::Uuid::from_u128(n)).into(),
        name: format!("Account {n}"),
        listed,
    }
}

/// Returns an answer that lists `choices` and everything there is.
fn ready(choices: Vec<IssueChoice>) -> Listed {
    Listed::Ready {
        choices,
        more_projects: false,
        more_teams: false,
    }
}

/// Returns Linear's offers among `accounts`.
fn linear(accounts: &[AccountList]) -> Offers<'_> {
    Offers::new(Some(accounts), LinkTracker::Linear)
}

/// Returns links picked as `picked` over a file that names `file`.
fn links(picked: Option<Vec<IssueLink>>, file: &[&str]) -> TrackerLinks {
    let file: Vec<String> = file.iter().map(|entry| (*entry).to_owned()).collect();
    TrackerLinks {
        picked,
        file: file_links(&file),
        unreadable: false,
    }
}

/// Returns the Kaneo project `id` called `name`, with `key`, of Acme.
fn board(id: &str, key: &str, name: &str) -> IssueChoice {
    IssueChoice {
        id: id.to_owned(),
        ..team(name, key, "Acme")
    }
}

/// Returns a Kaneo account that lists `projects`.
fn kaneo(projects: Vec<IssueChoice>) -> AccountList {
    let id = ensemblr_core::integrations::KaneoAccountId::from_uuid(uuid::Uuid::from_u128(9));
    AccountList {
        account: id.into(),
        ..account(9, ready(projects))
    }
}

#[test]
fn projects_come_before_teams_each_by_name_and_a_shared_one_once() {
    let next = project("Next", "Acme");
    let accounts = [
        account(
            1,
            ready(vec![
                team("web", "WEB", "Acme"),
                team("Design", "DES", "Acme"),
                next.clone(),
            ]),
        ),
        account(2, ready(vec![project("alpha", "Globex"), next])),
    ];
    let names: Vec<String> = linear(&accounts)
        .choices()
        .into_iter()
        .map(|choice| choice.name)
        .collect();
    assert_eq!(names, ["alpha", "Next", "Design", "web"]);
}

#[test]
fn the_search_reads_the_name_the_key_and_the_organization() {
    let choices = [
        project("Ensemblr Next", "Anvil Garden"),
        team("Design", "DES", "Walrus Pantry"),
    ];
    let found = |text: &str| -> Vec<String> {
        search(&choices, text)
            .into_iter()
            .map(|choice| choice.name)
            .collect()
    };
    assert_eq!(found("next garden"), ["Ensemblr Next"]);
    assert_eq!(found("des"), ["Design"]);
    assert_eq!(found("WALRUS"), ["Design"]);
    assert_eq!(found("").len(), 2);
    assert_eq!(found("design garden"), [] as [String; 0]);
}

#[test]
fn adding_to_the_files_list_starts_from_it_and_pins_its_keys() {
    let design = team("Design", "DES", "Acme");
    let next = project("Next", "Acme");
    let accounts = [account(1, ready(vec![design.clone(), next.clone()]))];
    let file = links(None, &["des", "OPS"]);

    let sent = added(&file, &next, linear(&accounts));

    assert_eq!(
        sent,
        [
            design.link(),
            file_links(&["OPS".to_owned()])[0].clone(),
            next.link()
        ]
    );
    let again = links(Some(sent.clone()), &["des", "OPS"]);
    assert_eq!(
        added(&again, &next, linear(&accounts)),
        sent,
        "what is linked already isn't added twice"
    );
}

#[test]
fn a_key_is_pinned_only_when_one_thing_can_have_it() {
    let next = project("Next", "Acme");
    let one = account(
        1,
        ready(vec![team("Engineering", "ENG", "Acme"), next.clone()]),
    );
    let file = links(None, &["ENG"]);
    let kept = file_links(&["ENG".to_owned()])[0].clone();

    for second in [
        ready(vec![team("Engine", "ENG", "Globex")]),
        Listed::Loading,
        Listed::Failed("down".to_owned()),
    ] {
        let accounts = [one.clone(), account(2, second)];
        assert_eq!(added(&file, &next, linear(&accounts))[0], kept);
    }
}

#[test]
fn removing_the_last_link_sends_an_empty_list_whatever_the_file_names() {
    let accounts = [account(1, ready(vec![team("Design", "DES", "Acme")]))];
    assert_eq!(
        removed(&links(None, &["DES"]), 0, linear(&accounts)),
        [] as [IssueLink; 0]
    );
    let two = links(None, &["DES", "OPS"]);
    assert_eq!(
        removed(&two, 0, linear(&accounts)),
        file_links(&["OPS".to_owned()])
    );
}

#[test]
fn a_link_is_missing_only_once_every_account_has_answered() {
    let gone = links(Some(vec![project("Old site", "Acme").link()]), &[]);
    let missing = |accounts: &[AccountList]| rows(&gone, linear(accounts))[0].missing;
    let answered = account(1, ready(vec![team("Design", "DES", "Acme")]));

    assert!(missing(std::slice::from_ref(&answered)));
    assert!(!missing(&[answered.clone(), account(2, Listed::Loading)]));
    assert!(!missing(&[answered.clone(), account(2, Listed::Reconnect)]));
    assert!(!missing(&[
        answered,
        account(2, Listed::Failed("down".to_owned()))
    ]));
    assert!(!missing(&[]), "with no account the section says so itself");
    assert!(!rows(&gone, Offers::new(None, LinkTracker::Linear))[0].missing);
    let cut_short = account(
        1,
        Listed::Ready {
            choices: Vec::new(),
            more_projects: true,
            more_teams: false,
        },
    );
    assert!(!missing(&[cut_short]), "it may be past the listed ones");
}

#[test]
fn a_row_is_named_by_its_account_else_by_what_was_stored_never_by_an_id() {
    let design = team("Design", "DES", "Acme");
    let mut renamed = design.link();
    renamed.name = "Old name".to_owned();
    let bare = IssueLink {
        kind: LinkKind::Container,
        id: "0194c1de-0000-7000-8000-000000000000".to_owned(),
        name: String::new(),
    };
    let held = links(
        Some(vec![
            renamed,
            file_links(&["OPS".to_owned()])[0].clone(),
            bare,
        ]),
        &[],
    );
    let accounts = [account(1, ready(vec![design]))];

    let shown = rows(&held, linear(&accounts));

    assert_eq!(shown[0].name.as_deref(), Some("Design"));
    assert_eq!(shown[0].organizations, ["Acme"]);
    assert_eq!(shown[1].name.as_deref(), Some("OPS"));
    assert_eq!(shown[2].name, None);
    let away = rows(&held, linear(&[]));
    assert_eq!(away[0].name.as_deref(), Some("Old name"));
}

#[test]
fn a_key_two_organizations_use_names_both() {
    let accounts = [
        account(1, ready(vec![team("Engineering", "ENG", "Acme")])),
        account(2, ready(vec![team("Engine", "ENG", "Globex")])),
    ];
    let shown = rows(&links(None, &["ENG"]), linear(&accounts));
    assert_eq!(shown[0].name.as_deref(), Some("ENG"));
    assert_eq!(shown[0].organizations.len(), 2);
    assert!(!shown[0].missing);
}

#[test]
fn an_empty_pick_is_a_source_of_its_own() {
    assert_eq!(source(&links(None, &[])), LinkSource::Nowhere);
    assert_eq!(source(&links(None, &["ENG"])), LinkSource::File);
    assert_eq!(source(&links(Some(Vec::new()), &[])), LinkSource::Picked);
    assert_eq!(
        source(&links(Some(Vec::new()), &["ENG"])),
        LinkSource::PickedOverFile
    );
    assert_eq!(in_effect(&links(Some(Vec::new()), &["ENG"])), []);
}

#[test]
fn a_kaneo_key_two_projects_have_links_neither_until_one_is_picked() {
    let (site, shop) = (board("site", "WEB", "Site"), board("shop", "web", "Shop"));
    let ops = board("ops", "OPS", "Operations");
    let accounts = [kaneo(vec![site.clone(), shop.clone(), ops.clone()])];
    let offers = Offers::new(Some(&accounts), LinkTracker::Kaneo);
    let file = links(None, &["WEB", "ops"]);

    let shown = rows(&file, offers);
    assert!(shown[0].ambiguous && !shown[0].missing && !shown[1].ambiguous);
    assert_eq!(
        linked(&file, offers),
        HashSet::from([(LinkKind::Container, "ops".to_owned())])
    );

    let sent = added(&file, &shop, offers);
    assert_eq!(sent, [shop.link(), ops.link()], "it settles the key");
    let settled = links(Some(sent), &["WEB", "ops"]);
    assert!(!rows(&settled, offers)[0].ambiguous);
    assert_eq!(added(&settled, &site, offers).len(), 3);
}

#[test]
fn a_key_stays_a_key_while_an_account_has_more_teams_than_it_lists() {
    let next = project("Next", "Acme");
    let cut_short = Listed::Ready {
        choices: vec![team("Sales", "SAL", "Globex")],
        more_projects: false,
        more_teams: true,
    };
    let accounts = [
        account(
            1,
            ready(vec![team("Engineering", "ENG", "Acme"), next.clone()]),
        ),
        account(2, cut_short),
    ];
    let file = links(None, &["ENG", "OPS"]);
    let kept = file_links(&["ENG".to_owned()])[0].clone();

    assert_eq!(added(&file, &next, linear(&accounts))[0], kept);
    assert_eq!(removed(&file, 1, linear(&accounts)), [kept]);
}
