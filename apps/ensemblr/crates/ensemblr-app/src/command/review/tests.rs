//! The review command table, its actions and where they can run.

use std::collections::BTreeSet;

use ensemblr_core::review::pr::PrPill;

use super::{ACTIONS, COMMANDS, Facts, ReviewCommand, ReviewReason, availability};
use crate::command::tests::contexts;
use crate::command::{Availability, CommandId, Ctx, DisabledReason};
use crate::strings::review::label;

#[test]
fn the_pull_request_commands_follow_its_pill() {
    let contexts = contexts();
    let selected = &contexts[3].1;
    let with = |pr: Option<PrPill>, files: Option<u32>| Ctx {
        review: Facts { pr, files },
        ..selected.clone()
    };
    let why = |reason| Availability::Disabled(DisabledReason::Review(reason));
    let draft = with(Some(PrPill::Draft), Some(3));
    assert!(availability(ReviewCommand::MarkPrReady, &draft).is_live());
    assert_eq!(
        availability(ReviewCommand::MergePr, &draft),
        why(ReviewReason::Draft)
    );
    let ready = with(Some(PrPill::Ready), Some(3));
    assert!(availability(ReviewCommand::MergePr, &ready).is_live());
    assert_eq!(
        availability(ReviewCommand::MarkPrReady, &ready),
        why(ReviewReason::NotDraft)
    );
    assert_eq!(
        availability(ReviewCommand::FixErrors, &ready),
        why(ReviewReason::NoFailingChecks)
    );
    assert_eq!(
        availability(ReviewCommand::CreateDraftPr, &ready),
        why(ReviewReason::PullRequestOpen)
    );
    let failing = with(Some(PrPill::Failing), Some(3));
    assert!(availability(ReviewCommand::FixErrors, &failing).is_live());
    let merged = with(Some(PrPill::Merged), Some(3));
    assert_eq!(
        availability(ReviewCommand::MergePr, &merged),
        why(ReviewReason::NotOpen)
    );
    assert!(availability(ReviewCommand::CreateDraftPr, &merged).is_live());
    let none = with(None, Some(0));
    assert_eq!(
        availability(ReviewCommand::MergePr, &none),
        why(ReviewReason::NoPullRequest)
    );
    for command in [
        ReviewCommand::DiscardAllUncommitted,
        ReviewCommand::NextFile,
        ReviewCommand::PreviousFile,
    ] {
        assert_eq!(availability(command, &none), why(ReviewReason::NoChanges));
    }
}

#[test]
fn the_toggles_are_live_wherever_the_window_is_open() {
    let contexts = contexts();
    let (nothing, no_window) = (&contexts[4].1, &contexts[0].1);
    assert!(availability(ReviewCommand::ToggleSplit, nothing).is_live());
    assert!(!availability(ReviewCommand::ToggleSplit, no_window).is_live());
    assert!(!availability(ReviewCommand::PushBranch, nothing).is_live());
}

#[test]
fn every_command_is_in_the_table_once_with_its_action_and_words() {
    let listed: BTreeSet<CommandId> = COMMANDS.iter().map(|command| command.id).collect();
    let acted: BTreeSet<CommandId> = ACTIONS
        .iter()
        .map(|(command, _)| CommandId::Review(*command))
        .collect();

    let every: BTreeSet<CommandId> = ReviewCommand::ALL.map(CommandId::Review).into();

    assert_eq!(listed.len(), COMMANDS.len());
    assert_eq!(listed, acted);
    assert_eq!(listed, every);
    for (command, _) in ACTIONS {
        assert!(
            !label(command).trim().is_empty(),
            "{command:?} has no label"
        );
    }
}

#[test]
fn diff_navigation_shares_a_menu_group_and_palette() {
    use crate::command::MenuPlace;
    use crate::model::palette;

    for command in [
        ReviewCommand::NextChange,
        ReviewCommand::PreviousChange,
        ReviewCommand::NextFile,
        ReviewCommand::PreviousFile,
    ] {
        let id = CommandId::Review(command);
        let listed = COMMANDS.iter().find(|listed| listed.id == id).unwrap();
        assert_eq!(listed.places, &[(MenuPlace::View, super::VIEW_DIFF)]);
        assert!(palette::commands().any(|item| item == id));
    }
}
