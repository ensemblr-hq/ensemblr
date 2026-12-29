//! Exact bytes before and after, for what the writer must not lose.

use super::super::super::{RepoSettings, edit_automations, parse};
use super::{pickup, read, with};
use crate::automation::AutomationName;
use crate::automation::declaration::Automation;
use crate::automation::pickup::PickupLimit;
use std::collections::BTreeMap;

/// Writes `next` over `before`, expects exactly `after`, and that it reads
/// back as `next`.
fn golden(before: &str, next: &BTreeMap<AutomationName, Automation>, after: &str) {
    let written = edit_automations(Some(before), next).unwrap();
    assert_eq!(written, after);
    assert_eq!(&read(&written), next, "{written}");
}

/// `text` with the pickup `name` gone.
fn without(text: &str, name: &str) -> BTreeMap<AutomationName, Automation> {
    let mut next = read(text);
    next.retain(|held, _| held.to_string() != name);
    next
}

/// `text` with a pickup `name` of `S`, `q` and hourly added.
fn adding(text: &str, name: &str) -> BTreeMap<AutomationName, Automation> {
    with(&read(text), name, pickup("S", "q", "1h", 2))
}

const ARRAY: &str = "[linear]\nteams = [\n  \"WEB\", # website\n  \"API\", # api\n]\n";

#[test]
fn removing_a_block_keeps_the_files_opening_comments() {
    golden(
        HEADED,
        &without(HEADED, "a"),
        "#:schema x\n# The team's settings.\n\n\
         [automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n",
    );
    golden(
        HEADED,
        &without(HEADED, "b"),
        "#:schema x\n# The team's settings.\n\n\
         [automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n",
    );
    golden(
        HEADED,
        &BTreeMap::new(),
        "#:schema x\n# The team's settings.\n",
    );
}

const NOTED: &str = "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n\
    # max_active = 5\n\n# The scripts.\n[scripts]\nsetup = \"s\"\n";

#[test]
fn a_note_closing_a_block_stays_under_it() {
    golden(
        NOTED,
        &adding(NOTED, "b"),
        "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n# max_active = 5\n\n\
         [automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n\n\
         # The scripts.\n[scripts]\nsetup = \"s\"\n",
    );
    golden(
        NOTED,
        &without(NOTED, "a"),
        "# max_active = 5\n\n# The scripts.\n[scripts]\nsetup = \"s\"\n",
    );
    let last =
        "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n# max_active = 5\n";
    golden(
        last,
        &adding(last, "b"),
        "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n# max_active = 5\n\n\
         [automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n",
    );
}

#[test]
fn a_blocks_own_comments_go_with_it_and_the_one_before_it_stays() {
    let before = "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n# closes a\n\n\
        # About b.\n[automations.b] # nightly\nissues = \"S\"\n# why q\nprompt = \"\"\"\n# not a comment\"\"\"\n\
        every = \"1h\"\n\n[scripts]\nsetup = \"s\"\n";
    golden(
        before,
        &without(before, "b"),
        "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n# closes a\n\n\
         [scripts]\nsetup = \"s\"\n",
    );
}

#[test]
fn a_limit_put_back_to_the_default_keeps_its_notes() {
    let reset = |before: &str| {
        let mut next = read(before);
        for automation in next.values_mut() {
            *automation = pickup("R", "p", "1h", PickupLimit::DEFAULT.get());
        }
        next
    };
    let inline = format!("{LIMIT}max_active = 5 # the laptop can't take more\n");
    golden(
        &inline,
        &reset(&inline),
        &format!("{LIMIT}max_active = 2 # the laptop can't take more\n"),
    );
    let leading = format!("{LIMIT}# Five is what it takes.\nmax_active = 5\n");
    golden(
        &leading,
        &reset(&leading),
        &format!("{LIMIT}# Five is what it takes.\nmax_active = 2\n"),
    );
    let bare = format!("{LIMIT}max_active = 5\n");
    golden(&bare, &reset(&bare), LIMIT);
    let spelt = format!("{LIMIT}max_active = 2\n");
    golden(&spelt, &reset(&spelt), &spelt);
}

#[test]
fn a_pickup_written_as_a_value_is_removed_and_added_in_place() {
    let before =
        "[automations]\n# About a.\na = { issues = \"R\", prompt = \"p\", every = \"1h\" }\n";
    golden(before, &without(before, "a"), "[automations]\n");
}

const DOTTED: &str = "automations.a = { issues = \"R\", prompt = \"p\", every = \"1h\" }\n";
const ROOT_KEYS: &str = "# The forge.\ngit.forge = \"none\"\nscripts.setup = \"x\"\n\
    file_include_globs = [\".env\"]\nextra = [\n  [1],\n]\n";
const NEW_B: &str = "[automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n";

#[test]
fn a_new_table_never_takes_the_root_keys_below_an_automation() {
    let header = "# The rest.\n[environment_variables]\nA = \"1\"\n";
    for (before, after) in [
        (
            format!("{DOTTED}{ROOT_KEYS}"),
            format!("{DOTTED}{ROOT_KEYS}\n{NEW_B}"),
        ),
        (
            format!("{DOTTED}{ROOT_KEYS}\n{header}"),
            format!("{DOTTED}{ROOT_KEYS}\n{NEW_B}\n{header}"),
        ),
    ] {
        golden(&before, &adding(&before, "b"), &after);
        let mut expected = parse(&before).settings;
        let added = parse(&after).settings.automations;
        expected.automations.extend(
            added
                .into_iter()
                .filter(|(name, _)| name.to_string() == "b"),
        );
        assert_eq!(parse(&after).settings, expected);
    }
}

#[test]
fn adding_changing_and_removing_a_pickup_leaves_every_other_setting() {
    let repository = include_str!("../../../../../../../../.ensemblr/settings.toml");
    let dotted = format!("{DOTTED}{ROOT_KEYS}");
    let files = [
        repository.to_owned(),
        format!("{DOTTED}{repository}"),
        dotted,
        super::FILE.to_owned(),
        ARRAY.to_owned(),
        HEADED.to_owned(),
        NOTED.to_owned(),
        LIMIT.to_owned(),
    ];
    for file in files {
        let added = edit_automations(Some(&file), &adding(&file, "zz")).unwrap();
        let changed = edit_automations(
            Some(&added),
            &with(&read(&added), "zz", pickup("T", "r", "2h", 5)),
        )
        .unwrap();
        let removed = edit_automations(Some(&changed), &without(&changed, "zz")).unwrap();
        for written in [added, changed, removed] {
            assert_eq!(untouched(&written), untouched(&file), "{written}");
        }
    }
}

#[test]
fn an_automations_table_is_neither_left_empty_nor_needed_as_a_header() {
    let only = "automations.a = { issues = \"R\", prompt = \"p\", every = \"1h\" }\nx = 1\n";
    golden(only, &without(only, "a"), "x = 1\n");
    let inline = "automations = { a = { issues = \"R\", prompt = \"p\", every = \"1h\" } }\n";
    golden(
        inline,
        &adding(inline, "b"),
        "automations = { a = { issues = \"R\", prompt = \"p\", every = \"1h\" } , \
         b = { issues = \"S\", prompt = \"q\", every = \"1h\" } }\n",
    );
}

#[test]
fn command_edits_preserve_unreadable_lists_and_comments() {
    let before = "[linear]\nteams = 42 # leave alone\n\n[automations.audit]\ncommand = 'echo hello' # shell\nevery = '1h'\n";
    let mut next = parse(before).settings.automations;
    next.get_mut(&super::name("audit")).unwrap().every =
        crate::automation::interval::Span::parse_every("2h").unwrap();
    let written = edit_automations(Some(before), &next).unwrap();
    assert_eq!(written, before.replace("every = '1h'", "every = \"2h\""));
}

const HEADED: &str = "#:schema x\n# The team's settings.\n\n\
    [automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n\n\
    [automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n";

const LIMIT: &str = "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n";

/// Every setting other than automations.
fn untouched(text: &str) -> RepoSettings {
    RepoSettings {
        automations: BTreeMap::new(),
        ..parse(text).settings
    }
}

#[test]
fn command_timeout_reset_preserves_notes() {
    let base = "[automations.audit]\ncommand = 'echo hello'\nevery = '1h'\n";
    for suffix in ["timeout = '20m'\n", "timeout = '20m' # budget\n"] {
        let before = format!("{base}{suffix}");
        let next = parse(&before.replace("20m", "10m")).settings.automations;
        let expected = if suffix.contains('#') {
            before.replace("'20m'", "\"10m\"")
        } else {
            base.to_owned()
        };
        golden(&before, &next, &expected);
    }
}

#[test]
fn unreadable_names_and_kind_swaps_are_refused() {
    let before = "[automations.audit]\ncommand = 'echo hello'\nevery = '1h'\n";
    let next = with(&read(before), "audit", pickup("Ready", "/go", "1h", 2));
    assert!(matches!(
        edit_automations(Some(before), &next),
        Err(super::super::super::EditRefused::Unwritable { .. })
    ));
    let unreadable = before.replace("command = 'echo hello'", "command = 42");
    assert!(matches!(
        edit_automations(Some(&unreadable), &next),
        Err(super::super::super::EditRefused::NameTaken { .. })
    ));
}

#[test]
fn new_commands_omit_default_timeout_and_keep_the_schema() {
    let next = read("[automations.audit]\ncommand = 'echo hello'\nevery = '1h'\n");
    let written = edit_automations(None, &next).unwrap();
    assert!(written.starts_with(super::super::super::SCHEMA_LINE));
    assert!(!written.contains("timeout"));
    assert_eq!(read(&written), next);
}

#[test]
fn crlf_command_values_preserve_shell_bytes() {
    let before = "[automations.audit]\r\ncommand = 'echo hello'\r\nevery = '1h'\r\n";
    let mut next = read(before);
    if let crate::automation::declaration::Action::Command { command, .. } =
        &mut next.get_mut(&super::name("audit")).unwrap().action
    {
        *command = "echo first\necho second".to_owned();
    }
    let written = edit_automations(Some(before), &next).unwrap();
    assert_eq!(
        written.matches('\n').count(),
        written.matches("\r\n").count()
    );
    assert_eq!(read(&written), next);
}
