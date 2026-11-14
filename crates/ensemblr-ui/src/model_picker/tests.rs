use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, DismissEvent, Entity, Focusable as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div,
};

use super::{Column, ModelPicker, Pick, PickerData, PickerHarness, PickerLevel, PickerModel, Tab};
use crate::harness_mark::Mark;

/// Holds the picker in a window and counts its dismissals.
struct Host {
    picker: Entity<ModelPicker>,
    dismissed: Rc<RefCell<u32>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().size_full().child(self.picker.clone())
    }
}

fn levels(names: &[&str], default: usize) -> Vec<PickerLevel> {
    names
        .iter()
        .enumerate()
        .map(|(at, name)| PickerLevel {
            label: (*name).to_owned().into(),
            default: at == default,
        })
        .collect()
}

fn model(key: &str, harness: usize, name: &str, ladder: Vec<PickerLevel>) -> PickerModel {
    PickerModel {
        key: key.to_owned().into(),
        harness,
        name: name.to_owned().into(),
        detail: None,
        levels: ladder,
    }
}

/// Claude Code with three models, Codex with one, the chat on Sonnet at
/// High.
fn data(codex_held: bool) -> PickerData {
    let ladder = || levels(&["Low", "Medium", "High", "Max"], 1);
    PickerData {
        harnesses: vec![
            PickerHarness {
                name: "Claude Code".into(),
                mark: Mark::Claude,
                held: None,
            },
            PickerHarness {
                name: "Codex".into(),
                mark: Mark::Codex,
                held: codex_held.then(|| "This chat stays on Claude Code.".into()),
            },
        ],
        models: vec![
            model("opus", 0, "Opus 5.5", ladder()),
            model("sonnet", 0, "Sonnet 5.5", ladder()),
            model("haiku", 0, "Haiku 5.5", Vec::new()),
            model("gpt", 1, "GPT-6", levels(&["Low", "High"], 0)),
        ],
        current: Some(1),
        current_level: Some(2),
        starred: vec!["gpt".into()],
        ..PickerData::default()
    }
}

/// What a picker picked, in order.
type Picks = Rc<RefCell<Vec<Pick>>>;

/// How often it closed.
type Dismissals = Rc<RefCell<u32>>;

/// The picker of `data` in a window, focused, with what it picked.
fn open(
    data: PickerData,
    cx: &mut TestAppContext,
) -> (
    Entity<ModelPicker>,
    Picks,
    Dismissals,
    &mut VisualTestContext,
) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::theme::init(cx);
        super::bind_keys(cx);
    });
    let picks = Rc::new(RefCell::new(Vec::new()));
    let dismissed = Rc::new(RefCell::new(0));
    let (host, cx) = cx.add_window_view(|window, cx| {
        let picks = picks.clone();
        let picker = cx.new(|cx| {
            ModelPicker::new(
                data,
                Rc::new(move |pick, _, _| picks.borrow_mut().push(pick)),
                window,
                cx,
            )
        });
        let counted = dismissed.clone();
        cx.subscribe(&picker, move |_, _, _: &DismissEvent, _| {
            *counted.borrow_mut() += 1;
        })
        .detach();
        Host {
            picker,
            dismissed: dismissed.clone(),
        }
    });
    let picker = host.read_with(cx, |host, _| host.picker.clone());
    let dismissed = host.read_with(cx, |host, _| host.dismissed.clone());
    cx.update(|window, cx| picker.focus_handle(cx).focus(window, cx));
    cx.run_until_parked();
    (picker, picks, dismissed, cx)
}

#[gpui::test]
fn it_opens_on_the_current_models_harness_with_it_highlighted(cx: &mut TestAppContext) {
    let (picker, _, _, cx) = open(data(false), cx);
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.tab(), Tab::Harness(0));
        assert_eq!(picker.rows(), [0, 1, 2]);
        assert_eq!(picker.highlighted(), Some(1));
        assert_eq!(picker.highlighted_level(), Some(2), "the level it runs at");
    });
}

#[gpui::test]
fn down_and_up_move_the_highlight_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let (picker, _, _, cx) = open(data(false), cx);
    cx.simulate_keystrokes("down down down");
    picker.read_with(cx, |picker, _| assert_eq!(picker.highlighted(), Some(2)));
    cx.simulate_keystrokes("up up up up");
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.highlighted(), Some(0));
        assert_eq!(
            picker.highlighted_level(),
            Some(1),
            "another model's default"
        );
    });
}

#[gpui::test]
fn enter_picks_the_highlighted_model_and_closes(cx: &mut TestAppContext) {
    let (_, picks, dismissed, cx) = open(data(false), cx);
    cx.simulate_keystrokes("up enter");
    assert_eq!(
        *picks.borrow(),
        [Pick::Model {
            model: 0,
            level: None
        }]
    );
    assert_eq!(*dismissed.borrow(), 1);
}

#[gpui::test]
fn right_moves_to_the_levels_where_enter_picks_one(cx: &mut TestAppContext) {
    let (picker, picks, _, cx) = open(data(false), cx);
    cx.simulate_keystrokes("right");
    picker.read_with(cx, |picker, _| assert_eq!(picker.column(), Column::Levels));
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        *picks.borrow(),
        [Pick::Model {
            model: 1,
            level: Some(3)
        }]
    );
}

#[gpui::test]
fn a_model_without_levels_keeps_the_keyboard_in_the_list(cx: &mut TestAppContext) {
    let (picker, _, _, cx) = open(data(false), cx);
    cx.simulate_keystrokes("down right");
    picker.read_with(cx, |picker, _| assert_eq!(picker.column(), Column::List));
}

#[gpui::test]
fn left_reaches_the_rail_where_the_arrows_change_the_tab(cx: &mut TestAppContext) {
    let (picker, _, _, cx) = open(data(false), cx);
    cx.simulate_keystrokes("left");
    picker.read_with(cx, |picker, _| assert_eq!(picker.column(), Column::Rail));
    cx.simulate_keystrokes("down");
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.tab(), Tab::Harness(1));
        assert_eq!(picker.rows(), [3]);
    });
    cx.simulate_keystrokes("up up");
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.tab(), Tab::Favorites);
        assert_eq!(picker.rows(), [3]);
    });
    cx.simulate_keystrokes("right");
    picker.read_with(cx, |picker, _| assert_eq!(picker.column(), Column::List));
}

#[gpui::test]
fn typing_searches_every_harness(cx: &mut TestAppContext) {
    let (picker, _, _, cx) = open(data(false), cx);
    cx.simulate_input("gp");
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.rows(), [3]);
        assert_eq!(picker.highlighted(), Some(3));
    });
    cx.simulate_input("zz");
    picker.read_with(cx, |picker, _| assert_eq!(picker.rows(), [0_usize; 0]));
}

#[gpui::test]
fn escape_clears_the_search_before_it_closes(cx: &mut TestAppContext) {
    let (picker, _, dismissed, cx) = open(data(false), cx);
    cx.simulate_input("opus");
    cx.simulate_keystrokes("escape");
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.rows(), [0, 1, 2]);
        assert_eq!(picker.highlighted(), Some(1), "the current model again");
    });
    assert_eq!(*dismissed.borrow(), 0);
    cx.simulate_keystrokes("escape");
    assert_eq!(*dismissed.borrow(), 1);
}

#[gpui::test]
fn the_secondary_digits_pick_the_listed_rows(cx: &mut TestAppContext) {
    let (_, picks, dismissed, cx) = open(data(false), cx);
    cx.simulate_keystrokes("secondary-3");
    assert_eq!(
        *picks.borrow(),
        [Pick::Model {
            model: 2,
            level: None
        }]
    );
    assert_eq!(*dismissed.borrow(), 1);
}

#[gpui::test]
fn a_digit_past_the_list_picks_nothing(cx: &mut TestAppContext) {
    let (_, picks, dismissed, cx) = open(data(false), cx);
    cx.simulate_keystrokes("secondary-7");
    assert!(picks.borrow().is_empty());
    assert_eq!(*dismissed.borrow(), 0);
}

#[gpui::test]
fn starring_tells_the_app_and_fills_favorites(cx: &mut TestAppContext) {
    let (picker, picks, _, cx) = open(data(false), cx);
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.toggle_star(0, window, cx));
    });
    assert_eq!(
        *picks.borrow(),
        [Pick::Star {
            model: 0,
            starred: true
        }]
    );
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| {
            picker.select_tab(Tab::Favorites, window, cx);
        });
    });
    picker.read_with(cx, |picker, _| assert_eq!(picker.rows(), [3, 0]));
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.toggle_star(3, window, cx));
    });
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.data().starred, ["opus"]);
    });
}

#[gpui::test]
fn a_held_harnesss_models_cant_be_picked(cx: &mut TestAppContext) {
    let (picker, picks, dismissed, cx) = open(data(true), cx);
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| {
            picker.select_tab(Tab::Harness(1), window, cx);
        });
    });
    cx.simulate_keystrokes("enter secondary-1");
    assert!(picks.borrow().is_empty());
    assert_eq!(*dismissed.borrow(), 0);
}

#[gpui::test]
fn a_footer_choice_is_checked_and_told(cx: &mut TestAppContext) {
    let mut data = data(false);
    data.footer = vec![super::FooterMenu {
        heading: "Permission mode".into(),
        icon: "icons/shield.svg".into(),
        label: "Workspace trusted".into(),
        options: ["Workspace trusted", "Approval required", "Read only"]
            .iter()
            .enumerate()
            .map(|(at, label)| super::FooterOption {
                label: (*label).into(),
                detail: None,
                checked: at == 0,
                disabled: None,
            })
            .collect(),
    }];
    let (picker, picks, _, cx) = open(data, cx);
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| {
            picker.toggle_footer(0, cx);
            picker.choose_footer(0, 2, window, cx);
        });
    });
    assert_eq!(*picks.borrow(), [Pick::Footer { menu: 0, option: 2 }]);
    picker.read_with(cx, |picker, _| {
        assert_eq!(picker.footer_open(), None);
        assert_eq!(picker.data().footer[0].label.as_ref(), "Read only");
    });
}

#[gpui::test]
fn it_draws_in_a_window_the_minimum_size(cx: &mut TestAppContext) {
    let (_, _, _, cx) = open(data(true), cx);
    cx.simulate_resize(gpui::size(gpui::px(960.), gpui::px(600.)));
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

#[gpui::test]
fn a_star_gives_the_keyboard_back_to_the_search(cx: &mut TestAppContext) {
    let (picker, picks, _, cx) = open(data(false), cx);
    cx.update(Window::blur);
    cx.update(|window, cx| {
        picker.update(cx, |picker, cx| picker.toggle_star(1, window, cx));
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(
        picks.borrow().last(),
        Some(&Pick::Model {
            model: 1,
            level: None
        })
    );
}

#[test]
fn the_longest_list_is_the_longest_tab_or_ladder() {
    // Claude Code's three models lose to a four-level ladder.
    assert_eq!(data(false).longest_list(), 4);
    let mut many = data(false);
    many.models
        .extend((0..6).map(|at| model(&format!("m{at}"), 1, "More", Vec::new())));
    // Codex now has seven models, and its held note is a row too.
    assert_eq!(many.longest_list(), 7);
    many.harnesses[1].held = Some("Held".into());
    assert_eq!(many.longest_list(), 8);
    assert_eq!(PickerData::default().longest_list(), 0);
}

#[test]
fn the_list_fits_its_rows_between_the_empty_state_and_the_window() {
    use super::render::fitted_rows;
    assert_eq!(
        fitted_rows(5, 9),
        5,
        "five levels: five rows, no empty band"
    );
    assert_eq!(fitted_rows(1, 9), 4, "the empty states keep their room");
    assert_eq!(
        fitted_rows(30, 6),
        6,
        "a long list scrolls past the window's share"
    );
}

#[gpui::test]
fn the_levels_heading_puts_the_models_name_on_its_own_line(cx: &mut TestAppContext) {
    let mut long = data(false);
    long.models[1].name = "Default (recommended)".into();
    let (_, _, _, cx) = open(long, cx);
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(800.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let heading = cx
        .debug_bounds("model-picker-levels-heading")
        .expect("the heading");
    let name = cx
        .debug_bounds("model-picker-levels-model")
        .expect("the model's name");
    assert!(
        name.top() > heading.top() + heading.size.height / 3.,
        "{heading:?} {name:?}"
    );
    assert!(
        (name.left() - heading.left()).abs() < gpui::px(16.),
        "{heading:?} {name:?}"
    );
}

#[gpui::test]
fn a_row_crossed_on_the_way_to_the_levels_takes_them_only_once_the_pointer_rests(
    cx: &mut TestAppContext,
) {
    use gpui::{Modifiers, point, px};
    let (picker, _, _, cx) = open(data(false), cx);
    cx.simulate_resize(gpui::size(px(1200.), px(800.)));
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let heading = cx
        .debug_bounds("model-picker-levels-heading")
        .expect("the levels column");
    let highlighted = |cx: &mut VisualTestContext| picker.read_with(cx, |picker, _| picker.row);
    let hover = |row, at, cx: &mut VisualTestContext| {
        picker.update(cx, |picker, cx| picker.hover(row, at, cx));
    };
    let rest = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(super::aim::REST);
        cx.run_until_parked();
    };
    let opus = point(heading.left() - px(300.), heading.bottom() + px(20.));
    let on_the_way = opus + point(px(40.), px(12.));

    hover(0, opus, cx);
    assert_eq!(
        highlighted(cx),
        Some(0),
        "the first move highlights at once"
    );
    hover(1, on_the_way, cx);
    assert_eq!(highlighted(cx), Some(0), "crossed on the way to the levels");
    rest(cx);
    assert_eq!(highlighted(cx), Some(1), "the pointer rested on it");

    hover(2, on_the_way + point(px(0.), px(32.)), cx);
    assert_eq!(
        highlighted(cx),
        Some(2),
        "a move down the list highlights at once"
    );

    hover(0, opus, cx);
    hover(1, on_the_way, cx);
    let in_the_levels = point(heading.left() + px(40.), heading.bottom() + px(60.));
    cx.simulate_mouse_move(in_the_levels, None, Modifiers::none());
    rest(cx);
    assert_eq!(
        highlighted(cx),
        Some(0),
        "the pointer reached the levels: the model it left stays"
    );
}
