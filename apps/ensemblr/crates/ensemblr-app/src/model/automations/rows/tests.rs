use ensemblr_core::automation::interval::Span;
use ensemblr_core::automation::state::AutomationState;

use super::*;
use crate::model::automations::testing::{command, declared, list, name, pickup};

/// The file holding `blocks`.
fn file(blocks: &[(&str, Automation)]) -> BTreeMap<AutomationName, Automation> {
    blocks
        .iter()
        .map(|(text, block)| (name(text), block.clone()))
        .collect()
}

#[test]
fn a_changed_block_shows_only_its_changed_keys() {
    let base = pickup("Ready", "/go", "15m");
    let held = list(vec![declared("build", &base, AutomationState::On)], false);
    let edited = file(&[("build", pickup("Ready", "/go fast", "30m"))]);

    let rows = rows(&held, Some(&edited));

    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].shown, base, "the text shown is the Base branch's");
    assert_eq!(
        rows[0].edit,
        Edit::Changed(Changes {
            prompt: Some("/go fast".to_owned()),
            every: Some(Span::parse_every("30m").expect("a valid interval")),
            ..Changes::default()
        })
    );
}

#[test]
fn a_command_and_a_pickup_are_rows_of_one_page_by_name() {
    let base = command("just audit", "24h");
    let held = list(vec![declared("audit", &base, AutomationState::Off)], false);
    let edited = file(&[
        ("audit", command("just audit --deny", "24h")),
        ("implement", pickup("Ready", "/go", "15m")),
    ]);

    let rows = rows(&held, Some(&edited));

    let named: Vec<(String, bool, bool)> = rows
        .iter()
        .map(|row| (row.name.to_string(), row.pickup(), row.view.is_some()))
        .collect();
    assert_eq!(
        named,
        [
            ("audit".to_owned(), false, true),
            ("implement".to_owned(), true, false),
        ]
    );
    assert_eq!(
        rows[0].edit,
        Edit::Changed(Changes {
            command: Some("just audit --deny".to_owned()),
            ..Changes::default()
        })
    );
    assert_eq!(rows[1].edit, Edit::New);
}

#[test]
fn a_block_the_file_dropped_is_removed_and_no_file_compares_nothing() {
    let base = pickup("Ready", "/go", "15m");
    let held = list(vec![declared("build", &base, AutomationState::On)], false);
    let empty = BTreeMap::new();

    assert_eq!(rows(&held, Some(&empty))[0].edit, Edit::Removed);
    assert_eq!(rows(&held, None)[0].edit, Edit::Same);
}
