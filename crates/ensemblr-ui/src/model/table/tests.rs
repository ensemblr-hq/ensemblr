use super::{
    Align, Cell, ColumnNeeds, ColumnWidths, Look, Run, Table, WORD_FLOOR_MAX, column_widths,
    grown_width, room_beside, words,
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
fn below_the_floors_the_table_keeps_them_and_scrolls() {
    let layout = column_widths(
        &needs(&[(60., 100.), (500., 500.), (90., 600.)]),
        300.,
        WORD_FLOOR_MAX,
    );
    assert!(layout.scrolls);
    assert_widths(&layout, &[60., WORD_FLOOR_MAX, 90.]);
    assert!((layout.total() - 310.).abs() < 0.01);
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
        // Widening the box never narrows a column.
        if let Some(previous) = previous {
            for (width, before) in layout.widths.iter().zip(previous) {
                assert!(*width >= before - 0.01, "at {available}");
            }
        }
        previous = Some(layout.widths);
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

#[test]
fn a_table_that_fits_its_column_does_not_grow() {
    let columns = needs(&[(40., 100.), (60., 300.)]);
    assert!((grown_width(&columns, 700., 100.) - 700.).abs() < 0.01);
}

#[test]
fn a_table_grows_only_as_wide_as_its_cells_need() {
    let columns = needs(&[(40., 300.), (60., 500.)]);
    let width = grown_width(&columns, 700., 100.);
    assert!((width - 800.).abs() < 0.01, "{width}");
    let layout = column_widths(&columns, width, WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_widths(&layout, &[300., 500.]);
}

#[test]
fn a_table_wider_than_all_the_room_grows_into_it_and_still_wraps() {
    let columns = needs(&[(60., 100.), (80., 600.), (90., 600.)]);
    let width = grown_width(&columns, 700., 100.);
    assert!((width - 900.).abs() < 0.01, "{width}");
    let layout = column_widths(&columns, width, WORD_FLOOR_MAX);
    assert!(!layout.scrolls);
    assert_widths(&layout, &[100., 400., 400.]);
}

#[test]
fn without_room_a_table_keeps_its_column() {
    let columns = needs(&[(60., 100.), (80., 600.), (90., 600.)]);
    assert!((grown_width(&columns, 700., 0.) - 700.).abs() < 0.01);
    assert!((grown_width(&columns, 700., -20.) - 700.).abs() < 0.01);
}

#[test]
fn the_room_beside_a_table_is_the_nearer_edge() {
    assert!((room_beside(300., 1000., (100., 1100.)) - 100.).abs() < 0.01);
    assert!((room_beside(150., 1000., (100., 1100.)) - 50.).abs() < 0.01);
    assert!(room_beside(80., 1000., (100., 1100.)).abs() < 0.01);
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
