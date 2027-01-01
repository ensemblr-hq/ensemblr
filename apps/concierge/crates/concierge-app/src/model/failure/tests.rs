//! What each failure's row says and offers.

use concierge_client::EntryCause;
use concierge_core::{CancelledBy, FailureCause, Harness, Limit, TurnFailure};
use ensemblr_ui::timeline::{ChoiceStyle, Failure, SLOT_ID};

use super::{Around, FailedTurn, SignIn, ToolResult, Way, agent, turn};

/// What a Harness says of a login that ran out.
const EXPIRED: &str = "OAuth token refresh failed: invalid_grant";

/// Every failure a turn can end in, but the user's own stop.
const FAILURES: [TurnFailure; 14] = [
    TurnFailure::NotSignedIn,
    TurnFailure::RateLimit { resets_at: None },
    TurnFailure::Billing,
    TurnFailure::Refusal,
    TurnFailure::AccountBlocked,
    TurnFailure::ProviderUnavailable,
    TurnFailure::InvalidRequest,
    TurnFailure::ModelUnavailable,
    TurnFailure::ContextFull,
    TurnFailure::LimitReached {
        limit: Limit::Output,
    },
    TurnFailure::Cancelled {
        by: CancelledBy::Harness,
    },
    TurnFailure::Crash { exit: Some(1) },
    TurnFailure::Disconnected,
    TurnFailure::Other,
];

/// The newest failure on `harness`, whose sign-in nobody has started.
const fn around(harness: Harness) -> Around {
    Around {
        harness,
        sign_in: SignIn::Needed,
        details: false,
        picked_up: false,
        writes: true,
    }
}

/// `failure`, of which the Harness said `said`, on this Machine or not.
fn cause(failure: TurnFailure, said: &str, here: bool) -> EntryCause {
    EntryCause {
        cause: FailureCause::said(failure, said),
        here,
    }
}

/// A turn that ended in `failure` with `said`, on this Machine or not.
fn failed(failure: TurnFailure, said: &str, here: bool) -> FailedTurn {
    FailedTurn {
        message: said.to_owned(),
        cause: cause(failure, said, here),
    }
}

/// What the call that set an agent to work returned when it failed with
/// `output`, because of `cause`.
fn returned(output: &str, cause: Option<EntryCause>) -> ToolResult {
    ToolResult {
        output: output.to_owned(),
        failed: true,
        refused: false,
        cause,
    }
}

/// The ids of the buttons `row` shows, in order.
fn offers(row: &Failure) -> Vec<&str> {
    row.recoveries.iter().map(|way| way.id.as_ref()).collect()
}

/// What `row` says under its sentence.
fn next(row: &Failure) -> &str {
    row.next.as_deref().unwrap_or_default()
}

#[test]
fn a_turn_offers_what_its_failure_earns_and_keeps_the_raw_error_closed() {
    let _serial = ensemblr_lang::serial();
    for failure in FAILURES {
        let row = turn(
            &failed(failure, "raw words", true),
            around(Harness::ClaudeCode),
        );
        let expected: &[&str] = match failure {
            TurnFailure::NotSignedIn => &["sign-in"],
            TurnFailure::RateLimit { .. }
            | TurnFailure::Billing
            | TurnFailure::LimitReached { .. }
            | TurnFailure::Cancelled { .. } => &["continue"],
            TurnFailure::ProviderUnavailable => &["status-page"],
            TurnFailure::ModelUnavailable => &["switch-model"],
            TurnFailure::ContextFull => &["new-chat"],
            TurnFailure::Crash { .. } => &["diagnostics"],
            _ => &[],
        };

        assert_eq!(offers(&row), expected, "{failure:?}");
        assert!(row.title.contains("Claude"), "{failure:?}: {}", row.title);
        assert!(!row.title.contains("raw words") && !next(&row).contains("raw words"));
        let detail = row.detail.unwrap();
        assert_eq!(detail.text, ["raw words"]);
        assert!(!detail.open);
        assert!(
            row.recoveries
                .iter()
                .all(|way| way.style == ChoiceStyle::Primary)
        );
    }
}

#[test]
fn an_agent_offers_only_what_works_from_its_card() {
    let _serial = ensemblr_lang::serial();
    for failure in FAILURES {
        let result = returned("raw words", Some(cause(failure, "raw words", true)));

        let row = agent(&result, around(Harness::Codex));

        let expected: &[&str] = match failure {
            TurnFailure::NotSignedIn => &["sign-in"],
            TurnFailure::ProviderUnavailable => &["status-page"],
            TurnFailure::Crash { .. } => &["diagnostics"],
            _ => &[],
        };
        assert_eq!(offers(&row), expected, "{failure:?}");
        assert!(row.title.contains("Codex"), "{failure:?}: {}", row.title);
        assert_eq!(row.detail.unwrap().text, ["raw words"]);
    }
}

#[test]
fn an_agent_of_the_harnesss_own_says_the_general_sentence_over_its_raw_error() {
    let _serial = ensemblr_lang::serial();

    let row = agent(&returned("exit 1", None), around(Harness::ClaudeCode));

    assert_eq!(row.title, "Claude Code stopped with an error.");
    assert_eq!(row.detail.unwrap().text, ["exit 1"]);
    assert_eq!(row.recoveries, []);
}

#[test]
fn pi_gets_its_command_and_no_button() {
    let _serial = ensemblr_lang::serial();
    let (not_signed_in, pi) = (TurnFailure::NotSignedIn, around(Harness::Pi));

    let of_turn = turn(&failed(not_signed_in, EXPIRED, true), pi);
    let of_agent = agent(
        &returned(EXPIRED, Some(cause(not_signed_in, EXPIRED, true))),
        pi,
    );

    for row in [of_turn, of_agent] {
        assert_eq!(row.command.as_deref(), Some("pi"));
        assert!(next(&row).contains("/login"), "{}", next(&row));
        assert_eq!(row.recoveries, []);
    }
}

#[test]
fn a_sign_in_lost_on_another_machine_says_where_to_sign_in() {
    let _serial = ensemblr_lang::serial();
    for harness in Harness::ALL {
        let gone = TurnFailure::NotSignedIn;
        let of_turn = turn(&failed(gone, EXPIRED, false), around(harness));
        let of_agent = agent(
            &returned(EXPIRED, Some(cause(gone, EXPIRED, false))),
            around(harness),
        );

        for row in [of_turn, of_agent] {
            assert_eq!(
                next(&row),
                format!("Sign in to {harness} on the Machine this ran on.")
            );
            assert_eq!(row.recoveries, []);
            assert_eq!(row.command, None);
        }
    }
}

#[test]
fn a_sign_in_under_way_takes_the_buttons_place_and_one_that_worked_ends_it() {
    let _serial = ensemblr_lang::serial();
    let lost = failed(TurnFailure::NotSignedIn, EXPIRED, true);
    let lost_agent = returned(
        EXPIRED,
        Some(cause(TurnFailure::NotSignedIn, EXPIRED, true)),
    );
    let now = |sign_in| Around {
        sign_in,
        ..around(Harness::Codex)
    };

    assert_eq!(offers(&turn(&lost, now(SignIn::Shown))), [SLOT_ID]);
    assert_eq!(offers(&agent(&lost_agent, now(SignIn::Shown))), [SLOT_ID]);

    let (of_turn, of_agent) = (
        turn(&lost, now(SignIn::Done)),
        agent(&lost_agent, now(SignIn::Done)),
    );
    assert_eq!(of_turn.recoveries, []);
    assert_eq!(next(&of_turn), "Send your message again.");
    assert_eq!(of_agent.recoveries, []);
    assert_eq!(next(&of_agent), "You can ask for this work again.");
}

#[test]
fn a_turn_the_user_picked_up_offers_no_continue() {
    let _serial = ensemblr_lang::serial();
    let limited = failed(
        TurnFailure::RateLimit { resets_at: None },
        "429 Too Many Requests",
        true,
    );
    let later = Around {
        picked_up: true,
        ..around(Harness::ClaudeCode)
    };

    assert_eq!(offers(&turn(&limited, later)), Vec::<&str>::new());
}

#[test]
fn a_turn_the_user_picked_up_offers_no_sign_in_but_an_agent_still_does() {
    let _serial = ensemblr_lang::serial();
    let later = Around {
        picked_up: true,
        ..around(Harness::Codex)
    };
    let lost = cause(TurnFailure::NotSignedIn, EXPIRED, true);

    let of_turn = turn(&failed(TurnFailure::NotSignedIn, EXPIRED, true), later);
    let of_agent = agent(&returned(EXPIRED, Some(lost)), later);

    assert_eq!(offers(&of_turn), Vec::<&str>::new());
    assert_eq!(next(&of_turn), "Send your message again.");
    assert_eq!(offers(&of_agent), ["sign-in"]);
}

#[test]
fn nothing_is_offered_that_this_machine_cannot_do() {
    let _serial = ensemblr_lang::serial();
    let gone = Around {
        sign_in: SignIn::Unavailable,
        writes: false,
        ..around(Harness::Codex)
    };
    for failure in [
        TurnFailure::NotSignedIn,
        TurnFailure::RateLimit { resets_at: None },
        TurnFailure::ModelUnavailable,
    ] {
        let row = turn(&failed(failure, "it said", true), gone);
        assert_eq!(offers(&row), Vec::<&str>::new(), "{failure:?}");
        assert_eq!(row.next, None, "{failure:?}");
    }

    let lost = cause(TurnFailure::NotSignedIn, EXPIRED, true);
    for harness in [Harness::Codex, Harness::Pi] {
        let row = agent(
            &returned(EXPIRED, Some(lost.clone())),
            Around { harness, ..gone },
        );
        assert_eq!(offers(&row), Vec::<&str>::new());
        assert_eq!((row.next, row.command), (None, None));
    }
}

#[test]
fn a_failure_concierge_worded_itself_shows_its_words_and_no_details() {
    let _serial = ensemblr_lang::serial();
    let said = "Claude Code is too old. Update it, then send your message again.";
    let own = EntryCause {
        cause: FailureCause::bare(TurnFailure::Other),
        here: true,
    };
    let of_turn = turn(
        &FailedTurn {
            message: said.to_owned(),
            cause: own.clone(),
        },
        around(Harness::ClaudeCode),
    );
    let of_agent = agent(&returned(said, Some(own)), around(Harness::ClaudeCode));

    for row in [of_turn, of_agent] {
        assert_eq!(next(&row), said);
        assert_eq!(row.detail, None);
    }
}

#[test]
fn every_way_on_has_an_id_of_its_own() {
    for way in Way::ALL {
        assert_eq!(Way::of_id(way.id()), Some(way));
    }
}

#[test]
fn a_status_without_words_is_behind_details_too() {
    let _serial = ensemblr_lang::serial();
    let overloaded = FailedTurn {
        message: "Claude stopped with an error.".to_owned(),
        cause: EntryCause {
            cause: FailureCause::bare(TurnFailure::ProviderUnavailable).with_status(Some(529)),
            here: true,
        },
    };

    let detail = turn(&overloaded, around(Harness::ClaudeCode))
        .detail
        .unwrap();

    assert_eq!(detail.text, Vec::<String>::new());
    assert_eq!(detail.status.as_deref(), Some("HTTP 529"));
}
