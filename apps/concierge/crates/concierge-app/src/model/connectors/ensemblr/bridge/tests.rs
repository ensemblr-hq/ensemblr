use concierge_client::{EnsemblrProjectInfo, EnsemblrState};
use concierge_core::ConnectorSetting;

use super::super::links::{LinkRow, NO_LINKS};
use super::{OFF_WITH_LINKS, linked, look, reach_line};
/// Returns an Ensemblr Project fixture for the supplied identifiers.
fn project(id: &str, name: &str) -> EnsemblrProjectInfo {
    EnsemblrProjectInfo {
        origin: None,
        id: id.to_owned(),
        name: name.to_owned(),
    }
}

/// Returns a picker row for `project`, the Task's own when `checked`.
fn row(project: EnsemblrProjectInfo, checked: bool) -> LinkRow {
    LinkRow {
        project,
        inherited: false,
        own: checked,
        missing: false,
    }
}

#[test]
fn a_task_that_links_nothing_shows_a_dim_bare_e() {
    let look = look(
        &[],
        Some(ConnectorSetting::Allowed),
        &EnsemblrState::Running,
    );
    assert!(!look.lit);
    assert_eq!(look.label, None);
    assert_eq!(look.tip, format!("Ensemblr Bridge. {NO_LINKS}"));
}

#[test]
fn the_e_lights_only_while_the_bridge_is_on_and_ensemblr_runs() {
    let links = [project("a", "Website")];
    let on = look(
        &links,
        Some(ConnectorSetting::Allowed),
        &EnsemblrState::Running,
    );
    assert!(on.lit);
    assert_eq!(
        on.tip,
        "Claude in this Task can work in Website through Ensemblr."
    );
    let off = look(&links, Some(ConnectorSetting::Off), &EnsemblrState::Running);
    assert!(!off.lit);
    assert!(off.tip.starts_with("The Ensemblr Bridge is Off"));
    let stopped = look(
        &links,
        Some(ConnectorSetting::Allowed),
        &EnsemblrState::NotRunning,
    );
    assert!(!stopped.lit);
    assert_eq!(
        stopped.tip,
        "Ensemblr isn't running. This Task reaches Website once it runs."
    );
    let unknown = look(&links, None, &EnsemblrState::Running);
    assert!(!unknown.lit);
    assert_eq!(unknown.tip, "Linked to Website.");
}

#[test]
fn ask_first_says_claude_asks() {
    let links = [project("a", "Website")];
    let look = look(
        &links,
        Some(ConnectorSetting::AskFirst),
        &EnsemblrState::Running,
    );
    assert!(look.lit);
    assert!(look.tip.ends_with("asking you first."));
}

#[test]
fn the_label_names_the_first_link_and_counts_the_rest() {
    let state = EnsemblrState::Running;
    let one = [project("a", "Website")];
    assert_eq!(look(&one, None, &state).label.as_deref(), Some("Website"));
    let three = [
        project("a", "Website"),
        project("b", "API"),
        project("c", "Mobile"),
    ];
    let look3 = look(&three, Some(ConnectorSetting::Allowed), &state);
    assert_eq!(look3.label.as_deref(), Some("Website +2"));
    assert!(look3.tip.contains("Website, API and Mobile"));
    let five = [
        project("a", "Website"),
        project("b", "API"),
        project("c", "Mobile"),
        project("d", "Docs"),
        project("e", "CLI"),
    ];
    let look5 = look(&five, Some(ConnectorSetting::Allowed), &state);
    assert!(look5.tip.contains("Website, API and 3 more"));
}

#[test]
fn off_shows_in_words_beside_the_links() {
    let links = [project("a", "Website"), project("b", "API")];
    let look = look(&links, Some(ConnectorSetting::Off), &EnsemblrState::Running);
    assert_eq!(look.label.as_deref(), Some("Website +1 · Off"));
}

#[test]
fn a_long_name_is_cut_and_marked() {
    let links = [project("a", "an-ensemblr-project-with-a-very-long-name")];
    let label = look(&links, None, &EnsemblrState::Running).label.unwrap();
    assert_eq!(label.chars().count(), 24);
    assert!(label.ends_with('…'));
}

#[test]
fn the_reach_line_says_what_still_stands_in_the_way() {
    assert_eq!(
        reach_line(0, Some(ConnectorSetting::Allowed)),
        Some(NO_LINKS.get())
    );
    assert_eq!(
        reach_line(2, Some(ConnectorSetting::Off)),
        Some(OFF_WITH_LINKS.get())
    );
    assert_eq!(reach_line(2, Some(ConnectorSetting::AskFirst)), None);
    assert_eq!(reach_line(0, Some(ConnectorSetting::Off)), None);
    assert_eq!(reach_line(0, None), None);
}

#[test]
fn linked_keeps_the_checked_rows_in_order() {
    let rows = vec![
        row(project("a", "Website"), true),
        row(project("b", "API"), false),
        row(project("c", "Mobile"), true),
    ];
    assert_eq!(
        linked(&rows),
        [project("a", "Website"), project("c", "Mobile")]
    );
}
