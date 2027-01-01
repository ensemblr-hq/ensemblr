use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::base::Root;
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString,
    TestAppContext, Window,
};
use gpui_component::v_flex;

use super::Column;
use crate::harness_mark::Mark;
use crate::timeline::actions::Actions;
use crate::timeline::model::*;
use crate::timeline::preset::Preset;

mod changes;

/// The lines of `lines`, as rows of one column.
struct Rows {
    column: Column,
    lines: Vec<Line>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (column, lines) = (self.column.clone(), self.lines.clone());
        v_flex().children((0..lines.len()).map(|index| column.row(&lines, index, cx)))
    }
}

fn line(key: &str, entry: Entry) -> Line {
    Line::new(Id::new(key.to_owned(), 7), entry)
}

/// One line of every kind, in a state that draws the most.
#[expect(clippy::too_many_lines, reason = "one line of every kind, spelled out")]
fn every_kind() -> Vec<Line> {
    let mut read = ToolCall::new(ToolKind::Read, "Read");
    read.target = Some("march.pdf".into());
    read.state = CallState::Failed {
        reason: Some("No such file".into()),
    };
    read.input = CallInput::Json("{\"path\": \"march.pdf\"}".into());
    read.output_head = Some("error".into());
    read.open = true;
    let mut edit = ToolCall::new(ToolKind::Edit, "Edit");
    edit.counts = Some((12, 3));
    edit.rich = Some(RichResult::Tests(TestRun {
        passed: 612,
        failed: 2,
        failures: vec!["core::sums".into()],
    }));
    edit.duration = Some(Duration::from_millis(420));
    vec![
        line(
            "p",
            Entry::Prompt(Prompt {
                text: (0..20)
                    .map(|n| format!("line {n}"))
                    .collect::<Vec<_>>()
                    .join("\n")
                    .into(),
                state: PromptState::Refused {
                    reason: "Not sent: the daemon is gone".into(),
                    recoveries: vec![Recovery {
                        id: "retry".into(),
                        label: "Retry".into(),
                        tooltip: None,
                        style: ChoiceStyle::Outline,
                        disabled: false,
                        menu: Vec::new(),
                    }],
                },
                can_branch: true,
                ..Prompt::default()
            }),
        ),
        line(
            "w",
            Entry::Work(WorkLine {
                worked: Some(Duration::from_secs(9)),
                calls: 4,
                failed_calls: 1,
                failure: None,
                open: true,
            }),
        ),
        line("r", Entry::Tool(read)).as_step(),
        line("e", Entry::Tool(edit)).as_step(),
        line(
            "t",
            Entry::Thinking(Thinking {
                text: "Sum the rows. Then check.".into(),
                took: Some(Duration::from_secs(12)),
                streaming: false,
                open: true,
            }),
        ),
        line(
            "s",
            Entry::SubAgent(SubAgent {
                asked: "Read the invoices".into(),
                kind: Some("general".into()),
                mark: None,
                steps: 14,
                took: Some(Duration::from_secs(131)),
                state: CallState::Done,
                open: false,
                stacked: false,
                stoppable: false,
            }),
        ),
        line(
            "l",
            Entry::Tasks(TaskList {
                items: vec![TaskItem {
                    text: "Sum March".into(),
                    state: TaskState::Doing,
                }],
                open: true,
            }),
        ),
        line(
            "a",
            Entry::Answer(Answer {
                markdown: "Revenue grew **14%**.".into(),
                last: true,
                latest: true,
                ..Answer::default()
            }),
        ),
        line(
            "n",
            Entry::Notice(Notice {
                text: "Context compacted".into(),
                action: Some("Continue".into()),
                ..Notice::default()
            }),
        ),
        line(
            "f",
            Entry::Failure(Failure {
                title: "Rate limited".into(),
                command: None,
                next: Some("It goes on once the limit lifts.".into()),
                recoveries: Vec::new(),
                resets_at: Some(10_000),
                ..Failure::default()
            }),
        ),
        line(
            "d",
            Entry::Changes(Changes::Diff {
                files: vec![FileDiff {
                    path: "src/lib.rs".into(),
                    added: 12,
                    removed: 3,
                }],
                all: false,
                restore: true,
            }),
        ),
        line("o", Entry::Loading),
        line(
            "g",
            Entry::Working(Working {
                label: "Running a command".into(),
                elapsed: Some(Duration::from_secs(55)),
                needs_you: false,
                elsewhere: false,
            }),
        ),
    ]
}

#[gpui::test]
fn every_entry_kind_draws_under_either_preset(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for preset in [Preset::concierge(), Preset::ensemblr()] {
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Rows {
                column: Column::new(preset, Actions::default()),
                lines: every_kind(),
            });
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        for selector in [
            "user-message-p",
            "not-sent-p",
            "work-w",
            "tool-r",
            "subagent-s",
        ] {
            assert!(
                cx.debug_bounds(selector).is_some(),
                "{selector} under {preset:?}"
            );
        }
        assert!(cx.debug_bounds("copy-answer-a").is_some());
        assert!(cx.debug_bounds("notice-remedy-n").is_some());
        assert!(cx.debug_bounds("failure-f").is_some());
        assert!(cx.debug_bounds("working-row").is_some());
    }
}

#[gpui::test]
fn a_click_on_a_line_hands_its_id_to_the_app(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let toggled: Rc<RefCell<Vec<Id>>> = Rc::default();
    let seen = Rc::clone(&toggled);
    let actions = Actions {
        toggle: Some(Rc::new(move |id, _, _| seen.borrow_mut().push(id.clone()))),
        ..Actions::default()
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::concierge(), actions),
            lines: every_kind(),
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let work = cx.debug_bounds("work-w").unwrap();
    cx.simulate_click(work.center(), Modifiers::default());
    assert_eq!(*toggled.borrow(), [Id::new(SharedString::from("w"), 7)]);
}

#[gpui::test]
fn only_a_running_sub_agent_that_can_be_stopped_has_a_stop_and_it_opens_nothing(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_component::init);
    let toggled: Rc<RefCell<Vec<Id>>> = Rc::default();
    let stopped: Rc<RefCell<Vec<Id>>> = Rc::default();
    let (opens, stops) = (Rc::clone(&toggled), Rc::clone(&stopped));
    let actions = Actions {
        toggle: Some(Rc::new(move |id, _, _| opens.borrow_mut().push(id.clone()))),
        stop: Some(Rc::new(move |id, _, _| stops.borrow_mut().push(id.clone()))),
        ..Actions::default()
    };
    let card = |key: &str, state: CallState, stoppable: bool| {
        line(
            key,
            Entry::SubAgent(SubAgent {
                asked: "Read the invoices".into(),
                kind: Some("Codex".into()),
                mark: Some(Mark::Codex),
                steps: 2,
                took: Some(Duration::from_secs(4)),
                state,
                open: false,
                stacked: false,
                stoppable,
            }),
        )
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::concierge(), actions),
            lines: vec![
                card("mine", CallState::Running, true),
                card("fixed", CallState::Running, false),
                card("ended", CallState::Done, true),
            ],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("stop-subagent-fixed").is_none());
    assert!(cx.debug_bounds("stop-subagent-ended").is_none());

    let stop = cx.debug_bounds("stop-subagent-mine").unwrap();
    cx.simulate_click(stop.center(), Modifiers::default());

    assert_eq!(*stopped.borrow(), [Id::new(SharedString::from("mine"), 7)]);
    assert!(toggled.borrow().is_empty());

    cx.update(Window::blur);
    for _ in ["its row", "its Stop"] {
        cx.run_until_parked();
        cx.update(Window::focus_next);
    }
    crate::test_support::press("enter", cx);
    assert_eq!(stopped.borrow().len(), 2);
    assert!(toggled.borrow().is_empty());
}

/// The button of a running command moves it, by pointer and by keyboard, and
/// leaves its line folded. One already asked about takes no second press.
#[gpui::test]
fn only_a_running_command_that_offers_it_moves_to_the_background(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let toggled: Rc<RefCell<Vec<Id>>> = Rc::default();
    let moved: Rc<RefCell<Vec<Id>>> = Rc::default();
    let (opens, sent) = (Rc::clone(&toggled), Rc::clone(&moved));
    let actions = Actions {
        toggle: Some(Rc::new(move |id, _, _| opens.borrow_mut().push(id.clone()))),
        to_background: Some(Rc::new(move |id, _, _| sent.borrow_mut().push(id.clone()))),
        ..Actions::default()
    };
    let shell = |key: &str, state: CallState, to_background: ToBackground| {
        let call = ToolCall {
            state,
            to_background,
            ..ToolCall::new(ToolKind::Shell, "Bash")
        };
        line(key, Entry::Tool(call))
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::ensemblr(), actions),
            lines: vec![
                shell("held", CallState::Running, ToBackground::Offered),
                shell("asked", CallState::Running, ToBackground::Asked),
                shell("quick", CallState::Running, ToBackground::No),
                shell("done", CallState::Done, ToBackground::Offered),
            ],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("to-background-quick").is_none());
    assert!(cx.debug_bounds("to-background-done").is_none());

    for key in ["to-background-held", "to-background-asked"] {
        let button = cx.debug_bounds(key).unwrap();
        cx.simulate_click(button.center(), Modifiers::default());
    }
    assert_eq!(*moved.borrow(), [Id::new(SharedString::from("held"), 7)]);
    assert!(toggled.borrow().is_empty());

    cx.update(Window::blur);
    for _ in ["its line", "its button"] {
        cx.run_until_parked();
        cx.update(Window::focus_next);
    }
    crate::test_support::press("enter", cx);
    assert_eq!(moved.borrow().len(), 2);
    assert!(toggled.borrow().is_empty());
}

/// Three sub-agents started together, the failed one in the middle opened.
#[gpui::test]
fn an_opened_failed_sub_agent_stays_in_one_block_with_its_neighbours(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let card = |key: &'static str, source, state, open, stacked| {
        let card = SubAgent {
            asked: "Read the invoices".into(),
            kind: Some("Codex".into()),
            mark: Some(Mark::Codex),
            steps: 1,
            took: None,
            state,
            open,
            stacked,
            stoppable: false,
        };
        Line::new(Id::new(key, source), Entry::SubAgent(card))
    };
    let failed = Failure {
        title: "Codex isn't signed in.".into(),
        next: Some("Sign in, then ask for this work again.".into()),
        detail: Some(Detail {
            label: "Details".into(),
            text: vec!["https://auth.example.com/".repeat(30)],
            status: None,
            open: true,
        }),
        ..Failure::default()
    };
    let lines = vec![
        card("a", 0, CallState::Done, false, true),
        card("b", 1, CallState::Failed { reason: None }, true, false),
        Line::new(Id::new("step", 2), Entry::Slot).as_card_step(InCard::Inside),
        Line::new(
            Id::new("b", 3),
            Entry::SubAgentResult(SubAgentResult::Failed(Box::new(failed))),
        )
        .as_card_step(InCard::Last { stacked: true }),
        card("c", 4, CallState::Done, false, false),
    ];
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::concierge(), Actions::default()),
            lines,
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();

    let block = [
        "subagent-a",
        "subagent-b",
        "in-card-2",
        "in-card-3",
        "subagent-c",
    ]
    .map(|name| cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}")));
    for pair in block.windows(2) {
        assert_eq!(pair[0].bottom(), pair[1].top(), "{block:?}");
        assert_eq!(pair[0].left(), pair[1].left(), "{block:?}");
        assert_eq!(pair[0].right(), pair[1].right(), "{block:?}");
    }
    let (frame, row) = (block[3], cx.debug_bounds("failure-b").unwrap());
    assert!(
        row.left() > frame.left() && row.right() < frame.right() && row.bottom() < frame.bottom(),
        "{row:?} sits in {frame:?}"
    );
}

#[gpui::test]
fn a_thought_whose_text_never_came_has_nothing_to_open(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let toggled: Rc<RefCell<Vec<Id>>> = Rc::default();
    let seen = Rc::clone(&toggled);
    let actions = Actions {
        toggle: Some(Rc::new(move |id, _, _| seen.borrow_mut().push(id.clone()))),
        ..Actions::default()
    };
    let thought = |key: &str, text: &str, open: bool| {
        line(
            key,
            Entry::Thinking(Thinking {
                text: text.to_owned().into(),
                took: Some(Duration::from_secs(13)),
                streaming: false,
                open,
            }),
        )
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::ensemblr(), actions),
            lines: vec![
                thought("first", "Sum the rows.", false),
                thought("second", "Check.", false),
                thought("blank", " \n", true),
                thought("last", "Done.", false),
            ],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let [first, second, blank, last] = ["first", "second", "blank", "last"].map(|key| {
        cx.debug_bounds(selector(format!("thinking-{key}")))
            .unwrap()
    });
    // Open, yet it stacks with its neighbours as two shut lines do.
    let shut = second.top() - first.bottom();
    assert_eq!(blank.top() - second.bottom(), shut);
    assert_eq!(last.top() - blank.bottom(), shut);
    for bounds in [first, second, blank, last] {
        cx.simulate_click(bounds.center(), Modifiers::default());
    }
    assert_eq!(
        *toggled.borrow(),
        ["first", "second", "last"].map(|key| Id::new(SharedString::from(key), 7))
    );
}

/// One picture's tile, at `size`.
struct Tile {
    column: Column,
    picture: Picture,
    size: (f32, f32),
}

impl Render for Tile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let tile = FileTile {
            path: "/s/picture.png".into(),
            name: "picture.png".into(),
            detail: "Created".into(),
            kind: TileKind::Picture(Some(self.picture.clone())),
            openable: true,
            faded: false,
            tooltip: "/s/picture.png".into(),
            marker: None,
            change: TileChange::Created,
            missing: false,
        };
        let (column, picture, size) = (self.column.clone(), self.picture.clone(), self.size);
        super::tiles::picture_tile(
            &column,
            &Id::new("t", 0),
            (0, &tile),
            Some(&picture),
            size,
            cx,
        )
    }
}

#[gpui::test]
fn a_picture_of_any_shape_fills_its_tile_and_no_more(cx: &mut TestAppContext) {
    use gpui::RenderImage;
    use image::{Frame, RgbaImage};

    cx.update(gpui_component::init);
    for size in [crate::timeline::TILE, crate::timeline::LONE_TILE] {
        for (width, height) in [(100, 400), (300, 300), (400, 100)] {
            let thumbnail = RgbaImage::new(width, height);
            let picture = std::sync::Arc::new(RenderImage::new(vec![Frame::new(thumbnail)]));
            let column = Column::new(Preset::concierge(), Actions::default());
            let (_, cx) = cx.add_window_view(|_, _| Tile {
                column,
                picture,
                size,
            });
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });

            let space = cx.debug_bounds("picture-box");
            assert!(space.is_some());
            assert_eq!(
                cx.debug_bounds("picture"),
                space,
                "a {width} × {height} picture in a {size:?} tile"
            );
        }
    }
}

/// A turn's file grid alone, `width` wide.
struct FileGrid {
    column: Column,
    line: Line,
    width: f32,
}

impl Render for FileGrid {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        use gpui::{Styled as _, div, px};
        div()
            .w(px(self.width))
            .child(self.column.entry(&self.line, cx))
    }
}

/// `name` as the debug selector lookup wants it, for good.
fn selector(name: String) -> &'static str {
    name.leak()
}

#[gpui::test]
fn a_folded_grid_ends_at_its_first_whole_row_at_every_width(cx: &mut TestAppContext) {
    use super::tiles::GAP;
    use gpui::px;

    cx.update(gpui_component::init);
    let tiles: Vec<FileTile> = (0..12)
        .map(|n| FileTile {
            path: format!("/s/icon-{n}.png").into(),
            name: format!("icon-{n}.png").into(),
            detail: "Created".into(),
            kind: TileKind::Picture(None),
            openable: true,
            faded: false,
            tooltip: "".into(),
            marker: None,
            change: TileChange::Created,
            missing: false,
        })
        .collect();
    let line = line(
        "t",
        Entry::Changes(Changes::Files {
            tally: "12 files created".into(),
            tiles,
            all: false,
        }),
    );
    // Picture tiles are 232 wide with 8 between: three need 712, two 472.
    for (width, columns) in [
        (300., 1),
        (471., 1),
        (472., 2),
        (600., 2),
        (711., 2),
        (712., 3),
        (720., 3),
    ] {
        let actions = Actions {
            files: Some(Rc::new(|_, _, _, _| {})),
            ..Actions::default()
        };
        let column = Column::new(Preset::concierge(), actions);
        let line = line.clone();
        let (_, cx) = cx.add_window_view(|_, _| FileGrid {
            column,
            line,
            width,
        });
        // The first frame measures the column, the second fits the row to it.
        for _ in 0..2 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        }
        let grid = cx.debug_bounds("outputs-t").expect("the grid");
        for n in 0..columns {
            let first = cx
                .debug_bounds(selector(format!("outputs-first-{n}")))
                .unwrap_or_else(|| panic!("{width}: first row tile {n}"));
            assert!(
                first.right() <= grid.right() + px(0.5),
                "{width}: {first:?}"
            );
        }
        assert_eq!(
            cx.debug_bounds(selector(format!("outputs-first-{columns}"))),
            None,
            "{width}: the first row holds {columns}"
        );
        // No sliver of the next row: the control comes straight after.
        let toggle = cx.debug_bounds("outputs-toggle-t").expect("the control");
        let last = cx
            .debug_bounds(selector(format!("outputs-first-{}", columns - 1)))
            .expect("the first row");
        assert!(
            toggle.top() - last.bottom() <= px(GAP + 0.5),
            "{width}: {last:?} then {toggle:?}"
        );
    }
}

/// A pending permission whose call is of `kind`.
fn pending(kind: ToolKind) -> Line {
    line(
        "p",
        Entry::Approval(Approval::Pending(ApprovalCard {
            request: "r".into(),
            asker: None,
            kind,
            title: "Claude needs permission to go on".into(),
            subtitle: None,
            position: None,
            why: None,
            trigger: None,
            reason: None,
            held: None,
            input: SharedString::default(),
            details_open: false,
            choices: Vec::new(),
        })),
    )
}

#[gpui::test]
fn a_permission_of_no_kind_heads_with_the_bell_and_a_known_one_with_its_icon(
    cx: &mut TestAppContext,
) {
    cx.update(gpui_component::init);
    for (kind, bell) in [(ToolKind::Other, true), (ToolKind::Shell, false)] {
        let line = pending(kind);
        let column = Column::new(Preset::concierge(), Actions::default());
        let (_, cx) = cx.add_window_view(|_, _| FileGrid {
            column,
            line,
            width: 600.,
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        assert!(cx.debug_bounds("permission-heading").is_some());
        assert_eq!(cx.debug_bounds("permission-bell").is_some(), bell);
    }
}

#[gpui::test]
fn a_refused_branch_says_why_under_its_prompt_with_try_again(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let asked: Rc<RefCell<Vec<Id>>> = Rc::default();
    let seen = Rc::clone(&asked);
    let actions = Actions {
        branch: Some(Rc::new(move |id, _, _| seen.borrow_mut().push(id.clone()))),
        ..Actions::default()
    };
    let prompt = Prompt {
        text: "Fix the login redirect".into(),
        can_branch: true,
        branch: BranchState::Failed("The agent didn't start".into()),
        ..Prompt::default()
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::ensemblr(), actions),
            lines: vec![line("p", Entry::Prompt(prompt))],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();

    let failed = cx
        .debug_bounds("branch-failed-p")
        .expect("the refusal shows under the prompt");
    // Try again sits at the note's right end.
    let retry = gpui::point(failed.right() - gpui::px(8.), failed.center().y);
    cx.simulate_click(retry, Modifiers::none());

    assert_eq!(asked.borrow().len(), 1, "Try again asked for the branch");
}

#[gpui::test]
fn a_token_in_a_prompt_draws_as_a_chip_in_its_words_not_under_them(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let folder = Attachment {
        path: "/w/.claude".into(),
        picture: None,
        is_picture: false,
        mentioned: false,
        icon: crate::file_icon::folder(".claude", false).into(),
        label: None,
    };
    let notes = Attachment {
        path: "/w/notes.md".into(),
        icon: crate::file_icon::file("notes.md").into(),
        ..folder.clone()
    };
    let prompt = Prompt {
        text: "what is .claude for?".into(),
        // The second file is in no token: it stays under the bubble.
        attachments: vec![folder, notes],
        inline: std::iter::once(8..15).collect(),
        ..Prompt::default()
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::ensemblr(), Actions::default()),
            lines: vec![line("p", Entry::Prompt(prompt))],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let chip = cx
        .debug_bounds("inline-chip-p-0")
        .expect("the chip in the words");
    let bubble = cx.debug_bounds("user-message-p").expect("the bubble");
    assert!(bubble.contains(&chip.center()), "{chip:?} in {bubble:?}");
    assert!(cx.debug_bounds("sent-p-0").is_some(), "notes.md under it");
    assert!(cx.debug_bounds("sent-p-1").is_none(), ".claude drawn twice");
}

#[gpui::test]
fn a_click_on_stored_text_hands_its_file_to_the_app(cx: &mut TestAppContext) {
    use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};

    use crate::timeline::actions::FilePlace;

    cx.update(gpui_component::init);
    let opened: Rc<RefCell<Vec<(std::path::PathBuf, FilePlace)>>> = Rc::default();
    let seen = Rc::clone(&opened);
    let actions = Actions {
        wrap_file: Some(Rc::new(move |_, path, place, element, _| {
            let (seen, path) = (Rc::clone(&seen), path.to_path_buf());
            gpui::div()
                .id(SharedString::from(format!("open-{}", path.display())))
                .child(element)
                .on_click(move |_, _, _| seen.borrow_mut().push((path.clone(), place)))
                .into_any_element()
        })),
        ..Actions::default()
    };
    let prompt = Prompt {
        text: "new test results".into(),
        stored: vec![Stored {
            name: "Pasted text.txt".into(),
            preview: "Full retest log\nPosition 100%".into(),
            path: ".context/attachments/ab/Pasted text.txt".into(),
        }],
        ..Prompt::default()
    };
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Rows {
            column: Column::new(Preset::ensemblr(), actions),
            lines: vec![line("p", Entry::Prompt(prompt))],
        });
        Root::new(view, window, cx)
    });
    cx.run_until_parked();

    let card = cx.debug_bounds("stored-p-0").expect("the stored card");
    cx.simulate_click(card.center(), Modifiers::none());

    assert_eq!(
        *opened.borrow(),
        [(
            ".context/attachments/ab/Pasted text.txt".into(),
            FilePlace::Attachment
        )]
    );
}

#[gpui::test]
fn an_output_longer_than_the_shown_lines_says_the_rest_is_hidden(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    for (lines, hidden) in [(40, false), (100, true)] {
        let mut call = ToolCall::new(ToolKind::Shell, "Ran");
        call.output_head = Some("x\n".repeat(lines).into());
        call.open = true;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| Rows {
                column: Column::new(Preset::ensemblr(), Actions::default()),
                lines: vec![line("o", Entry::Tool(call))],
            });
            Root::new(view, window, cx)
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("output-cut").is_some(), hidden, "{lines}");
    }
}
