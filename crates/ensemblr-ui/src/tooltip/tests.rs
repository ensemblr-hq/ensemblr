use gpui::Bounds;

use super::*;

/// The command from the owner's screenshot, cut off at the window's edge.
const LONG_COMMAND: &str = "which figlet toilet 2>&1; timeout 90 nix shell nixpkgs#toilet \
    nixpkgs#figlet -c sh -c 'for f in future pagga smblock; do echo \"== toilet $f\"; \
    toilet -f $f ensemblr; done; for f in colossal; do echo \"== figlet $f\"; \
    figlet -f $f ensemblr; done'";

/// Measures as a font with one advance per character would: the mono
/// font's 0.6 em at 12 px for code, a little less for the interface font.
/// GPUI's real text system needs the Mac platform on the main thread, which
/// tests don't run on (docs/gpui.md); the snapshots show the real text.
#[expect(
    clippy::unnecessary_wraps,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the shape of the measure the app passes; a count of whole lines"
)]
fn measure(text: &SharedString, code: bool, wrap: Option<Pixels>) -> Option<Measured> {
    let advance = if code { 7.2 } else { 6.6 };
    let widths: Vec<f32> = text
        .split('\n')
        .map(|line| f32::from(u16::try_from(line.chars().count()).unwrap_or(u16::MAX)) * advance)
        .collect();
    let widest = px(widths.iter().copied().fold(0., f32::max));
    let lines = widths
        .iter()
        .map(|width| match wrap {
            Some(wrap) => (width / f32::from(wrap)).ceil().max(1.) as usize,
            None => 1,
        })
        .sum();
    Some(Measured { widest, lines })
}

fn shape_of(tip: &Tip, viewport_width: f32) -> Shape {
    tip.shape(
        max_width(px(viewport_width), Edges::all(px(MARGIN))),
        measure,
    )
}

/// `tip` placed for `pointer` in a window `viewport` big, as bounds.
fn placed(shape: Shape, pointer: Point<Pixels>, viewport: Size<Pixels>) -> Bounds<Pixels> {
    let size = shape.size();
    let band = px(0.)..px(crate::title_bar::HEIGHT);
    Bounds::new(
        place(pointer, size, viewport, Edges::all(px(MARGIN)), band),
        size,
    )
}

fn assert_inside(bounds: Bounds<Pixels>, viewport: Size<Pixels>, case: &str) {
    let margin = px(MARGIN);
    assert!(bounds.left() >= margin, "{case}: {bounds:?}");
    assert!(bounds.top() >= margin, "{case}: {bounds:?}");
    assert!(
        bounds.right() <= viewport.width - margin,
        "{case}: {bounds:?}"
    );
    assert!(
        bounds.bottom() <= viewport.height - margin,
        "{case}: {bounds:?}"
    );
}

#[test]
fn a_long_command_wraps_within_the_max_width_and_stays_inside_the_window() {
    let tip = Tip::code(LONG_COMMAND);
    for width in [760., 1280., 2560.] {
        let viewport = size(px(width), px(800.));
        let shape = shape_of(&tip, width);
        assert!(shape.width <= px(MAX_WIDTH), "{width}: {shape:?}");
        assert!(
            (2..MAX_LINES).contains(&shape.lines),
            "a long command wraps and shows whole at {width}: {shape:?}"
        );
        let pointers = [
            ("near the right edge", point(px(width - 12.), px(300.))),
            ("near the left edge", point(px(4.), px(300.))),
            ("near the bottom", point(px(width / 2.), px(790.))),
            (
                "in the bottom right corner",
                point(px(width - 4.), px(796.)),
            ),
        ];
        for (case, pointer) in pointers {
            let bounds = placed(shape, pointer, viewport);
            assert_inside(bounds, viewport, &format!("{case} at {width}"));
        }
    }
}

#[test]
fn a_tip_goes_below_the_pointer_and_above_it_near_the_bottom() {
    let shape = shape_of(&Tip::code(LONG_COMMAND), 1280.);
    let viewport = size(px(1280.), px(800.));

    let pointer = point(px(600.), px(300.));
    let below = placed(shape, pointer, viewport);
    assert_eq!(below.top(), pointer.y + px(BELOW_POINTER));

    let pointer = point(px(600.), px(780.));
    let above = placed(shape, pointer, viewport);
    assert_eq!(above.bottom(), pointer.y - px(ABOVE_POINTER));
}

#[test]
fn a_narrow_window_narrows_the_tip() {
    let shape = shape_of(&Tip::code(LONG_COMMAND), 300.);
    assert_eq!(shape.width, px(300. - 2. * MARGIN));
    let viewport = size(px(300.), px(800.));
    let bounds = placed(shape, point(px(290.), px(100.)), viewport);
    assert_inside(bounds, viewport, "a 300 px window");
}

#[test]
fn a_short_tip_is_one_line_sized_to_its_text() {
    let copy = shape_of(&Tip::new("Copy"), 1280.);
    let copy_code = shape_of(&Tip::new("Copy code"), 1280.);
    assert_eq!(copy.lines, 1);
    assert!(copy.width < px(80.), "{copy:?}");
    assert!(copy_code.width > copy.width);

    let with_keys = shape_of(&Tip::new("Copy").shortcut("Ctrl+C"), 1280.);
    assert_eq!(with_keys.lines, 1);
    assert!(
        with_keys.width >= copy.width + px(SHORTCUT_GAP),
        "{with_keys:?}"
    );
}

#[test]
fn a_two_line_command_shows_whole() {
    let command = "git log --oneline --graph --decorate --all -- crates/ensemblr-ui/src/tooltip.rs";
    let shape = shape_of(&Tip::code(command), 1280.);
    assert!(shape.lines <= 3, "{shape:?}");
}

#[test]
fn code_without_spaces_breaks_anywhere() {
    let path = format!(
        "/home/someone/{}/notes.md",
        "deeply-nested-folder/".repeat(8)
    );
    let shape = shape_of(&Tip::code(path), 1280.);
    assert_eq!(shape.width, px(MAX_WIDTH));
    assert!(shape.lines > 1, "{shape:?}");
}

#[test]
fn a_really_long_command_stops_at_the_line_limit() {
    let command = LONG_COMMAND.repeat(5);
    let shape = shape_of(&Tip::code(command), 1280.);
    assert_eq!(shape.lines, MAX_LINES);
    assert_eq!(
        shape.size().height,
        px(
            f32::from(u8::try_from(MAX_LINES).unwrap_or(u8::MAX)) * SMALL.line
                + 2. * (PAD_Y + BORDER)
        )
    );
}

#[test]
fn a_tip_on_the_title_band_opens_below_the_band_under_its_control() {
    let viewport = size(px(1440.), px(900.));
    let shape = shape_of(&Tip::new("Toggle Sidebar"), 1440.);
    let band = crate::title_bar::HEIGHT;
    // The pointer anywhere on a 24 px control at x 26..50: the tip hangs
    // under the band, centred on the pointer, never over the breadcrumb.
    for x in [26., 38., 50.] {
        let pointer = point(px(x), px(18.));
        let tip = placed(shape, pointer, viewport);
        assert!(tip.top() >= px(band), "x {x}: {tip:?}");
        assert!(tip.top() <= px(band + 8.), "x {x}: {tip:?}");
        assert!(tip.left() >= px(MARGIN), "x {x}: {tip:?}");
    }
    let pointer = point(px(700.), px(18.));
    let tip = placed(shape, pointer, viewport);
    assert!((tip.center().x - pointer.x).abs() < px(1.), "{tip:?}");
    // Near the right edge it stays inside the window, still below the band.
    let pointer = point(px(1420.), px(18.));
    let tip = placed(shape, pointer, viewport);
    assert!(tip.top() >= px(band), "{tip:?}");
    assert!(tip.right() <= px(1440. - MARGIN), "{tip:?}");
}

#[test]
fn a_tip_keeps_clear_of_an_untiled_client_inset() {
    let viewport = size(px(1280.), px(800.));
    let clear = Edges::all(px(20. + MARGIN));
    let tip = size(px(MAX_WIDTH), px(100.));
    let origin = place(
        point(px(1270.), px(790.)),
        tip,
        viewport,
        clear,
        px(20.)..px(56.),
    );
    assert_eq!(origin.x, px(1280. - 28. - MAX_WIDTH));
    assert!(origin.y + tip.height <= px(800. - 28.));
}

#[test]
fn a_tip_stays_away_while_the_pointer_rests_where_it_pressed() {
    let pressed = point(px(100.), px(40.));
    assert!(!quiet_after(None, pressed), "never pressed: it shows");
    assert!(quiet_after(Some(pressed), point(px(101.), px(41.))));
    assert!(
        !quiet_after(Some(pressed), point(px(120.), px(40.))),
        "moved off"
    );
}

/// A detail line sits under the words, so the tip is two lines and as wide
/// as the longer of them; a long one wraps within the max width.
#[test]
fn a_detail_adds_a_mono_line_under_the_words() {
    let plain = shape_of(&Tip::new("Open in a tab"), 1280.);
    let detailed = shape_of(&Tip::new("Open in a tab").detail("src/lib.rs"), 1280.);
    assert_eq!(detailed.lines, plain.lines + 1);
    assert!(detailed.width >= plain.width);

    let long = "a/".repeat(300);
    let wrapped = shape_of(&Tip::new("Open in a tab").detail(long), 1280.);
    assert_eq!(wrapped.width, px(MAX_WIDTH));
    assert!(wrapped.lines > 2, "{wrapped:?}");
}

/// Words and detail share one `MAX_LINES` budget: a long detail under a
/// short title is cut so the card never draws more lines than it measured,
/// and the title keeps its line.
#[test]
fn a_long_detail_shares_the_line_budget_with_the_words() {
    let long = "a/".repeat(600);
    let shape = shape_of(&Tip::new("Open in a tab").detail(long), 1280.);
    assert_eq!(shape.lines, MAX_LINES);
    assert_eq!(shape.detail_lines, MAX_LINES - 1);

    let wordy = "word ".repeat(300);
    let both = shape_of(&Tip::new(wordy).detail("a/".repeat(600)), 1280.);
    assert_eq!(both.lines, MAX_LINES);
    assert_eq!(both.detail_lines, 1);
}

/// A row `height` tall at `top`, 240 wide from x = 8, as a sidebar's row.
fn row_at(top: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(8.), px(top)), size(px(240.), px(height)))
}

/// Where [`place_beside`] puts a surface of size `tip` for `row` in a
/// `viewport`, with the usual margin kept clear of the window's edges.
///
/// Returns the surface's top left, or `None` when it fits on neither side.
fn beside(row: Bounds<Pixels>, tip: Size<Pixels>, viewport: Size<Pixels>) -> Option<Point<Pixels>> {
    place_beside(row, tip, viewport, Edges::all(px(MARGIN)))
}

#[test]
fn a_surface_beside_a_row_starts_past_its_right_edge_on_its_top() {
    let row = row_at(200., 44.);
    let at = beside(row, size(px(300.), px(120.)), size(px(1280.), px(800.)));
    assert_eq!(at, Some(point(row.right() + px(BESIDE_GAP), row.top())));
}

#[test]
fn a_surface_beside_a_row_near_the_bottom_ends_on_the_rows_bottom() {
    let row = row_at(740., 44.);
    let tip = size(px(300.), px(120.));
    let at = beside(row, tip, size(px(1280.), px(800.))).expect("fits on the right");
    assert_eq!(at.y + tip.height, row.bottom());
}

#[test]
fn a_surface_beside_a_row_is_clamped_inside_the_window() {
    let viewport = size(px(1280.), px(800.));
    let tip = size(px(300.), px(120.));
    let at = beside(row_at(790., 44.), tip, viewport).expect("fits on the right");
    assert_eq!(at.y + tip.height, viewport.height - px(MARGIN));
    let at = beside(row_at(-30., 44.), tip, viewport).expect("fits on the right");
    assert_eq!(at.y, px(MARGIN));
}

#[test]
fn a_surface_with_no_room_right_of_the_row_falls_back() {
    let row = row_at(200., 44.);
    assert_eq!(
        beside(row, size(px(300.), px(120.)), size(px(500.), px(800.))),
        None
    );
    assert_eq!(
        beside(row, size(px(300.), px(900.)), size(px(1280.), px(800.))),
        None
    );
}

#[test]
fn no_break_after_hyphens_puts_a_joiner_after_each_hyphen_and_nowhere_else() {
    let joined = no_break_after_hyphens("cargo doc --no-deps");
    assert_eq!(joined, "cargo doc -\u{2060}-\u{2060}no-\u{2060}deps");
    assert_eq!(joined.replace(NO_BREAK, ""), "cargo doc --no-deps");
    assert_eq!(no_break_after_hyphens("plain text"), "plain text");
}

#[test]
fn a_code_tip_holds_the_joined_text() {
    assert_eq!(
        Tip::code("run --workspace").text.as_ref(),
        no_break_after_hyphens("run --workspace")
    );
    assert_eq!(Tip::new("a-b").text.as_ref(), "a-b");
}
