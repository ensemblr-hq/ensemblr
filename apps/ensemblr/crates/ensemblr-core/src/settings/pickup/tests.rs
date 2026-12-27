mod golden;

use super::super::{EditRefused, edit_pickup, parse};
use crate::automation::AutomationName;
use crate::automation::declaration::{Action, Automation};
use crate::automation::interval::Span;
use crate::automation::pickup::{PickupLimit, PickupSettings};

/// A file with what the writer must leave alone: comments, a command, a
/// block with a problem and keys nothing models.
const FILE: &str = r#"#:schema https://www.ensemblr.dev/schemas/settings.schema.json
# The team's settings.

[linear]
teams = ["WEB"] # ours
colour = "blue"

[automations.audit] # nightly
command = "cargo deny check"
every = "24h"

# Picks up what is ready.
[automations.implement]
issues = " Ready " # as Linear spells it
prompt = "/go"
every = "60m"
owner = "me"

[automations.broken]
issues = "Ready"
every = "5m"

[scripts]
setup = "just setup"
"#;

/// The name `text`.
fn name(text: &str) -> AutomationName {
    AutomationName::new(text).unwrap()
}

/// What the pane edits of `text`.
fn read(text: &str) -> PickupSettings {
    PickupSettings::of(&parse(text).settings)
}

/// A pickup block of these values.
fn pickup(issues: &str, prompt: &str, every: &str, max: u8) -> Automation {
    Automation {
        every: Span::parse_every(every).unwrap(),
        action: Action::Pickup {
            issues: issues.to_owned(),
            prompt: prompt.to_owned(),
            max_active: PickupLimit::new(max).unwrap(),
            batch: false,
        },
    }
}

/// `automation`, a pickup, taking its issues as a batch or one by one.
fn batching(automation: Automation, batch: bool) -> Automation {
    let Action::Pickup {
        issues,
        prompt,
        max_active,
        ..
    } = automation.action
    else {
        panic!("a command")
    };
    Automation {
        every: automation.every,
        action: Action::Pickup {
            issues,
            prompt,
            max_active,
            batch,
        },
    }
}

/// `settings` with the block `block` set to `automation`.
fn with(settings: &PickupSettings, block: &str, automation: Automation) -> PickupSettings {
    let mut pickups = settings.pickups.clone();
    pickups.insert(name(block), automation);
    PickupSettings {
        pickups,
        scope: settings.scope.clone(),
    }
}

/// `settings` with its three scope lists set.
fn scoped(
    settings: &PickupSettings,
    teams: &[&str],
    projects: &[&str],
    kaneo: &[&str],
) -> PickupSettings {
    let owned = |list: &[&str]| list.iter().map(|text| (*text).to_owned()).collect();
    let mut next = settings.clone();
    next.scope.linear_teams = owned(teams);
    next.scope.linear_projects = owned(projects);
    next.scope.kaneo_projects = owned(kaneo);
    next
}

/// The lines `old` has and `new` lacks, and the reverse, blank ones left out.
fn changed(old: &str, new: &str) -> (Vec<String>, Vec<String>) {
    let missing = |from: &str, to: &str| {
        let mut left: Vec<&str> = to.lines().collect();
        from.lines()
            .filter(|line| match left.iter().position(|other| other == line) {
                Some(at) => {
                    left.remove(at);
                    false
                }
                None => !line.is_empty(),
            })
            .map(str::to_owned)
            .collect()
    };
    (missing(old, new), missing(new, old))
}

/// Writes `next` over `original` and checks that it reads back as `next` and
/// that exactly the lines `removed` went and `added` came.
fn check(original: &str, next: &PickupSettings, removed: &[&str], added: &[&str]) -> String {
    let written = edit_pickup(Some(original), next).unwrap();
    assert_eq!(&read(&written), next, "{written}");
    let (gone, came) = changed(original, &written);
    assert_eq!(
        (gone, came),
        (strings(removed), strings(added)),
        "{written}"
    );
    written
}

/// `list` as owned strings.
fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|text| (*text).to_owned()).collect()
}

#[test]
fn what_was_read_writes_back_the_same_bytes() {
    assert_eq!(edit_pickup(Some(FILE), &read(FILE)).unwrap(), FILE);
}

#[test]
fn every_key_of_a_block_is_set_changed_and_cleared_alone() {
    let was = read(FILE);
    let block =
        |issues, prompt, every, max| with(&was, "implement", pickup(issues, prompt, every, max));

    check(
        FILE,
        &block("Ready for agent", "/go", "1h", 2),
        &[r#"issues = " Ready " # as Linear spells it"#],
        &[r#"issues = "Ready for agent" # as Linear spells it"#],
    );
    check(
        FILE,
        &block("Ready", "/fix", "1h", 2),
        &[r#"prompt = "/go""#],
        &[r#"prompt = "/fix""#],
    );
    check(
        FILE,
        &block("Ready", "/go", "30m", 2),
        &[r#"every = "60m""#],
        &[r#"every = "30m""#],
    );
    let set = check(
        FILE,
        &block("Ready", "/go", "1h", 5),
        &[],
        &["max_active = 5"],
    );
    let raised = with(&read(&set), "implement", pickup("Ready", "/go", "1h", 7));
    let raised = check(&set, &raised, &["max_active = 5"], &["max_active = 7"]);
    check(&raised, &was, &["max_active = 7"], &[]);
}

#[test]
fn batch_is_written_kept_and_cleared() {
    let was = read(FILE);
    let batch = |prompt| batching(pickup("Ready", prompt, "1h", 2), true);

    let set = check(
        FILE,
        &with(&was, "implement", batch("/go")),
        &[],
        &["batch = true"],
    );
    check(
        &set,
        &with(&was, "implement", batch("/fix")),
        &[r#"prompt = "/go""#],
        &[r#"prompt = "/fix""#],
    );
    check(&set, &was, &["batch = true"], &[]);
    let noted = set.replace("batch = true", "batch = true # together");
    check(
        &noted,
        &was,
        &["batch = true # together"],
        &["batch = false # together"],
    );
    let new = with(&was, "triage", batch("/sort"));
    let written = edit_pickup(Some(FILE), &new).unwrap();
    assert_eq!(read(&written), new);
}

#[test]
fn every_scope_list_is_set_changed_and_cleared_alone() {
    let was = read(FILE);

    let changed = check(
        FILE,
        &scoped(&was, &["WEB", "API"], &[], &[]),
        &[r#"teams = ["WEB"] # ours"#],
        &[r#"teams = ["WEB", "API"] # ours"#],
    );
    check(
        &changed,
        &scoped(&was, &["API"], &[], &[]),
        &[r#"teams = ["WEB", "API"] # ours"#],
        &[r#"teams = ["API"] # ours"#],
    );
    check(
        FILE,
        &scoped(&was, &[], &[], &[]),
        &[r#"teams = ["WEB"] # ours"#],
        &[],
    );
    let projects = check(
        FILE,
        &scoped(&was, &["WEB"], &["Website"], &[]),
        &[],
        &[r#"projects = ["Website"]"#],
    );
    check(
        &projects,
        &scoped(&was, &["WEB"], &["Site"], &[]),
        &[r#"projects = ["Website"]"#],
        &[r#"projects = ["Site"]"#],
    );
    check(&projects, &was, &[r#"projects = ["Website"]"#], &[]);
    let kaneo = check(
        FILE,
        &scoped(&was, &["WEB"], &[], &["APP"]),
        &[],
        &["[kaneo]", r#"projects = ["APP"]"#],
    );
    check(
        &kaneo,
        &scoped(&was, &["WEB"], &[], &["OPS"]),
        &[r#"projects = ["APP"]"#],
        &[r#"projects = ["OPS"]"#],
    );
    check(&kaneo, &was, &[r#"projects = ["APP"]"#], &[]);
}

#[test]
fn a_block_is_added_after_the_last_automation_and_removed_with_its_comments() {
    let was = read(FILE);

    let added = check(
        FILE,
        &with(&was, "triage", pickup("Triage", "/sort", "15m", 2)),
        &[],
        &[
            "[automations.triage]",
            r#"issues = "Triage""#,
            r#"prompt = "/sort""#,
            r#"every = "15m""#,
        ],
    );
    assert!(added.find("[automations.triage]") > added.find("[automations.broken]"));
    assert!(added.find("[automations.triage]") < added.find("[scripts]"));

    let none = PickupSettings {
        pickups: std::collections::BTreeMap::new(),
        scope: was.scope.clone(),
    };
    check(
        FILE,
        &none,
        &[
            "# Picks up what is ready.",
            "[automations.implement]",
            r#"issues = " Ready " # as Linear spells it"#,
            r#"prompt = "/go""#,
            r#"every = "60m""#,
            r#"owner = "me""#,
        ],
        &[],
    );
}

#[test]
fn removing_the_first_table_keeps_the_schema_line() {
    let file = "#:schema x\n[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n";
    let written = edit_pickup(Some(file), &PickupSettings::default()).unwrap();
    assert_eq!(written.lines().next(), Some("#:schema x"));
}

#[test]
fn a_name_another_block_holds_is_refused() {
    for taken in ["audit", "broken"] {
        let next = with(&read(FILE), taken, pickup("R", "p", "1h", 2));
        assert_eq!(
            edit_pickup(Some(FILE), &next),
            Err(EditRefused::NameTaken {
                name: taken.to_owned()
            })
        );
    }
}

#[test]
fn a_new_file_holds_the_schema_line_and_reads_back() {
    let next = with(
        &scoped(&PickupSettings::default(), &["WEB"], &[], &[]),
        "implement",
        pickup("Ready", "/go", "15m", 3),
    );
    let written = edit_pickup(None, &next).unwrap();
    assert!(written.starts_with(super::super::SCHEMA_LINE));
    assert_eq!(read(&written), next);
}
