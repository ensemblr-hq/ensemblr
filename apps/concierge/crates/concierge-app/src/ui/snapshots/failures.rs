//! What went wrong, in the Task view (ADR 0327): a failed agent's card between
//! finished ones, closed, open and with its raw error; finished and stopped
//! agents opened in the same place; and turns that failed, folded work above
//! them. At the three widths of the visual matrix, and in the smallest window.

use std::path::Path;

use concierge_client::{Author, Entry, EntryCause, EntryKind, SetupCheck, TaskStatus};
use concierge_core::{FailureCause, Harness, TurnFailure};
use gpui_component::ThemeMode;

use super::agents::focus_by_keyboard;
use super::surfaces::{Opened, open_main_size};
use super::timeline::state_with;
use super::{calls, entry, returns, says, setup, task_id};
use crate::app::MIN_SIZE;
use crate::model::rows::Fold;
use crate::state::now_ms;

/// The widths a scene is captured at, as the visual matrix has them.
const WIDTHS: [(f32, &str); 3] = [(960., "-960"), (1440., "-1440"), (2560., "-2560")];

/// How tall the windows are.
const HEIGHT: f32 = 900.;

/// The room around a button that its keyboard ring takes, in pixels.
const RING_ROOM: f32 = 4.;

/// What Codex says of a login that ran out: long, with nothing to break it at.
const EXPIRED: &str = "Your access token could not be refreshed because your refresh token was \
revoked. Please log out and sign in again. {\"error\":\"invalid_grant\",\"error_description\":\
\"Token has been expired or revoked.\",\"request_id\":\"req_011CVqk7mM5eWm3yQfZkR2Lx011CVqk7mM5eWm3yQfZkR2Lx\"}";

/// What the middle agent of three came to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Middle {
    /// Signed out, on this Harness, here or on another Machine.
    SignedOut(Harness, bool),
    /// Its process ended.
    Crashed,
    /// It finished.
    Finished,
    /// It was stopped before it reported.
    Stopped,
}

/// How far the user opened what failed.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Extent {
    /// Not at all.
    Closed,
    /// The card, its Details closed.
    Card,
    /// The card and its Details.
    Details,
}

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Three agents started together, the middle one as told.
    Agents(Middle, Extent),
    /// The same with a sign-in to Muse Code under way.
    SigningIn,
    /// The same with the keyboard on the button probed so.
    Focused(&'static str),
    /// A turn that failed after some work, its Details open or not.
    Turn(TurnFailure, bool),
}

/// Why something failed, as `failure` with `said`, `here` or on another
/// Machine.
fn cause(failure: TurnFailure, said: &str, here: bool) -> EntryCause {
    EntryCause {
        cause: FailureCause::said(failure, said).with_status(Some(401)),
        here,
    }
}

/// What the call of the agent `call` returned: it failed as `failure` with
/// `said`, `here` or on another Machine.
fn failed(call: &str, (failure, said): (TurnFailure, &str), here: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: said.to_owned(),
        failed: true,
        refused: false,
        cause: Some(cause(failure, said, here)),
    }
}

/// The history of a turn that set three agents to work, the middle one ending
/// as `middle`.
fn agents(middle: Middle) -> Vec<(EntryKind, Option<&'static str>)> {
    let on = match middle {
        Middle::SignedOut(harness, _) => harness,
        _ => Harness::Codex,
    };
    let started = [
        ("a1", Harness::ClaudeCode, "Read the ACME contract"),
        ("a2", on, "Check the totals against the bank statement"),
        ("a3", Harness::Muse, "Draft the cover letter"),
    ];
    let mut kinds = vec![(says(Author::User, "Check March and draft a letter."), None)];
    kinds.extend(started.iter().map(|(call, _, work)| {
        let input = serde_json::json!({ "description": work, "prompt": "…" }).to_string();
        let tool = "mcp__concierge-agents__start_agent";
        (calls(call, tool, &input), None)
    }));
    kinds.extend(started.iter().map(|&(call, harness, work)| {
        let agent = EntryKind::AgentStarted {
            call: call.to_owned(),
            harness,
            model: None,
            description: work.to_owned(),
        };
        (agent, None)
    }));
    let bash = r#"{"command": "python3 totals.py invoices/march"}"#;
    kinds.push((calls("b1", "Bash", bash), Some("a2")));
    kinds.push((returns("b1", "4 812.50", false), Some("a2")));
    kinds.push((returns("a1", "ACME renews on **1 March**.", false), None));
    let ended = match middle {
        Middle::SignedOut(_, here) => Some(failed("a2", (TurnFailure::NotSignedIn, EXPIRED), here)),
        Middle::Crashed => {
            let crash = TurnFailure::Crash { exit: Some(101) };
            Some(failed("a2", (crash, "thread 'main' panicked"), true))
        }
        Middle::Finished => Some(returns("a2", "March adds up to **4 812.50**.", false)),
        Middle::Stopped => None,
    };
    kinds.extend(ended.map(|ended| (ended, None)));
    kinds.push((returns("a3", "The letter is written.", false), None));
    kinds
}

/// The history of a turn that worked and then failed as `failure`.
fn turn(failure: TurnFailure) -> Vec<(EntryKind, Option<&'static str>)> {
    let bash = r#"{"command": "ls invoices/march"}"#;
    vec![
        (says(Author::User, "What do I owe for March?"), None),
        (calls("c1", "Bash", bash), None),
        (returns("c1", "001.pdf 002.pdf", false), None),
        (
            EntryKind::Notice {
                text: format!("The turn failed: {EXPIRED}"),
                remedy: None,
                cause: Some(cause(failure, EXPIRED, true)),
            },
            None,
        ),
    ]
}

/// `kinds` as entries a few seconds apart, the first two minutes ago.
fn history(kinds: Vec<(EntryKind, Option<&'static str>)>) -> Vec<Entry> {
    let began = now_ms() - 120_000;
    (1..)
        .zip(kinds)
        .map(|(sequence, (kind, subagent))| Entry {
            at: began + sequence * 4_000,
            subagent: subagent.map(str::to_owned),
            ..entry(sequence, kind)
        })
        .collect()
}

/// The folds the user opened in `scene`. A turn's failure comes after the prompt
/// and its one call.
fn opened(scene: Scene) -> Vec<Fold<'static>> {
    let card = Fold::Call("a2".into());
    match scene {
        Scene::Agents(_, Extent::Closed) | Scene::Turn(_, false) => Vec::new(),
        Scene::Agents(_, Extent::Card) | Scene::SigningIn | Scene::Focused(_) => vec![card],
        Scene::Agents(_, Extent::Details) => vec![card, Fold::Details("a2".into())],
        Scene::Turn(_, true) => vec![Fold::Message(2)],
    }
}

/// Writes `scene`'s window, `size` large and in `mode`'s theme, to `path`.
fn render((scene, size): (Scene, (f32, f32)), mode: ThemeMode, path: &Path) {
    let signing_in: Option<SetupCheck> =
        matches!(scene, Scene::SigningIn).then(setup::muse_signing_in);
    let mut window = open_main_size(mode, size, |app, cx| {
        if let Some(check) = signing_in {
            app.setup_checked(Ok(check), cx);
        }
        app.select(Some(task_id(1)), cx);
    });
    window.cx.update(crate::ui::keyboard::bind_keys);
    let (kinds, status) = match scene {
        Scene::Agents(middle, _) => (agents(middle), TaskStatus::Idle),
        Scene::SigningIn => (
            agents(Middle::SignedOut(Harness::Muse, true)),
            TaskStatus::Idle,
        ),
        Scene::Focused(_) => (
            agents(Middle::SignedOut(Harness::Codex, true)),
            TaskStatus::Idle,
        ),
        Scene::Turn(failure, _) => {
            let message = EXPIRED.to_owned();
            (turn(failure), TaskStatus::Failed { message })
        }
    };
    window.attach_state(state_with(status), history(kinds));
    open_folds(&mut window, scene);
    if let Scene::Focused(button) = scene {
        focus_by_keyboard(&mut window, button, RING_ROOM);
    }
    window.shoot(path);
}

/// Opens what the user opened in `scene` in the Task view of `window`.
fn open_folds(window: &mut Opened, scene: Scene) {
    let main = window.main.clone();
    window.cx.update(|cx| {
        let view = main.read(cx).task_view().unwrap().clone();
        view.update(cx, |view, cx| {
            for fold in opened(scene) {
                view.toggle(fold, cx);
            }
        });
    });
    window.redraw();
}

/// The scenes at every width of the matrix, by the start of their names.
const WIDE: [(Scene, &str); 7] = [
    (
        Scene::Agents(Middle::SignedOut(Harness::Codex, true), Extent::Closed),
        "failures-agent-closed",
    ),
    (
        Scene::Agents(Middle::SignedOut(Harness::Codex, true), Extent::Card),
        "failures-agent-open",
    ),
    (
        Scene::Agents(Middle::SignedOut(Harness::Codex, true), Extent::Details),
        "failures-agent-details",
    ),
    (
        Scene::Turn(TurnFailure::NotSignedIn, false),
        "failures-turn-signed-out",
    ),
    (
        Scene::Turn(TurnFailure::RateLimit { resets_at: None }, false),
        "failures-turn-rate-limit",
    ),
    (
        Scene::Turn(TurnFailure::Other, false),
        "failures-turn-general",
    ),
    (
        Scene::Turn(TurnFailure::Other, true),
        "failures-turn-details",
    ),
];

/// A scene and the size of its window.
type Sized = (Scene, (f32, f32));

/// The scenes at one size each.
const ONCE: [(Sized, &str); 10] = [
    (
        (
            Scene::Agents(Middle::Finished, Extent::Card),
            (1440., HEIGHT),
        ),
        "failures-agent-finished-open",
    ),
    (
        (
            Scene::Agents(Middle::Stopped, Extent::Card),
            (1440., HEIGHT),
        ),
        "failures-agent-stopped-open",
    ),
    (
        (
            Scene::Agents(Middle::Crashed, Extent::Card),
            (1440., HEIGHT),
        ),
        "failures-agent-crashed",
    ),
    (
        (
            Scene::Agents(Middle::SignedOut(Harness::Pi, true), Extent::Card),
            (1440., HEIGHT),
        ),
        "failures-agent-pi",
    ),
    (
        (
            Scene::Agents(Middle::SignedOut(Harness::Codex, false), Extent::Card),
            (1440., HEIGHT),
        ),
        "failures-agent-elsewhere",
    ),
    (
        (Scene::SigningIn, (1440., HEIGHT)),
        "failures-agent-signing-in",
    ),
    (
        (Scene::Focused("recover-sign-in"), (1440., HEIGHT)),
        "failures-agent-sign-in-focus",
    ),
    (
        (
            Scene::Agents(Middle::SignedOut(Harness::Codex, true), Extent::Details),
            MIN_SIZE,
        ),
        "failures-agent-details-smallest",
    ),
    (
        (Scene::Turn(TurnFailure::Other, true), MIN_SIZE),
        "failures-turn-details-smallest",
    ),
    (
        (
            Scene::Turn(TurnFailure::ModelUnavailable, false),
            (1440., HEIGHT),
        ),
        "failures-turn-model",
    ),
];

/// Renders what failed, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_failures() {
    for (width, suffix) in WIDTHS {
        for (scene, name) in WIDE {
            let name = format!("{name}{suffix}");
            super::render_scenes(&[((scene, (width, HEIGHT)), name.as_str())], render);
        }
    }
    super::render_scenes(&ONCE, render);
}
