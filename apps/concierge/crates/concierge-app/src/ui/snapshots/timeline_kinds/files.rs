//! The `files-*` scenes: a turn's file grid with few files, which shows
//! them all; with twelve, folded to its first row and shown whole, one of
//! them missing; and with the 106 the owner's turn made. And the
//! `prompt-links` scene: prompts whose links are live.

use ensemblr_ui::timeline::{Changes, Entry, FileLines, FileTile, Line, TileChange, TileKind};

use super::fixtures::{self, chart, line};

/// The colours the charts take in turn.
const COLOURS: [[u8; 3]; 4] = [
    [232, 128, 52],
    [64, 120, 220],
    [52, 168, 120],
    [180, 84, 160],
];

/// The picture the turn created as its `n`th, named `name`. Returns its tile.
fn picture(n: usize, name: &str) -> FileTile {
    let colour = COLOURS[n % COLOURS.len()];
    let bars = [
        30 + (n * 7) % 50,
        40,
        55 + (n * 11) % 40,
        62,
        48,
        70 + n % 20,
    ];
    let bars: Vec<u32> = bars
        .iter()
        .map(|bar| u32::try_from(*bar).unwrap_or(50))
        .collect();
    tile(
        "Brand",
        name,
        "Created",
        TileKind::Picture(Some(chart(colour, &bars))),
    )
}

/// The file `name`, which isn't a picture, saying `detail`. Returns its tile,
/// with its type's icon.
fn file(name: &str, detail: &str) -> FileTile {
    let icon = ensemblr_ui::file_icon::file(name);
    tile("Brand", name, detail, TileKind::File { icon, lines: None })
}

/// A tile for the file `name` in Ada's `folder`, saying `detail`
/// and drawn as `kind`. Returns a created file's tile that opens.
pub(super) fn tile(folder: &str, name: &str, detail: &str, kind: TileKind) -> FileTile {
    FileTile {
        path: format!("/home/ada/{folder}/{name}").into(),
        name: name.to_owned().into(),
        detail: detail.to_owned().into(),
        kind,
        openable: true,
        faded: false,
        tooltip: format!("/home/ada/{folder}/{name}").into(),
        marker: None,
        change: TileChange::Created,
        missing: false,
    }
}

/// An answer, then the turn's files under it.
fn turn(tally: &str, tiles: Vec<FileTile>, all: bool) -> Vec<Line> {
    vec![
        fixtures::answer("a", "The icons are ready, one per size and look."),
        line(
            "outputs",
            Entry::Changes(Changes::Files {
                tally: tally.to_owned().into(),
                tiles,
                all,
            }),
        ),
    ]
}

/// Three pictures: one row, nothing folds.
pub(super) fn three() -> Vec<Line> {
    let tiles = ["icon-dark.png", "icon-light.png", "icon-tinted.png"]
        .iter()
        .enumerate()
        .map(|(n, name)| picture(n, name))
        .collect();
    turn("3 files created", tiles, false)
}

/// Twelve files: nine pictures, a table, a report the turn changed and a
/// picture found missing since.
pub(super) fn twelve(all: bool) -> Vec<Line> {
    let mut tiles: Vec<FileTile> = (0..9)
        .map(|n| picture(n, &format!("icon-{}.png", 16 << (n % 5))))
        .collect();
    let mut gone = picture(9, "draft-icon.png");
    gone.detail = "Missing".into();
    gone.kind = TileKind::Picture(None);
    gone.openable = false;
    gone.faded = true;
    gone.missing = true;
    gone.marker = Some("gone-output");
    tiles.insert(2, gone);
    tiles.push(file("sizes.csv", "Created · CSV · 412 bytes"));
    let mut report = file("brand-guide.pdf", "Changed · PDF · 2.1 MB");
    report.change = TileChange::Changed;
    tiles.push(report);
    turn("11 files created, 1 changed", tiles, all)
}

/// The owner's turn: 104 files created and 2 changed.
pub(super) fn many() -> Vec<Line> {
    let mut tiles: Vec<FileTile> = (0..100)
        .map(|n| picture(n, &format!("sym-{n}.png")))
        .collect();
    tiles.extend((0..4).map(|n| {
        let mut notes = file(&format!("notes-{n}.md"), "Created · Markdown · 1 KB");
        if let TileKind::File { lines, .. } = &mut notes.kind {
            *lines = Some(FileLines::Folded);
        }
        notes
    }));
    for name in ["index.html", "styles.css"] {
        let mut changed = file(name, "Changed · 4 KB");
        changed.change = TileChange::Changed;
        tiles.push(changed);
    }
    turn("104 files created, 2 changed", tiles, false)
}

/// Prompts with links in them, among their other words.
pub(super) fn linked_prompts() -> Vec<Line> {
    vec![
        fixtures::prompt(
            "p",
            "Compare our prices with https://example.com/pricing and www.example.org/plans.",
        ),
        fixtures::answer("a", "Here is how they compare."),
        fixtures::prompt(
            "q",
            "And this long one, which has to wrap inside the bubble: \
             https://docs.example.com/guides/billing/invoices/2026/november/how-to-read-your-invoice?section=totals&lang=en \
             (or write to billing@example.com).",
        ),
    ]
}
