//! The Automations section of Repository → Scripts (ADR 0250, PS-424), one
//! scene per state a Project's list can be in: automations off and on,
//! one whose command changed, one failing on its fetch, Run now refused
//! while the Project is busy, and the log panel over a truncated log. The
//! list comes through the store as the daemon pushes it, the log panel
//! through the section's `Fixture`; every time is read off the frozen clock,
//! so a scene renders the same twice.

use ensemblr_client::{
    AutomationList, AutomationRunView, AutomationView, RunOutcome, WorkspacesEvent,
};
use ensemblr_core::automation::declaration::Action;
use ensemblr_core::automation::interval::{Cause, Span};
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::{AutomationName, AutomationRunId};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::Chromes;
use super::chat::fixtures::NOW;
use super::fixtures::crowded;
use super::repo_settings::{PROJECT, framed_with, on_workspace};
use super::surface::{Act, Surface};
use crate::model::automations::{LogState, OpenLog};
use crate::model::settings::Pane;
use crate::model::workspaces::testing::project_id;
use crate::state::app::Feed;
use crate::state::repo_settings::Merge;

/// How long the pointer rests on Run now before its tip shows.
const REST: u64 = 600;

/// The probe the section is scrolled to.
const SECTION: &str = "automations-section";

/// The pane that scrolls.
const PANE: &str = "settings-pane";

/// Every Automations scene, each opened the way a person gets there: the
/// Scripts page scrolled until the section starts the window.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, build, act: Option<Act>| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act,
    };
    let scrolled: Option<Act> = Some(|d| d.scroll_to_top(SECTION, PANE));
    vec![
        scene("automations-empty", empty, scrolled),
        scene("automations-loading", loading, scrolled),
        scene("automations-list", list, scrolled),
        scene("automations-changed", changed, scrolled),
        scene(
            "automations-failing",
            failing,
            Some(|d| d.scroll_to_top("automation-notices", PANE)),
        ),
        scene(
            "automations-run-now-busy",
            busy,
            Some(|d| {
                d.scroll_to_top(SECTION, PANE);
                d.move_onto("automation-run-0");
                d.wait(REST);
            }),
        ),
        scene("automations-log-truncated", log_truncated, scrolled),
    ]
}

/// The name `name`, which the fixtures spell right.
#[expect(clippy::expect_used, reason = "a fixture spells its values right")]
fn named(name: &str) -> AutomationName {
    AutomationName::new(name).expect("a valid automation name")
}

/// A run of `automation` that `outcome` says how it ended, `ago_ms` before
/// the frozen clock.
fn run(
    n: u128,
    automation: &str,
    outcome: RunOutcome,
    exit_code: Option<i32>,
    reason: Option<&str>,
    ago_ms: i64,
) -> AutomationRunView {
    let ended = NOW - ago_ms;
    AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::from_u128(n)),
        automation: named(automation),
        cause: Cause::Interval,
        outcome,
        queued_at: ended - 200_000,
        started_at: Some(ended - 190_000),
        ended_at: Some(ended),
        exit_code,
        reason: reason.map(str::to_owned),
        pickup: None,
    }
}

/// An automation of `name` running `command` every `every`, in `state`.
#[expect(clippy::expect_used, reason = "a fixture spells its values right")]
fn automation(name: &str, command: &str, every: &str, state: AutomationState) -> AutomationView {
    AutomationView {
        name: named(name),
        action: Action::Command {
            command: command.to_owned(),
            timeout: Span::parse("1h").expect("a valid timeout"),
        },
        every: Span::parse_every(every).expect("a valid interval"),
        state,
        enabled_at: None,
        last_fired_at: None,
        next_due_at: None,
        latest: None,
        pickup: None,
    }
}

/// An automation that is on: enabled a day ago, due `due_in_ms` from the
/// frozen clock, its latest run `latest`.
fn on(
    name: &str,
    command: &str,
    every: &str,
    due_in_ms: i64,
    latest: AutomationRunView,
) -> AutomationView {
    AutomationView {
        enabled_at: Some(NOW - 86_400_000),
        last_fired_at: latest.ended_at,
        next_due_at: Some(NOW + due_in_ms),
        latest: Some(latest),
        ..automation(name, command, every, AutomationState::On)
    }
}

/// The off automation: declared, never turned on, never ran.
fn off() -> AutomationView {
    automation(
        "dependency-audit",
        "nix develop -c cargo deny check advisories licenses bans sources",
        "24h",
        AutomationState::Off,
    )
}

/// The on automation: a nightly test sweep whose latest run succeeded.
fn sweep() -> AutomationView {
    on(
        "test-sweep",
        "nix develop -c cargo nextest run --workspace --no-fail-fast",
        "15m",
        11 * 60_000,
        run(
            1,
            "test-sweep",
            RunOutcome::Succeeded,
            Some(0),
            None,
            4 * 60_000,
        ),
    )
}

/// The Project's list with `automations`, idle or `busy`, and
/// `fetch_error`.
fn project_list(
    automations: Vec<AutomationView>,
    busy: bool,
    fetch_error: Option<&str>,
) -> AutomationList {
    AutomationList {
        project: project_id(PROJECT),
        automations,
        busy,
        fetch_error: fetch_error.map(str::to_owned),
        active_pickups: 0,
    }
}

/// The Scripts page of the Project with `shown` pushed to the store, and
/// `log` open on the section.
fn scripts(
    shown: AutomationList,
    log: Option<OpenLog>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = crowded();
    app.fold(Feed::Event(WorkspacesEvent::AutomationsChanged(shown)));
    framed_with(
        log,
        Pane::RepoScripts,
        app,
        on_workspace(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// A Project that declares no automation.
fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = project_list(Vec::new(), false, None);
    scripts(shown, None, chrome, window, cx)
}

/// The section before the daemon has answered with the Project's list.
fn loading(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    framed_with(
        None,
        Pane::RepoScripts,
        crowded(),
        on_workspace(),
        Merge::Idle,
        chrome,
        window,
        cx,
    )
}

/// One automation off and one on, due in eleven minutes, its latest run
/// succeeded four minutes ago.
fn list(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = project_list(vec![off(), sweep()], false, None);
    scripts(shown, None, chrome, window, cx)
}

/// An automation whose declared command is not the one turned on, with its
/// reason, over one that is on.
fn changed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let stale = AutomationView {
        enabled_at: Some(NOW - 3 * 86_400_000),
        ..automation(
            "release-notes",
            "nix develop -c just release-check && git log --oneline --no-merges \
             v0.9.0..HEAD > target/release-notes.txt",
            "6h",
            AutomationState::Changed,
        )
    };
    let shown = project_list(vec![stale, sweep()], false, None);
    scripts(shown, None, chrome, window, cx)
}

/// An automation failing since its checkout could not be fetched, with the
/// reason the daemon gave, over one that is on.
fn failing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let reason = "could not fetch origin: ssh: connect to host github.com port 22: Network is \
                  unreachable";
    let broken = AutomationView {
        enabled_at: Some(NOW - 86_400_000),
        next_due_at: Some(NOW + 9 * 60_000),
        latest: Some(run(
            2,
            "dependency-audit",
            RunOutcome::FetchFailed,
            None,
            Some(reason),
            6 * 60_000,
        )),
        ..automation(
            "dependency-audit",
            "nix develop -c cargo deny check advisories licenses bans sources",
            "24h",
            AutomationState::Failing,
        )
    };
    let shown = project_list(vec![broken, sweep()], false, Some(reason));
    scripts(shown, None, chrome, window, cx)
}

/// An on automation while the Project has a run going: Run now is off,
/// with its reason in the tip the pointer rests on.
fn busy(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let shown = project_list(vec![sweep(), off()], true, None);
    scripts(shown, None, chrome, window, cx)
}

/// The log of a failed run, cut to its end, with a long line among its
/// short ones.
fn log_truncated(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let failed = on(
        "test-sweep",
        "nix develop -c cargo nextest run --workspace --no-fail-fast",
        "15m",
        11 * 60_000,
        run(
            3,
            "test-sweep",
            RunOutcome::Failed,
            Some(101),
            None,
            4 * 60_000,
        ),
    );
    let mut lines: Vec<String> = (18..=34)
        .map(|n| {
            format!(
                "        PASS [   0.{n:03}s] ensemblr-core automation::interval::tests::case_{n}"
            )
        })
        .collect();
    lines.push(
        "        FAIL [   0.412s] ensemblr-daemon automation::engine::tests::a_run_that_outlives_its_timeout_is_cancelled_and_says_so_in_its_outcome"
            .to_owned(),
    );
    lines.push("error: test run failed".to_owned());
    let open = OpenLog {
        automation: named("test-sweep"),
        state: LogState::Shown {
            text: lines.join("\n"),
            truncated: true,
        },
    };
    let shown = project_list(vec![failed], false, None);
    scripts(shown, Some(open), chrome, window, cx)
}
