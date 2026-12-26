//! Exact bytes before and after, for what the writer must not lose.

use super::super::super::{EditRefused, RepoSettings, edit_pickup, parse};
use super::{pickup, read, scoped, with};
use crate::automation::declaration::Action;
use crate::automation::pickup::{PickupLimit, PickupSettings};

/// Writes `next` over `before`, expects exactly `after`, and that it reads
/// back as `next`.
fn golden(before: &str, next: &PickupSettings, after: &str) {
    let written = edit_pickup(Some(before), next).unwrap();
    assert_eq!(written, after);
    assert_eq!(&read(&written), next, "{written}");
}

/// `text` with the pickup `name` gone.
fn without(text: &str, name: &str) -> PickupSettings {
    let mut next = read(text);
    next.pickups.retain(|held, _| held.to_string() != name);
    next
}

/// `text` with a pickup `name` of `S`, `q` and hourly added.
fn adding(text: &str, name: &str) -> PickupSettings {
    with(&read(text), name, pickup("S", "q", "1h", 2))
}

/// `text` with its teams set.
fn teams(text: &str, teams: &[&str]) -> PickupSettings {
    scoped(&read(text), teams, &[], &[])
}

const ARRAY: &str = "[linear]\nteams = [\n  \"WEB\", # website\n  \"API\", # api\n]\n";

#[test]
fn a_comment_after_a_comma_stays_with_its_entry() {
    golden(
        ARRAY,
        &teams(ARRAY, &["WEB", "API", "OPS"]),
        "[linear]\nteams = [\n  \"WEB\", # website\n  \"API\", # api\n  \"OPS\",\n]\n",
    );
    golden(
        ARRAY,
        &teams(ARRAY, &["API"]),
        "[linear]\nteams = [\n  \"API\", # api\n]\n",
    );
    golden(
        ARRAY,
        &teams(ARRAY, &["WEB"]),
        "[linear]\nteams = [\n  \"WEB\", # website\n]\n",
    );
    golden(
        ARRAY,
        &teams(ARRAY, &["API", "WEB"]),
        "[linear]\nteams = [\n  \"API\", # api\n  \"WEB\", # website\n]\n",
    );
}

#[test]
fn a_last_entry_without_a_comma_keeps_its_comment() {
    let before = "[linear]\nteams = [\n  \"WEB\",\n  \"API\" # api\n]\n";
    golden(
        before,
        &teams(before, &["WEB", "API", "OPS"]),
        "[linear]\nteams = [\n  \"WEB\",\n  \"API\", # api\n  \"OPS\"\n]\n",
    );
    golden(
        before,
        &teams(before, &["WEB"]),
        "[linear]\nteams = [\n  \"WEB\"\n]\n",
    );
}

#[test]
fn notes_of_their_own_inside_an_array_stay() {
    let before = "[linear]\nteams = [ # ours\n  # the site\n  \"WEB\",\n  # \"OPS\", parked\n]\n";
    golden(
        before,
        &teams(before, &["WEB", "API"]),
        "[linear]\nteams = [ # ours\n  # the site\n  \"WEB\",\n  \"API\",\n  # \"OPS\", parked\n]\n",
    );
    golden(
        before,
        &teams(before, &[]),
        "[linear]\nteams = [ # ours\n  # \"OPS\", parked\n]\n",
    );
}

#[test]
fn an_entry_under_a_note_set_apart_from_it_is_not_dropped() {
    let before = "[linear]\nteams = [\n  \"WEB\",\n  # the old ones\n\n  \"API\",\n]\n";
    assert_eq!(
        edit_pickup(Some(before), &teams(before, &["WEB"])),
        Err(EditRefused::Unwritable {
            key: "linear.teams".to_owned()
        })
    );
}

const HEADED: &str = "#:schema x\n# The team's settings.\n\n\
    [automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n\n\
    [automations.b]\nissues = \"S\"\nprompt = \"q\"\nevery = \"1h\"\n";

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
        &PickupSettings::default(),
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
fn crlf_lines_stay_crlf() {
    let before = "#:schema x\r\n[automations.a]\r\nissues = \"R\"\r\nprompt = \"p\"\r\nevery = \"1h\"\r\n\r\n\
        [linear]\r\nteams = [\r\n  \"WEB\", # website\r\n]\r\n";
    let next = with(
        &scoped(&adding(before, "b"), &["WEB", "API"], &[], &["APP"]),
        "a",
        pickup("R", "one\ntwo", "1h", 2),
    );
    golden(
        before,
        &next,
        "#:schema x\r\n[automations.a]\r\nissues = \"R\"\r\nprompt = \"one\\ntwo\"\r\nevery = \"1h\"\r\n\r\n\
         [automations.b]\r\nissues = \"S\"\r\nprompt = \"q\"\r\nevery = \"1h\"\r\n\r\n\
         [linear]\r\nteams = [\r\n  \"WEB\", # website\r\n  \"API\",\r\n]\r\n\r\n\
         [kaneo]\r\nprojects = [\"APP\"]\r\n",
    );
}

const LIMIT: &str = "[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n";

#[test]
fn a_limit_put_back_to_the_default_keeps_its_notes() {
    let reset = |before: &str| {
        let mut next = read(before);
        for automation in next.pickups.values_mut() {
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
fn a_value_the_parser_didnt_read_is_never_replaced() {
    let pickups = [
        ("automations = [\"keep\"] # why\n", "automations"),
        ("[[automations]]\nx = 1\n", "automations"),
    ];
    for (before, key) in pickups {
        assert_eq!(
            edit_pickup(Some(before), &adding(before, "b")),
            Err(EditRefused::Unwritable {
                key: key.to_owned()
            }),
            "{before}"
        );
    }
    let lists = [
        ("linear = [\"keep\"] # why\n", "linear"),
        ("linear = \"x\"\n", "linear"),
        ("[[linear]]\nteams = [\"WEB\"]\n", "linear"),
        ("[linear]\nteams = \"WEB\"\n", "linear.teams"),
        ("[linear]\nteams = [\"WEB\", \"\"]\n", "linear.teams"),
        ("linear.teams = [\"WEB\", 3]\n", "linear.teams"),
    ];
    for (before, key) in lists {
        assert_eq!(
            edit_pickup(Some(before), &teams(before, &["API"])),
            Err(EditRefused::Unwritable {
                key: key.to_owned()
            }),
            "{before}"
        );
    }
}

#[test]
fn what_is_unreadable_elsewhere_doesnt_stop_another_edit() {
    let before = "[linear]\nteams = \"WEB\"\n\n[automations.a]\nissues = \"R\"\nprompt = \"p\"\nevery = \"1h\"\n";
    golden(
        before,
        &with(&read(before), "a", pickup("R", "r", "1h", 2)),
        &before.replace("prompt = \"p\"", "prompt = \"r\""),
    );
    let empty = "[linear]\nteams = []\n";
    golden(
        empty,
        &teams(empty, &["WEB"]),
        "[linear]\nteams = [\"WEB\"]\n",
    );
}

#[test]
fn a_cleared_list_leaves_the_notes_around_its_key() {
    let before = "# The team's settings.\n\nlinear.teams = [\"WEB\"] # ours\nother = 1\n";
    golden(
        before,
        &teams(before, &[]),
        "# The team's settings.\n\nother = 1\n",
    );
    let inline = "linear = { teams = [\"WEB\"], colour = \"blue\" }\n";
    golden(
        inline,
        &teams(inline, &[]),
        "linear = { colour = \"blue\" }\n",
    );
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
fn removing_the_last_entry_never_comments_out_the_bracket() {
    for before in [
        "[linear]\nteams = [\"A\", # a\n\"B\"]\n",
        "[linear]\nteams = [\"A\", # a\n\"B\",]\n",
    ] {
        let next = teams(before, &["A"]);
        let written = edit_pickup(Some(before), &next).unwrap();
        assert_eq!(&read(&written), &next, "{written}");
        assert!(written.contains("# a\n"), "{written}");
    }
    let bare = "[linear]\nteams = [\"A\", # a\n\"B\"]\n";
    golden(
        bare,
        &teams(bare, &["A"]),
        "[linear]\nteams = [\"A\" # a\n]\n",
    );
    let comma = "[linear]\nteams = [\"A\", # a\n\"B\",]\n";
    golden(
        comma,
        &teams(comma, &["A"]),
        "[linear]\nteams = [\"A\", # a\n]\n",
    );
}

#[test]
fn a_note_between_an_entry_and_its_comma_refuses_the_rebuild() {
    for before in [
        "[linear]\nteams = [\"A\" # about A\n, \"B\"]\n",
        "[linear]\nteams = [\"A\", \"B\" # about B\n,]\n",
    ] {
        assert_eq!(
            edit_pickup(Some(before), &teams(before, &["A", "B", "C"])),
            Err(EditRefused::Unwritable {
                key: "linear.teams".to_owned()
            }),
            "{before}"
        );
    }
}

/// Every setting of `text` but the pickups and the three scope lists.
fn untouched(text: &str) -> RepoSettings {
    let mut settings = parse(text).settings;
    settings
        .automations
        .retain(|_, automation| matches!(automation.action, Action::Command { .. }));
    settings.linear_teams = None;
    settings.linear_projects = None;
    settings.kaneo_projects = Vec::new();
    settings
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
        let added = edit_pickup(Some(&file), &adding(&file, "zz")).unwrap();
        let changed = edit_pickup(
            Some(&added),
            &with(&read(&added), "zz", pickup("T", "r", "2h", 5)),
        )
        .unwrap();
        let removed = edit_pickup(Some(&changed), &without(&changed, "zz")).unwrap();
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
