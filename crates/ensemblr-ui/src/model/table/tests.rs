use super::{
    Align, Cell, ColumnNeeds, ColumnWidths, Look, Run, SHORT_MAX, Table, WORD_FLOOR_MAX,
    column_widths, words,
};

fn needs(columns: &[(f32, f32)]) -> Vec<ColumnNeeds> {
    columns
        .iter()
        .map(|&(word, cell)| ColumnNeeds { word, cell })
        .collect()
}

fn assert_widths(layout: &ColumnWidths, expected: &[f32]) {
    assert_eq!(layout.widths.len(), expected.len(), "{layout:?}");
    for (width, expected) in layout.widths.iter().zip(expected) {
        assert!(
            (width - expected).abs() < 0.01,
            "{:?} isn't {expected:?}",
            layout.widths
        );
    }
}

#[test]
fn with_room_for_every_cell_the_columns_share_out_the_rest() {
    let layout = column_widths(&needs(&[(40., 100.), (60., 300.)]), 800., WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_widths(&layout, &[200., 600.]);
}

#[test]
fn the_widest_columns_wrap_down_to_one_width_and_the_narrow_ones_keep_theirs() {
    let layout = column_widths(
        &needs(&[(60., 100.), (80., 400.), (90., 600.)]),
        800.,
        WORD_FLOOR_MAX,
    );
    assert!(!layout.scrolls);
    assert_widths(&layout, &[100., 350., 350.]);
}

#[test]
fn no_column_gets_narrower_than_its_longest_word_while_the_table_fits() {
    let layout = column_widths(
        &needs(&[(60., 100.), (150., 400.), (90., 600.)]),
        490.,
        WORD_FLOOR_MAX,
    );
    assert!(!layout.scrolls);
    assert_widths(&layout, &[100., 195., 195.]);

    let tighter = column_widths(
        &needs(&[(60., 100.), (150., 400.), (90., 600.)]),
        380.,
        WORD_FLOOR_MAX,
    );
    assert!(!tighter.scrolls);
    assert_widths(&tighter, &[100., 150., 130.]);
}

#[test]
fn a_word_longer_than_the_floor_breaks_before_the_table_scrolls() {
    // The second column holds an address 500 px long.
    let layout = column_widths(
        &needs(&[(60., 100.), (500., 500.), (90., 600.)]),
        400.,
        WORD_FLOOR_MAX,
    );
    assert!(!layout.scrolls);
    assert_widths(&layout, &[100., WORD_FLOOR_MAX, 140.]);
}

#[test]
fn a_long_word_wraps_with_the_other_columns_rather_than_squeeze_them() {
    // With room for more than the floors, the address's column wraps down to
    // the same width as the prose beside it, not the prose to its words.
    let layout = column_widths(
        &needs(&[(60., 100.), (370., 370.), (110., 900.)]),
        700.,
        WORD_FLOOR_MAX,
    );
    assert!(!layout.scrolls);
    assert_widths(&layout, &[100., 300., 300.]);
}

#[test]
fn below_the_floors_the_table_scrolls_with_its_columns_wrapped_less() {
    // The floors, 60 + 160 + 90, don't fit, so the table scrolls: the short
    // column keeps its line and the others take up to the floor's cap.
    let layout = column_widths(
        &needs(&[(60., 100.), (500., 500.), (90., 600.)]),
        300.,
        WORD_FLOOR_MAX,
    );
    assert!(layout.scrolls);
    assert_widths(&layout, &[100., WORD_FLOOR_MAX, WORD_FLOOR_MAX]);
}

#[test]
fn columns_of_prose_wrap_between_words_instead_of_scrolling() {
    // THE-280: in the Quick panel, two columns of long sentences of short
    // words. A floor of half the widest cell would have scrolled the table.
    let layout = column_widths(&needs(&[(90., 800.), (100., 900.)]), 400., WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_widths(&layout, &[200., 200.]);
}

#[test]
fn the_columns_fill_the_box_at_every_width_it_fits_in() {
    let columns = needs(&[
        (48., 70.),
        (120., 340.),
        (90., 610.),
        (420., 420.),
        (60., 64.),
    ]);
    let floors: f32 = columns.iter().map(|c| c.word.min(WORD_FLOOR_MAX)).sum();
    let mut previous: Option<Vec<f32>> = None;
    for available in (0..1600_u16).step_by(7) {
        let available = f32::from(available);
        let layout = column_widths(&columns, available, WORD_FLOOR_MAX);
        assert_eq!(layout.scrolls, available < floors - 0.01, "at {available}");
        if !layout.scrolls {
            assert!((layout.total() - available).abs() < 0.01, "at {available}");
        }
        for (width, column) in layout.widths.iter().zip(&columns) {
            assert!(
                *width >= column.word.min(WORD_FLOOR_MAX) - 0.01,
                "at {available}"
            );
        }
        // Widening the box never narrows a column while the table fits.
        if let Some(previous) = previous.filter(|_| !layout.scrolls) {
            for (width, before) in layout.widths.iter().zip(previous) {
                assert!(*width >= before - 0.01, "at {available}");
            }
        }
        previous = (!layout.scrolls).then_some(layout.widths);
    }
}

#[test]
fn a_table_with_no_columns_takes_no_room() {
    let layout = column_widths(&[], 500., WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_eq!(layout.widths, Vec::<f32>::new());
}

#[test]
fn a_column_of_empty_cells_shares_the_room_equally() {
    let layout = column_widths(&needs(&[(0., 0.), (0., 0.)]), 300., WORD_FLOOR_MAX);
    assert_widths(&layout, &[150., 150.]);
}

/// The owner's table: an option's name, a sentence on what you practise,
/// a rating and a price, measured as the history draws them.
fn practice_boards() -> Vec<ColumnNeeds> {
    needs(&[(84., 290.), (88., 470.), (62., 126.), (58., 62.)])
}

/// The inside of the reading column's table box in the Main window at 760,
/// 1280 and 2560 px wide: the column is 720 px at most, less the box's
/// border, and narrower beside the sidebar at the smallest size.
const COLUMNS: [f32; 3] = [520., 718., 718.];

#[test]
fn a_table_of_prose_is_never_wider_than_its_column() {
    let prose = needs(&[(90., 800.), (100., 900.), (70., 600.)]);
    for columns in [practice_boards(), prose] {
        for inside in COLUMNS {
            let layout = column_widths(&columns, inside, WORD_FLOOR_MAX);
            assert!(!layout.scrolls, "at {inside}");
            assert!(layout.total() <= inside + 0.01, "{layout:?} at {inside}");
            assert!((layout.total() - inside).abs() < 0.01, "at {inside}");
        }
    }
}

#[test]
fn short_columns_keep_their_cells_on_one_line_while_prose_wraps() {
    let columns = practice_boards();
    for inside in COLUMNS.into_iter().chain([400., 360.]) {
        let layout = column_widths(&columns, inside, WORD_FLOOR_MAX);
        assert!(!layout.scrolls, "at {inside}");
        // The rating and the price, whole.
        assert!(layout.widths[2] >= 126. - 0.01, "{layout:?} at {inside}");
        assert!(layout.widths[3] >= 62. - 0.01, "{layout:?} at {inside}");
        // The sentence wraps.
        assert!(layout.widths[1] < 470., "{layout:?} at {inside}");
    }
    // In the column the name and the sentence wrap to one width beside them.
    let layout = column_widths(&columns, 718., WORD_FLOOR_MAX);
    assert_widths(&layout, &[265., 265., 126., 62.]);
}

#[test]
fn short_columns_wrap_only_once_the_prose_is_at_its_floors() {
    let columns = practice_boards();
    // The floors with the short columns whole: 84 + 88 + 126 + 62.
    let layout = column_widths(&columns, 360., WORD_FLOOR_MAX);
    assert_widths(&layout, &[84., 88., 126., 62.]);
    // Less than that: the rating wraps down towards its longest word.
    let tighter = column_widths(&columns, 330., WORD_FLOOR_MAX);
    assert!(!tighter.scrolls);
    assert_widths(&tighter, &[84., 88., 96., 62.]);
}

#[test]
fn a_column_wider_than_short_is_prose_and_wraps() {
    let columns = needs(&[(60., SHORT_MAX + 20.), (80., 900.)]);
    let layout = column_widths(&columns, 300., WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_widths(&layout, &[150., 150.]);
}

#[test]
fn a_table_scrolls_only_when_its_floors_do_not_fit() {
    // Thirteen columns of figures that can't wrap: a year by month.
    let columns = needs(&[(70., 70.); 13]);
    let layout = column_widths(&columns, 718., WORD_FLOOR_MAX);
    assert!(layout.scrolls);
    assert_widths(&layout, &[70.; 13]);
    // The same table in a column wide enough for its floors wraps nothing
    // and fills it.
    let wide = column_widths(&columns, 910., WORD_FLOOR_MAX);
    assert!(!wide.scrolls);
    // Prose never scrolls while its words fit.
    let prose = column_widths(&practice_boards(), 292., WORD_FLOOR_MAX);
    assert!(!prose.scrolls);
    assert!(column_widths(&practice_boards(), 291., WORD_FLOOR_MAX).scrolls);
}

fn run(text: &str, strong: bool) -> Run {
    Run {
        text: text.to_owned(),
        look: Look {
            strong,
            ..Look::default()
        },
    }
}

#[test]
fn words_split_at_whitespace_and_run_on_across_styles() {
    let runs = [
        run("A  house", false),
        run("hold", true),
        run(" spirit ", false),
    ];
    assert_eq!(
        words(&runs),
        vec![
            vec![run("A", false)],
            vec![run("house", false), run("hold", true)],
            vec![run("spirit", false)],
        ]
    );
    assert_eq!(words(&[run("   ", false)]), Vec::<Vec<Run>>::new());
}

#[test]
fn a_table_reads_as_tab_separated_text() {
    let table = Table::new(
        vec![Align::Left, Align::Right],
        vec![vec![cell("Name"), cell("Tone")], vec![cell("Servan")]],
    );
    assert_eq!(table.columns(), 2);
    assert_eq!(table.text(), "Name\tTone\nServan");
}

fn cell(text: &str) -> Cell {
    Cell {
        source: text.to_owned(),
        runs: vec![run(text, false)],
    }
}

#[test]
fn a_table_copies_as_markdown_on_its_own_with_its_alignments() {
    let table = Table::new(
        vec![Align::Left, Align::Center, Align::Right],
        vec![
            vec![cell("Name"), cell("Tone"), cell("Count")],
            vec![cell("a \\| b"), cell("`x`")],
        ],
    );
    assert_eq!(
        table.markdown,
        "| Name | Tone | Count |\n| --- | :---: | ---: |\n| a \\| b | `x` |  |"
    );
}

#[test]
fn a_table_without_columns_copies_as_nothing() {
    assert_eq!(Table::new(Vec::new(), Vec::new()).markdown, "");
}

/// What a cell with `source` is drawn from.
fn drawn(source: &str) -> String {
    cell(source).markdown()
}

#[test]
fn a_cell_that_starts_like_a_block_is_drawn_as_text() {
    for (source, expected) in [
        ("-", "\\-"),
        ("- x", "\\- x"),
        ("* note", "\\* note"),
        ("+ x", "\\+ x"),
        ("# of users", "\\# of users"),
        ("> 5 ms", "\\> 5 ms"),
        ("1.", "1\\."),
        ("12) steps", "12\\) steps"),
        ("<br>", "\\<br>"),
        ("<!-- x -->", "\\<!-- x -->"),
        ("```", "\\```"),
        ("~~~ rust", "\\~~~ rust"),
        ("---", "\\---"),
        ("***", "\\***"),
        ("___", "\\___"),
        ("- - -", "\\- - -"),
        ("[a]: /url", "\\[a]: /url"),
    ] {
        assert_eq!(drawn(source), expected, "{source:?}");
    }
}

#[test]
fn a_cell_that_is_text_or_inline_markup_is_drawn_as_written() {
    for source in [
        "Foo",
        "-1",
        "-5 °C",
        "*em* and **strong**",
        "**bold**",
        "`code`",
        "```code``` here",
        "1.5 s",
        "2024-01",
        "<https://example.com>",
        "[link](https://example.com)",
        "a <b>b</b>",
        "~~gone~~",
        "",
    ] {
        assert_eq!(drawn(source), source, "{source:?}");
    }
}

#[test]
fn a_cell_drops_the_pipe_escape_of_the_table_even_in_code() {
    assert_eq!(drawn("`a \\| b`"), "`a | b`");
    assert_eq!(drawn("a \\| b"), "a | b");
}

#[test]
fn the_fade_covers_the_column_cut_at_the_edge() {
    use super::edge_fade;
    let widths = [200., 100., 100., 100.];
    // A view 350 wide cuts the third column 50 in: the fade covers it.
    assert!((edge_fade(&widths, 0., 350., 28.) - 50.).abs() < 0.01);
    // On a column edge, the least fade.
    assert!((edge_fade(&widths, 0., 400., 28.) - 28.).abs() < 0.01);
    // Scrolled by 120, the view ends at 470: the third column ends at 400.
    assert!((edge_fade(&widths, 120., 350., 28.) - 70.).abs() < 0.01);
    // A first column wider than the view: half the view at most.
    assert!((edge_fade(&[900., 100.], 0., 300., 28.) - 150.).abs() < 0.01);
}
