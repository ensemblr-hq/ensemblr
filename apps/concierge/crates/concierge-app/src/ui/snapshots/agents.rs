//! Agents a Task starts on other Harnesses (ADR 0326), in the states a person
//! should look at: one at work, one still starting, one done, one failed and
//! one stopped, a finished turn with an answer opened, and the prompt and the
//! Questions that name the agent that asks.

use std::path::Path;
use std::time::Duration;

use concierge_client::{
    Author, Entry, EntryKind, HarnessModels, ModelOption, PermissionPrompt, PromptAgent, Question,
    QuestionOption, QuestionPrompt, RunningSubagent, TaskState, TaskStatus, Update,
};
use concierge_core::{AskReason, Harness};
use gpui::{Keystroke, px, size};
use gpui_component::ThemeMode;
use image::RgbaImage;

use super::surfaces::{Opened, open_main};
use super::timeline::{state_with, task};
use super::{
    calls, entry, headless_app, install_dictation, open_main_window, projects, returns, says,
    task_id,
};
use crate::app::MIN_SIZE;
use crate::model::harness::ModelLists;
use crate::model::rows::Fold;
use crate::state::now_ms;
use crate::state::task::TaskFeed;

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Five agents started together, each in another state.
    Working,
    /// The same with long descriptions, in the smallest window.
    WorkingLong,
    /// The turn over, with one agent's answer opened.
    Done,
    /// A permission prompt of an agent on Codex.
    Prompt,
    /// That prompt in the smallest window.
    PromptLong,
    /// Questions of an agent on Muse Code.
    Questions,
}

impl Scene {
    /// The window's width and height.
    const fn size(self) -> (f32, f32) {
        match self {
            Self::WorkingLong | Self::PromptLong => MIN_SIZE,
            _ => (1280., 1000.),
        }
    }

    /// The calls whose agents are at work.
    const fn running(self) -> &'static [&'static str] {
        match self {
            Self::Done => &[],
            _ => &["a1", "a2"],
        }
    }

    /// The calls whose cards are open.
    const fn opened(self) -> &'static [&'static str] {
        match self {
            Self::Working => &["a1", "a2"],
            Self::WorkingLong => &["a2"],
            Self::Done => &["a3"],
            Self::Prompt | Self::PromptLong | Self::Questions => &[],
        }
    }

    /// Where the Task is.
    const fn status(self) -> TaskStatus {
        match self {
            Self::Working | Self::WorkingLong => TaskStatus::Working,
            Self::Done => TaskStatus::Idle,
            Self::Prompt | Self::PromptLong | Self::Questions => TaskStatus::AwaitingApproval,
        }
    }

    /// A few words on the work of the agent that asks.
    const fn work(self) -> &'static str {
        match self {
            Self::WorkingLong | Self::PromptLong => {
                "Compare the renewal terms of the three vendor contracts with last year's"
            }
            _ => "Check the totals",
        }
    }
}

/// An agent the sample history starts: the call, its Harness, its model and
/// a few words on its work.
type Started = (&'static str, Harness, Option<&'static str>, &'static str);

/// The five agents, the first on `work`.
const fn agents(work: &'static str) -> [Started; 5] {
    [
        ("a1", Harness::Codex, Some("gpt-6.3-astra"), work),
        ("a2", Harness::Muse, None, "Draft the cover letter"),
        (
            "a3",
            Harness::ClaudeCode,
            Some("sonnet"),
            "Read the ACME contract",
        ),
        (
            "a4",
            Harness::Pi,
            Some("mistral/large"),
            "Read the Initech contract",
        ),
        ("a5", Harness::Codex, None, "Read the Globex contract"),
    ]
}

/// The sample history of `scene`, timed back from now so that its clocks
/// read sensibly.
fn history(scene: Scene) -> Vec<Entry> {
    let began = now_ms() - 140_000;
    let agents = agents(scene.work());
    let asked = "Check the vendor contracts and draft a letter to my accountant.";
    let plan = "I'll split this between agents that suit each part.";
    let mut kinds = vec![
        (0, says(Author::User, asked), None),
        (3, says(Author::Claude, plan), None),
    ];
    kinds.extend(agents.iter().map(|(call, _, _, description)| {
        let input = serde_json::json!({ "description": description, "prompt": "…" });
        let tool = "mcp__concierge-agents__start_agent";
        (5, calls(call, tool, &input.to_string()), None)
    }));
    kinds.extend(agents.iter().map(|&(call, harness, model, description)| {
        let started = EntryKind::AgentStarted {
            call: call.to_owned(),
            harness,
            model: model.map(str::to_owned),
            description: description.to_owned(),
        };
        (6, started, None)
    }));
    kinds.extend(steps());
    if matches!(scene, Scene::Done) {
        let (totals, letter) = ("March adds up to 4812.50.", "The letter is written.");
        kinds.push((61, returns("a1", totals, false), None));
        kinds.push((75, returns("a2", letter, false), None));
        let said = "ACME renews first, on 1 March. The letter is in your Folder.";
        kinds.push((90, says(Author::Claude, said), None));
    }
    (1..)
        .zip(kinds)
        .map(|(sequence, (seconds, kind, subagent))| Entry {
            at: began + seconds * 1_000,
            subagent: subagent.map(str::to_owned),
            ..entry(sequence, kind)
        })
        .collect()
}

/// What the agents did: seconds after the start, the entry, and the call of
/// the agent it is part of.
fn steps() -> Vec<(u64, EntryKind, Option<&'static str>)> {
    let totals = r#"{"command": "python3 totals.py invoices/march"}"#;
    vec![
        (
            9,
            says(Author::Claude, "Adding up the March invoices first."),
            Some("a1"),
        ),
        (11, calls("b1", "Bash", totals), Some("a1")),
        (14, returns("b1", "4 812.50", false), Some("a1")),
        (
            15,
            calls("r1", "Read", r#"{"file_path": "contracts/acme.pdf"}"#),
            Some("a3"),
        ),
        (17, returns("r1", "ok", false), Some("a3")),
        (
            20,
            calls("r2", "Read", r#"{"file_path": "contracts/globex.pdf"}"#),
            Some("a5"),
        ),
        (
            31,
            returns(
                "a4",
                "Pi stopped before it was done. (It ran out of credit.)",
                true,
            ),
            None,
        ),
        (
            38,
            returns(
                "a3",
                "ACME renews on **1 March 2027** and needs 60 days' notice.",
                false,
            ),
            None,
        ),
        (
            44,
            calls("r3", "Read", r#"{"file_path": "invoices/march/007.pdf"}"#),
            Some("a1"),
        ),
    ]
}

/// The agent under the call `call` on `harness`, doing `work`, as a prompt
/// names it.
fn asker(call: &str, harness: Harness, work: &str) -> PromptAgent {
    PromptAgent {
        call: call.to_owned(),
        description: Some(work.to_owned()),
        harness,
    }
}

/// The prompt of the agent on Codex in `scene`.
fn prompt(scene: Scene) -> PermissionPrompt {
    PermissionPrompt {
        request: "agent-1/7".to_owned(),
        tool: "Bash".to_owned(),
        display_name: None,
        description: Some("Download the exchange rates".to_owned()),
        input: r#"{"command": "curl https://rates.example.com/2026-03.csv"}"#.to_owned(),
        reason: None,
        blocked_path: None,
        why: AskReason::ApprovalMode,
        trigger: None,
        allow_for_task: None,
        agent: Some(asker("a1", Harness::Codex, scene.work())),
    }
}

/// The Question of the agent on Muse Code.
fn questions() -> QuestionPrompt {
    let option = |label: &str, description: &str| QuestionOption {
        label: label.to_owned(),
        description: description.to_owned(),
        preview: None,
        recommended: false,
    };
    QuestionPrompt {
        request: "agent-2/3".to_owned(),
        questions: vec![Question {
            question: "Should the letter be formal?".to_owned(),
            header: "Tone".to_owned(),
            multi_select: false,
            options: vec![
                option("Formal", "Opens with Dear and closes with Yours sincerely"),
                option("Friendly", "First names, as in your last letter"),
            ],
        }],
        agent: Some(asker("a2", Harness::Muse, "Draft the cover letter")),
    }
}

/// The models this Machine's Codex offers, so that a row names one as the
/// picker does.
fn model_lists() -> ModelLists {
    ModelLists {
        starred: Vec::new(),
        harnesses: vec![HarnessModels {
            harness: Harness::Codex,
            models: vec![ModelOption {
                value: "gpt-6.3-astra".to_owned(),
                display_name: "GPT-6.3 Astra".to_owned(),
                description: String::new(),
                thinking_levels: None,
                is_default: false,
                default_level: None,
            }],
        }],
    }
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    install_dictation(models.path(), &mut cx);
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.set_model_lists(model_lists(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let (width, height) = scene.size();
    let (main, window) = open_main_window(&mut cx, &app, size(px(width), px(height)), mode);
    let model = task(&main, &mut cx);
    let running = scene.running().iter().map(|&call| RunningSubagent {
        call: call.to_owned(),
        stoppable: true,
    });
    let state = TaskState {
        subagents: running.collect(),
        prompts: matches!(scene, Scene::Prompt | Scene::PromptLong)
            .then(|| prompt(scene))
            .into_iter()
            .collect(),
        questions: matches!(scene, Scene::Questions)
            .then(questions)
            .into_iter()
            .collect(),
        ..state_with(scene.status())
    };
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            let feed = TaskFeed::Attached {
                history: history(scene),
                state: Box::new(state),
            };
            model.receive(feed, cx);
            let status = scene.status();
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
        });
        let view = main.read(cx).task_view().unwrap().clone();
        view.update(cx, |view, cx| {
            for &call in scene.opened() {
                view.toggle(Fold::Call(call.into()), cx);
            }
        });
    });
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window).unwrap();
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(50));
        cx.run_until_parked();
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// What is done to the Stop button of a running agent's row.
#[derive(Clone, Copy)]
enum Stop {
    /// The pointer rests on it, which shows its tooltip.
    Hovered,
    /// The keyboard is on it.
    Focused,
}

/// The item of the running agent's row in the sample history.
const ROW: usize = 2;

/// Writes the window with the Stop button as `stop` says, in `mode`'s theme,
/// to `path`.
fn render_stop(stop: Stop, mode: ThemeMode, path: &Path) {
    let mut opened = open_main(mode, |app, cx| {
        app.set_model_lists(model_lists(), cx);
        app.select(Some(task_id(1)), cx);
    });
    opened.cx.update(crate::ui::keyboard::bind_keys);
    let running = RunningSubagent {
        call: "a1".to_owned(),
        stoppable: true,
    };
    let state = TaskState {
        subagents: vec![running],
        ..state_with(TaskStatus::Working)
    };
    opened.attach_state(state, history(Scene::Working));
    let button = format!("stop-subagent-{ROW}");
    match stop {
        Stop::Hovered => {
            opened.hover_probed(&button);
            opened.cx.advance_clock(TIP_DELAY);
        }
        Stop::Focused => focus_by_keyboard(&mut opened, &button, 0.),
    }
    opened.redraw();
    opened.save(path);
}

/// Longer than GPUI waits before it shows a tooltip.
const TIP_DELAY: Duration = Duration::from_millis(600);

/// The most presses of Shift+Tab from the window's last control to the first.
const MOST_TABS: usize = 60;

/// Moves the keyboard back from the window's last control, with Shift+Tab,
/// until the button probed as `button` in `opened` shows that it has it, in the
/// button or within `room` pixels around it, where some draw their ring. A control
/// that near with a ring of its own would end the search too soon.
///
/// # Panics
///
/// When no press reaches the button.
pub(super) fn focus_by_keyboard(opened: &mut Opened, button: &str, room: f32) {
    let at_rest = shown_at(opened, button, room);
    let reached = (0..MOST_TABS).any(|_| {
        opened.in_window(|_, window, cx| {
            if window.focused(cx).is_none() {
                window.focus_prev(cx);
            }
            window.dispatch_keystroke(Keystroke::parse("shift-tab").unwrap(), cx);
        });
        shown_at(opened, button, room) != at_rest
    });
    assert!(reached, "Shift+Tab never reached {button}");
}

/// What `opened` shows where the control probed as `name` is, and `room` pixels
/// around it.
fn shown_at(opened: &mut Opened, name: &str, room: f32) -> RgbaImage {
    let frame = opened.cx.capture_screenshot(opened.window).unwrap();
    let width = opened.in_window(|_, window, _| f32::from(window.viewport_size().width));
    let bounds = ensemblr_ui::probe::bounds(name).unwrap().dilate(px(room));
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a window's pixels, small and never negative"
    )]
    let pixels = |length: gpui::Pixels| (f32::from(length) * frame.width() as f32 / width) as u32;
    image::imageops::crop_imm(
        &frame,
        pixels(bounds.origin.x),
        pixels(bounds.origin.y),
        pixels(bounds.size.width),
        pixels(bounds.size.height),
    )
    .to_image()
}

/// Renders every scene, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_agents() {
    super::render_scenes(
        &[
            (Scene::Working, "agents-working"),
            (Scene::WorkingLong, "agents-working-long"),
            (Scene::Done, "agents-done"),
            (Scene::Prompt, "agents-prompt"),
            (Scene::PromptLong, "agents-prompt-long"),
            (Scene::Questions, "agents-questions"),
        ],
        render,
    );
    super::render_scenes(
        &[
            (Stop::Hovered, "agents-stop-hover"),
            (Stop::Focused, "agents-stop-focus"),
        ],
        render_stop,
    );
}
