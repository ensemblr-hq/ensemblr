//! Synthetic terminal output for the snapshots and the view tests (plan
//! §5.7): what a setup script, a dev server, a colour test and a restored
//! shell print, as the daemon would send it, cut to the grid a view has
//! room for the way a terminal scrolls: the last lines that fit. No PTY.

use ensemblr_core::terminal::{
    CursorShape, CursorView, Frame, GridSize, LinkSpan, Modes, Row, Run, ScrollView, SelectionView,
    Style, TermColor, Underline,
};

/// Lines of output, with where the cursor and the selection sit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Output {
    lines: Vec<Row>,
    /// The last line's width, trailing blanks included: the cursor's
    /// column.
    end: u16,
    /// The cursor sits at the end of the last line.
    cursor: bool,
    /// A selection: its line, first and last column.
    selection: Option<(usize, u16, u16)>,
    /// Lines of history above the first one.
    history: u32,
}

impl Output {
    /// The frame a terminal `size` big shows: the last lines that fit.
    pub(crate) fn frame(&self, size: GridSize) -> Frame {
        let skipped = self.lines.len().saturating_sub(usize::from(size.rows));
        let shown = |at: usize| u16::try_from(at - skipped).ok();
        let rows = self
            .lines
            .iter()
            .enumerate()
            .skip(skipped)
            .filter_map(|(at, row)| {
                Some(Row {
                    line: shown(at)?,
                    ..row.clone()
                })
            })
            .collect();
        let cursor = self
            .lines
            .len()
            .checked_sub(1)
            .filter(|_| self.cursor)
            .and_then(|last| {
                Some(CursorView {
                    line: shown(last)?,
                    col: self.end,
                    shape: CursorShape::Block,
                    wide: false,
                })
            });
        let selection = self.selection.and_then(|(line, start, end)| {
            let line = i32::try_from(line).ok()? - i32::try_from(skipped).ok()?;
            Some(SelectionView {
                start: (line, start),
                end: (line, end),
                block: false,
            })
        });
        Frame {
            size,
            full: true,
            rows,
            cursor,
            selection,
            scroll: ScrollView {
                offset: 0,
                history: self.history + u32::try_from(skipped).unwrap_or(0),
            },
            modes: Modes {
                bracketed_paste: true,
                ..Modes::default()
            },
        }
    }
}

/// `lines` as output, the cursor after the last when `cursor`.
fn output(
    lines: Vec<Line>,
    cursor: bool,
    selection: Option<(usize, u16, u16)>,
    history: u32,
) -> Output {
    Output {
        end: lines.last().map_or(0, |line| line.at),
        lines: lines.into_iter().map(Line::row).collect(),
        cursor,
        selection,
        history,
    }
}

/// A line's runs, laid end to end from column 0.
#[derive(Default)]
struct Line {
    runs: Vec<Run>,
    links: Vec<LinkSpan>,
    at: u16,
}

impl Line {
    fn text(mut self, text: &str, style: Style) -> Self {
        let width = u16::try_from(text.chars().count()).unwrap_or(u16::MAX);
        if !text.trim().is_empty() || style.bg != TermColor::Default {
            self.runs.push(Run {
                col: self.at,
                text: text.to_owned(),
                style,
                wide: false,
            });
        }
        self.at += width;
        self
    }

    fn plain(self, text: &str) -> Self {
        self.text(text, Style::default())
    }

    fn wide(mut self, glyph: &str, style: Style) -> Self {
        self.runs.push(Run {
            col: self.at,
            text: glyph.to_owned(),
            style,
            wide: true,
        });
        self.at += 2;
        self
    }

    fn link(self, url: &str) -> Self {
        let start = self.at;
        let mut line = self.text(
            url,
            Style {
                underline: Underline::Single,
                ..fg(6)
            },
        );
        line.links.push(LinkSpan {
            start,
            end: line.at,
            url: url.to_owned(),
        });
        line
    }

    fn row(self) -> Row {
        Row {
            line: 0,
            runs: self.runs,
            links: self.links,
        }
    }
}

/// A docs server naming its address in plain text, which the daemon
/// detects as a link and nothing underlines until it is hovered.
pub(crate) fn plain_link() -> Output {
    let url = "http://localhost:4000/guide";
    let mut served = line().plain("Docs served at ");
    let start = served.at;
    served = served.plain(url);
    served.links.push(LinkSpan {
        start,
        end: served.at,
        url: url.to_owned(),
    });
    output(vec![plain("$ npm run dev-server"), served], true, None, 0)
}

fn line() -> Line {
    Line::default()
}

fn plain(text: &str) -> Line {
    line().plain(text)
}

fn fg(color: u8) -> Style {
    Style {
        fg: TermColor::Ansi(color),
        ..Style::default()
    }
}

fn bg(color: u8) -> Style {
    Style {
        bg: TermColor::Ansi(color),
        ..Style::default()
    }
}

fn bold(style: Style) -> Style {
    Style {
        bold: true,
        ..style
    }
}

fn dim() -> Style {
    Style {
        dim: true,
        ..Style::default()
    }
}

/// The prompt a zsh in the worktree shows, with the Nerd Font's branch
/// glyph.
fn prompt() -> Line {
    line()
        .text("website", bold(fg(6)))
        .plain(" on ")
        .text("\u{e0a0} you/pricing-page-copy", bold(fg(5)))
        .plain(" ")
        .text("\u{276f}", bold(fg(2)))
        .plain(" ")
}

/// A command line in a script's output.
fn command(text: &str) -> Line {
    line().text("$ ", dim()).plain(text)
}

/// The lines of `npm ci`, then a Prisma client, as a setup script prints
/// them.
fn setup_lines() -> Vec<Line> {
    let warn = |text: &str| {
        line()
            .plain("npm ")
            .text("warn", fg(3))
            .plain(" ")
            .text("deprecated", fg(5))
            .plain(text)
    };
    vec![
        command("npm ci"),
        warn(" inflight@1.0.6: This module is not supported, and leaks memory."),
        warn(" glob@7.2.3: Glob versions prior to v9 are no longer supported"),
        warn(" rimraf@3.0.2: Rimraf versions prior to v4 are no longer supported"),
        plain(""),
        plain("added 812 packages, and audited 813 packages in 14s"),
        plain(""),
        line()
            .text("146", bold(Style::default()))
            .plain(" packages are looking for funding"),
        line()
            .plain("  run ")
            .text("npm fund", bold(Style::default()))
            .plain(" for details"),
        plain(""),
        line()
            .plain("found ")
            .text("0", bold(fg(2)))
            .plain(" vulnerabilities"),
        command("npx prisma generate"),
        plain("Environment variables loaded from .env"),
        line()
            .plain("Prisma schema loaded from ")
            .text("prisma/schema.prisma", fg(6)),
        line()
            .text("\u{2714} Generated Prisma Client", fg(2))
            .plain(" (v5.22.0) to ")
            .text("./node_modules/@prisma/client", fg(6))
            .plain(" in 212ms"),
        command("npx prisma migrate deploy"),
        plain("Datasource \"db\": PostgreSQL database \"website\" at \"localhost:5432\""),
        line()
            .text("2 migrations", bold(Style::default()))
            .plain(" found in prisma/migrations"),
        line()
            .text("Applying migration ", fg(6))
            .plain("`20261019_add_pricing_tiers`"),
    ]
}

/// A setup script running: `npm ci` and a Prisma client.
pub(crate) fn setup() -> Output {
    output(setup_lines(), true, None, 0)
}

/// Returns the same setup after it finished: the last migration applied.
pub(crate) fn setup_finished() -> Output {
    let mut lines = setup_lines();
    lines.push(plain(""));
    lines.push(plain("All migrations have been successfully applied."));
    output(lines, false, None, 0)
}

/// The same setup, stopped at `sudo`'s password prompt.
pub(crate) fn password() -> Output {
    let mut lines = setup_lines();
    lines.truncate(11);
    lines.push(command("sudo systemctl start postgresql"));
    lines.push(plain("[sudo] password for you: "));
    output(lines, true, None, 0)
}

/// Next.js's dev server, listening on 3000.
pub(crate) fn dev_server() -> Output {
    let ready = |text: &str, rest: &str| {
        line()
            .text(" \u{2713}", fg(2))
            .plain(text)
            .text(rest, dim())
    };
    let get = |path: &str, time: &str| {
        line()
            .plain(" GET ")
            .plain(path)
            .text(" 200", fg(2))
            .plain(" in ")
            .plain(time)
    };
    let lines = vec![
        line().text("> ", dim()).plain("website@2.4.0 dev"),
        line().text("> ", dim()).plain("next dev --port 3000"),
        plain(""),
        line().text("  \u{25b2} Next.js 15.0.3", bold(fg(5))),
        line()
            .plain("  - Local:        ")
            .link("http://localhost:3000"),
        line()
            .plain("  - Network:      ")
            .link("http://192.168.1.24:3000"),
        plain("  - Environments: .env.local"),
        plain(""),
        ready(" Starting...", ""),
        ready(" Ready in 1.8s", ""),
        line().text(" \u{25cb}", fg(8)).plain(" Compiling / ..."),
        ready(" Compiled / in 2.4s", " (1204 modules)"),
        get("/", "2611ms"),
        ready(" Compiled /api/health in 312ms", " (612 modules)"),
        get("/api/health", "341ms"),
        get("/pricing", "188ms"),
    ];
    output(lines, false, None, 0)
}

/// The styles the colour test prints, each in its own.
fn styles() -> [(&'static str, Style); 9] {
    [
        ("bold", bold(Style::default())),
        (
            "italic",
            Style {
                italic: true,
                ..Style::default()
            },
        ),
        (
            "underline",
            Style {
                underline: Underline::Single,
                ..Style::default()
            },
        ),
        (
            "double",
            Style {
                underline: Underline::Double,
                ..Style::default()
            },
        ),
        (
            "curly",
            Style {
                underline: Underline::Curly,
                ..fg(1)
            },
        ),
        ("dim", dim()),
        (
            "strike",
            Style {
                strike: true,
                ..Style::default()
            },
        ),
        (
            "inverse",
            Style {
                fg: TermColor::Ansi(15),
                bg: TermColor::Ansi(0),
                ..Style::default()
            },
        ),
        (
            "truecolour",
            Style {
                fg: TermColor::Rgb(0xd9, 0x6c, 0x1e),
                ..Style::default()
            },
        ),
    ]
}

/// A shell after a colour test: the 16 colours, the 256 cube and greys,
/// each style, wide CJK and emoji glyphs, a selection and the cursor.
pub(crate) fn colours() -> Output {
    let swatch = |colors: std::ops::Range<u8>| {
        colors.fold(plain(" "), |row, color| row.text("   ", bg(color)))
    };
    let cube =
        |from: u8| (from..from + 36).fold(plain(" "), |row, color| row.text("  ", bg(color)));
    let grey = (232..=255u8).fold(plain(" "), |row, color| row.text("  ", bg(color)));
    let style_row = styles().into_iter().fold(plain(" "), |row, (text, style)| {
        row.text(text, style).plain("  ")
    });
    let wide_row = ["\u{65e5}", "\u{672c}", "\u{8a9e}"]
        .into_iter()
        .fold(plain(" "), |row, glyph| row.wide(glyph, Style::default()))
        .plain("  ")
        .wide("\u{4e2d}", fg(1))
        .wide("\u{6587}", fg(1))
        .plain("  ")
        .wide("\u{1f680}", Style::default())
        .plain(" ")
        .wide("\u{2705}", Style::default())
        .plain("  wide glyphs take two cells");
    let mut lines = vec![
        prompt().plain("./scripts/colours.sh"),
        swatch(0..8),
        swatch(8..16),
    ];
    lines.extend((0..6u8).map(|step| cube(16 + step * 36)));
    lines.push(grey);
    lines.push(style_row);
    lines.push(wide_row);
    lines.push(plain(
        " Box drawing \u{2500}\u{2502}\u{250c}\u{2510}\u{2514}\u{2518}  Powerline \u{e0b0}\u{e0b2}  Icons \u{f418} \u{f07b} \u{e718}",
    ));
    lines.push(prompt());
    let selected = lines.len() - 3;
    output(lines, true, Some((selected, 1, 21)), 214)
}

/// A shell restored after a daemon restart: the last session's lines, the
/// daemon's dim rule, a fresh prompt.
pub(crate) fn restored() -> Output {
    let rule = "\u{2500}".repeat(240);
    let lines = vec![
        prompt().plain("git status --short"),
        line().text(" M", fg(1)).plain(" src/app/pricing/page.tsx"),
        line()
            .text(" M", fg(1))
            .plain(" src/components/tier-card.tsx"),
        line()
            .text("??", fg(1))
            .plain(" prisma/migrations/20261019_add_pricing_tiers/"),
        prompt().plain("npm test -- tier-card"),
        line()
            .text(
                " PASS ",
                bold(Style {
                    fg: TermColor::Ansi(0),
                    ..bg(2)
                }),
            )
            .plain(" src/components/tier-card.test.tsx"),
        line()
            .plain("Tests:       ")
            .text("6 passed", bold(fg(2)))
            .plain(", 6 total"),
        line().text(&rule, dim()),
        prompt(),
    ];
    output(lines, true, None, 0)
}

/// A fresh shell's prompt.
#[cfg(test)]
pub(crate) fn fresh_shell() -> Output {
    output(vec![prompt()], true, None, 0)
}
