//! Behaviour of the history's change interface.
use super::{Change, Edit, Facts, Fold, History, Measure};
use crate::model::rows::Row;
use crate::model::timeline::Timeline;
use concierge_client::{TurnOutcome, Update};
use std::collections::{HashMap, HashSet};

/// Supplies neutral file and view facts for `timeline`, borrowing `gone` and `elsewhere`.
fn facts<'a>(
    timeline: &'a Timeline,
    gone: &'a HashSet<std::path::PathBuf>,
    elsewhere: &'a HashMap<std::path::PathBuf, String>,
) -> Facts<'a> {
    Facts {
        timeline,
        gone,
        elsewhere,
        files_revision: 0,
        shared: false,
        live: false,
        working: false,
        language: 0,
    }
}
#[test]
fn a_growing_answer_measures_its_row_and_nothing_else() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Text {
        delta: "Hello".into(),
    });
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    timeline.apply(Update::Text {
        delta: " there".into(),
    });
    assert_eq!(
        history.follow(&facts(&timeline, &gone, &elsewhere)),
        Change {
            measure: Some(Measure::Row(0)),
            ..Change::default()
        }
    );
}
#[test]
fn nothing_moved_changes_nothing() {
    let timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    let now = facts(&timeline, &gone, &elsewhere);
    assert_eq!(history.follow(&now).edit, Some(Edit::Reset(0)));
    assert_eq!(history.follow(&now), Change::default());
}
#[test]
fn a_language_or_sharing_change_measures_every_row_and_resets_nothing() {
    let timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    let mut now = facts(&timeline, &gone, &elsewhere);
    history.follow(&now);
    now.language += 1;
    assert_eq!(
        history.follow(&now),
        Change {
            measure: Some(Measure::All),
            moved: true,
            edit: None
        }
    );
    now.shared = true;
    assert_eq!(
        history.follow(&now),
        Change {
            measure: Some(Measure::All),
            moved: true,
            edit: None
        }
    );
}
#[test]
fn toggling_twice_gives_the_rows_back() {
    let timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let now = facts(&timeline, &gone, &elsewhere);
    let mut history = History::default();
    history.follow(&now);
    for fold in [
        Fold::Turn(0),
        Fold::Call("call".into()),
        Fold::ReadDetails("read".into()),
        Fold::Message(0),
        Fold::Lines(0, std::path::PathBuf::from("/file").into()),
        Fold::Source(0, std::path::PathBuf::from("/file").into()),
        Fold::AllFiles(0),
    ] {
        let before = history.rows().to_vec();
        assert!(!history.toggle(fold.clone(), &now).moved);
        assert!(history.is_open(&fold));
        assert!(!history.toggle(fold.clone(), &now).moved);
        assert!(!history.is_open(&fold));
        assert_eq!(history.rows(), before);
    }
}
#[test]
fn a_fold_toggled_before_a_due_follow_ends_in_the_same_rows() {
    let mut timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut first = History::default();
    let mut second = History::default();
    first.follow(&facts(&timeline, &gone, &elsewhere));
    second.follow(&facts(&timeline, &gone, &elsewhere));
    timeline.apply(Update::Text {
        delta: "Hello".into(),
    });
    let now = facts(&timeline, &gone, &elsewhere);
    first.toggle(Fold::Message(0), &now);
    first.follow(&now);
    second.follow(&now);
    second.toggle(Fold::Message(0), &now);
    assert_eq!(first.rows(), second.rows());
    assert_eq!(first.rows(), [Row::Partial]);
}
#[test]
fn a_new_entry_replaces_only_the_rows_that_differ() {
    let mut timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    timeline.apply(Update::Text {
        delta: "Hello".into(),
    });
    assert_eq!(
        history.follow(&facts(&timeline, &gone, &elsewhere)).edit,
        Some(Edit::Splice(0..0, 1))
    );
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });
    assert_eq!(
        history.follow(&facts(&timeline, &gone, &elsewhere)).edit,
        Some(Edit::Splice(0..1, 0))
    );
}
#[test]
fn waiting_questions_end_the_history_with_their_card() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::QuestionAsked {
        prompt: concierge_client::QuestionPrompt {
            request: "q1".into(),
            questions: vec![],
        },
    });
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    assert_eq!(history.rows().last(), Some(&Row::Asking));
}
#[test]
fn an_answer_that_grew_with_another_change_is_measured_too() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Text {
        delta: "Hello".into(),
    });
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    timeline.apply(Update::Text {
        delta: " there".into(),
    });
    timeline.apply(Update::QuestionAsked {
        prompt: concierge_client::QuestionPrompt {
            request: "q1".into(),
            questions: vec![],
        },
    });
    assert_eq!(
        history.follow(&facts(&timeline, &gone, &elsewhere)),
        Change {
            edit: Some(Edit::Splice(1..1, 1)),
            measure: Some(Measure::Row(0)),
            moved: true
        }
    );
}
#[test]
fn a_file_that_went_marks_its_output_and_says_the_files_moved() {
    let mut timeline = Timeline::default();
    timeline.apply(Update::Entry {
        entry: concierge_client::Entry {
            id: concierge_client::EntryId {
                machine: "0190f0e2-6c1e-7b1a-9f00-0000000000aa".parse().unwrap(),
                sequence: 1,
            },
            at: 1,
            subagent: None,
            kind: concierge_client::EntryKind::Output {
                path: "/file".into(),
                change: concierge_core::OutputChange::Created,
                work_file: false,
            },
        },
    });
    let (mut gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    gone.insert("/file".into());
    let now = Facts {
        files_revision: 1,
        ..facts(&timeline, &gone, &elsewhere)
    };
    assert!(history.follow(&now).moved);
    assert!(matches!(history.rows().last(), Some(Row::Outputs { files, .. }) if files[0].gone));
}
#[test]
fn a_history_read_again_starts_over_and_keeps_only_the_calls_opened() {
    let mut timeline = Timeline::default();
    let (gone, elsewhere) = (HashSet::new(), HashMap::new());
    let mut history = History::default();
    history.follow(&facts(&timeline, &gone, &elsewhere));
    let folds = [
        Fold::Turn(0),
        Fold::Call("call".into()),
        Fold::ReadDetails("read".into()),
        Fold::Message(0),
        Fold::Lines(0, std::path::PathBuf::from("/file").into()),
        Fold::Source(0, std::path::PathBuf::from("/file").into()),
        Fold::AllFiles(0),
    ];
    for fold in &folds {
        history.toggle(fold.clone(), &facts(&timeline, &gone, &elsewhere));
    }
    timeline.reread(vec![], &crate::model::timeline::tests::state(None, vec![]));
    assert_eq!(
        history.follow(&facts(&timeline, &gone, &elsewhere)).edit,
        Some(Edit::Reset(0))
    );
    for fold in folds {
        assert_eq!(
            history.is_open(&fold),
            matches!(fold, Fold::Call(_) | Fold::ReadDetails(_))
        );
    }
}
