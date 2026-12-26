use super::{
    Capability, Forge, ForgeCapabilities, ForgeIssue, ForgeRepo, ForgeSetting, change_url,
    classify, issue_url, new_change_url, parse_change_url, parse_issue_url,
};

fn hosts(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn auto(key: &str, gitlab: &[&str]) -> Option<(Forge, String, String)> {
    classify(key, ForgeSetting::Auto, &hosts(gitlab))
}

fn github() -> ForgeRepo {
    ForgeRepo::new(Forge::Github, "github.com", "octocat/hello")
}

fn gitlab() -> ForgeRepo {
    ForgeRepo::new(Forge::Gitlab, "git.example.test", "a/b/c")
}

#[test]
fn a_host_decides_the_forge_under_auto() {
    let github = Some((Forge::Github, "github.com".to_owned(), "o/r".to_owned()));
    assert_eq!(auto("github.com/o/r", &[]), github);
    assert_eq!(auto("GitHub.com/o/r", &[]), github);
    assert_eq!(
        auto("gitlab.com/group/sub/project", &[]),
        Some((
            Forge::Gitlab,
            "gitlab.com".to_owned(),
            "group/sub/project".to_owned()
        ))
    );
    assert_eq!(
        auto("git.example.test/a/b/c", &["git.example.test"]),
        Some((
            Forge::Gitlab,
            "git.example.test".to_owned(),
            "a/b/c".to_owned()
        ))
    );
    assert_eq!(auto("git.example.test/a/b", &[]), None);
    assert_eq!(auto("bitbucket.org/o/r", &["git.example.test"]), None);
}

#[test]
fn a_lookalike_host_is_no_github() {
    for key in [
        "evilgithub.com/o/r",
        "github.com.evil/o/r",
        "notgithub.com/o/r",
        "github.comm/o/r",
    ] {
        assert_eq!(auto(key, &[]), None, "{key}");
        assert_eq!(classify(key, ForgeSetting::Github, &[]), None, "{key}");
    }
}

#[test]
fn the_setting_overrides_the_host() {
    let gitlab_hosts = hosts(&["git.example.test"]);
    assert_eq!(
        classify("github.com/o/r", ForgeSetting::None, &gitlab_hosts),
        None
    );
    assert_eq!(
        classify("git.example.test/a/b", ForgeSetting::None, &gitlab_hosts),
        None
    );
    assert_eq!(
        classify("unknown.test/a/b", ForgeSetting::Gitlab, &[]),
        Some((Forge::Gitlab, "unknown.test".to_owned(), "a/b".to_owned()))
    );
    assert_eq!(
        classify("github.com/o/r", ForgeSetting::Github, &[]),
        Some((Forge::Github, "github.com".to_owned(), "o/r".to_owned()))
    );
    assert_eq!(
        classify("unknown.test/a/b", ForgeSetting::Github, &[]),
        None
    );
}

#[test]
fn a_key_without_a_repository_has_no_forge() {
    for key in [
        "github.com",
        "github.com/",
        "github.com/o",
        "gitlab.com/o",
        "github.com/o/r/extra",
        "gitlab.com/a//b",
        "",
    ] {
        assert_eq!(auto(key, &[]), None, "{key}");
    }
}

#[test]
fn each_forge_writes_its_own_pages() {
    assert_eq!(
        change_url(&github(), 7),
        "https://github.com/octocat/hello/pull/7"
    );
    assert_eq!(
        change_url(&gitlab(), 7),
        "https://git.example.test/a/b/c/-/merge_requests/7"
    );
    assert_eq!(
        issue_url(&github(), 3),
        "https://github.com/octocat/hello/issues/3"
    );
    assert_eq!(
        issue_url(&gitlab(), 3),
        "https://git.example.test/a/b/c/-/issues/3"
    );
}

#[test]
fn a_new_change_page_names_both_branches() {
    assert_eq!(
        new_change_url(&github(), Some("main"), "feat/x"),
        "https://github.com/octocat/hello/compare/main...feat/x?expand=1"
    );
    assert_eq!(
        new_change_url(&github(), None, "feat/x"),
        "https://github.com/octocat/hello/compare/feat/x?expand=1"
    );
    assert_eq!(
        new_change_url(&github(), Some("release#2"), "feat/#12-a%41"),
        "https://github.com/octocat/hello/compare/release%232...feat/%2312-a%2541?expand=1"
    );
    assert_eq!(
        new_change_url(&gitlab(), Some("main"), "feat/x y"),
        "https://git.example.test/a/b/c/-/merge_requests/new?merge_request[source_branch]=feat/x%20y&merge_request[target_branch]=main"
    );
    assert_eq!(
        new_change_url(&gitlab(), None, "feat"),
        "https://git.example.test/a/b/c/-/merge_requests/new?merge_request[source_branch]=feat"
    );
}

#[test]
fn a_change_page_parses_on_both_forges() {
    let pull =
        parse_change_url("https://github.com/o/r/pull/42?diff=split#issuecomment-1").unwrap();
    assert_eq!(
        (
            pull.forge,
            pull.host.as_str(),
            pull.path.as_str(),
            pull.number
        ),
        (Forge::Github, "github.com", "o/r", 42)
    );

    let merge = parse_change_url("https://gitlab.com/g/s/p/-/merge_requests/9/diffs?x=1").is_none();
    assert!(merge, "a trailing path is no change page");
    let merge = parse_change_url("https://GitLab.com/g/s/p/-/merge_requests/9?x=1#note_2").unwrap();
    assert_eq!(merge.forge, Forge::Gitlab);
    assert_eq!(
        (merge.host.as_str(), merge.path.as_str()),
        ("gitlab.com", "g/s/p")
    );
    assert_eq!(merge.number, 9);

    assert!(parse_change_url("https://github.com/o/r/pull/0").is_none());
    assert!(parse_change_url("https://github.com/o/r/issues/4").is_none());
    assert!(parse_change_url("https://github.com/o/r/s/pull/4").is_none());
    assert!(parse_change_url("ftp://github.com/o/r/pull/4").is_none());
    assert!(parse_change_url("https://github.com/pull/4").is_none());
}

#[test]
fn an_issue_page_parses_in_every_gitlab_form() {
    let github = parse_issue_url("https://github.com/o/r/issues/12").unwrap();
    assert_eq!((github.forge, github.number), (Forge::Github, 12));
    for url in [
        "https://git.example.test/a/b/c/-/issues/5",
        "https://git.example.test/a/b/c/-/work_items/5",
        "https://git.example.test/a/b/c/issues/5",
        "https://git.example.test/a/b/c/-/issues/5?notes_filter=0#note_1",
    ] {
        let parsed = parse_issue_url(url).unwrap_or_else(|| panic!("{url}"));
        assert_eq!(parsed.forge, Forge::Gitlab, "{url}");
        assert_eq!((parsed.path.as_str(), parsed.number), ("a/b/c", 5), "{url}");
    }
    assert!(parse_issue_url("https://github.com/o/r/pull/12").is_none());
    assert!(parse_issue_url("https://github.com/o/issues/12").is_none());
}

#[test]
fn a_capability_starts_unknown_and_goes_on_the_wire_as_its_word() {
    let capabilities = ForgeCapabilities::default();
    assert_eq!(capabilities.approvals, Capability::Unknown);
    let json = serde_json::to_value(ForgeCapabilities {
        merge_trains: Capability::Supported,
        ..capabilities
    })
    .unwrap();
    assert_eq!(json["merge_trains"], "supported");
    assert_eq!(json["approvals"], "unknown");
    assert_eq!(
        serde_json::from_str::<ForgeCapabilities>("{}").unwrap(),
        capabilities
    );
}

#[test]
fn a_setting_goes_on_the_wire_and_in_the_file_as_the_same_word() {
    for setting in [
        ForgeSetting::Auto,
        ForgeSetting::Github,
        ForgeSetting::Gitlab,
        ForgeSetting::None,
    ] {
        let json = serde_json::to_string(&setting).unwrap();
        assert_eq!(json, format!("\"{}\"", setting.word()));
        assert_eq!(ForgeSetting::from_word(setting.word()), Some(setting));
    }
    assert_eq!(ForgeSetting::from_word("bitbucket"), None);
    assert_eq!(serde_json::to_string(&Forge::Gitlab).unwrap(), "\"gitlab\"");
}

/// The issue at `url` with the forge id `id`.
fn issue(url: &str, id: Option<&str>) -> ForgeIssue {
    ForgeIssue::new(url, id.map(str::to_owned)).unwrap()
}

#[test]
fn one_id_on_one_host_is_one_issue_after_a_rename() {
    let before = issue("https://github.com/o/old/issues/3", Some("I_1"));
    let after = issue("https://github.com/o/new/issues/3", Some("I_1"));
    assert!(before.is(&after));
}

#[test]
fn without_an_id_the_page_decides_in_either_gitlab_form() {
    let item = issue("https://git.example.test:8443/g/r/-/work_items/3", None);
    let listed = issue("https://git.example.test:8443/g/r/-/issues/3", Some("9001"));
    assert!(item.is(&listed));
    assert_eq!(item.number(), 3);
    assert!(!item.is(&issue(
        "https://git.example.test:8443/g/other/-/issues/3",
        None
    )));
}

#[test]
fn two_ids_on_one_page_are_two_issues() {
    let old = issue("https://github.com/o/r/issues/3", Some("I_1"));
    let new = issue("https://github.com/o/r/issues/3", Some("I_2"));
    assert!(!old.is(&new));
}

#[test]
fn the_same_id_on_two_hosts_is_two_issues() {
    let here = issue("https://gitlab.com/g/r/-/issues/3", Some("9001"));
    let there = issue("https://git.example.test/g/r/-/issues/3", Some("9001"));
    assert!(!here.is(&there));
}
