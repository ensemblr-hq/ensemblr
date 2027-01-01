//! Which unread messages a replay takes, and how long a turn goes unheard.

use super::turn::{Turn, taken_by};

/// `texts` as the messages `claude` hasn't read, oldest first. Returns them
/// owned.
fn unread(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

#[test]
fn a_replay_takes_the_message_it_echoes_and_those_before_it_but_none_after() {
    let unread = unread(&["first", "second", "third"]);

    assert_eq!(taken_by(&unread, "first"), Some(1));
    assert_eq!(taken_by(&unread, "second"), Some(2));
}

#[test]
fn a_replay_of_a_message_written_twice_takes_the_oldest() {
    assert_eq!(taken_by(&unread(&["yes", "yes"]), "yes"), Some(1));
}

#[test]
fn a_replay_of_merged_messages_takes_each_of_them() {
    let unread = unread(&["first", "second", "third"]);

    assert_eq!(taken_by(&unread, "first\nsecond"), Some(2));
    assert_eq!(taken_by(&unread, "first\n\nsecond\nthird"), Some(3));
}

#[test]
fn a_replay_keeps_only_messages_after_its_match() {
    let cases: [(&str, &[&str], bool); 2] =
        [("something else", &[], false), ("first", &["second"], true)];
    for (replay, expected, resent) in cases {
        let mut turn = Turn {
            unread: unread(&["first", "second"]),
            resent: true,
            ..Turn::default()
        };
        turn.replayed(replay);
        assert_eq!(turn.unread, unread(expected), "{replay}");
        assert_eq!(turn.resent, resent, "{replay}");
    }
}

#[test]
fn a_memory_prefixed_replay_takes_only_its_original_message() {
    let mut turn = Turn {
        memory_prefix: Some("snapshot\n\n".to_owned()),
        unread: unread(&["first", "second"]),
        ..Turn::default()
    };
    turn.replayed("snapshot\n\nfirst");
    assert_eq!(turn.unread, unread(&["second"]));
}
