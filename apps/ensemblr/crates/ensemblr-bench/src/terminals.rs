//! The bench's terminals (phase 9, plan §6): each Workspace runs the
//! `printer` run script, [`crate::printer`] at [`LINES_PER_S`], so ten
//! Workspaces print about 200 lines a second in all. The bench's client
//! follows the visible Workspace's at 120 × 30, as the dock would show it,
//! and times the stamps in the rows it is sent, newest first as the
//! Sessions' are (`crate::latency`); the others stay at 80 × 24 with
//! nobody watching. Before the hidden window it stops following, and then
//! it stops them all.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ensemblr_client::{Client, ClientError, StartTerminal, TerminalEvent, TerminalOp};
use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{CellPx, Frame, GridSize, TerminalId};
use ensemblr_fake_harness::{monotonic_nanos, stamps};
use tokio::task::JoinHandle;

use crate::BenchError;

/// The run script's name.
pub(crate) const PRINTER: &str = "printer";

/// Lines a second each printer prints.
pub(crate) const LINES_PER_S: u32 = 20;

/// Every how many lines one is stamped.
pub(crate) const STAMP_EVERY: u32 = 5;

/// The size the visible terminal is followed at.
pub(crate) const VISIBLE: GridSize = GridSize {
    cols: 120,
    rows: 30,
};

/// The cell the bench says it draws.
const CELL: CellPx = CellPx {
    width: 8,
    height: 17,
};

/// A [`BenchError::Run`] for `what`.
fn failed(what: &'static str) -> impl FnOnce(ClientError) -> BenchError {
    move |error| BenchError::Run(format!("{what}: {error}"))
}

/// `.ensemblr/settings.toml` for a bench repo: the printer, `bench` being
/// this binary, as its one run script.
pub(crate) fn settings(bench: &Path) -> Result<String, BenchError> {
    let path = bench.to_str().filter(|path| {
        !path.contains(|character: char| {
            matches!(character, '\'' | '"' | '\\') || character.is_control()
        })
    });
    let Some(path) = path else {
        return Err(BenchError::Setup(format!(
            "the bench's path can't go in a run script: {}",
            bench.display()
        )));
    };
    Ok(format!(
        "[scripts.run.{PRINTER}]\ncommand = \"'{path}' print-lines --per-second {LINES_PER_S} --stamp-every {STAMP_EVERY}\"\n"
    ))
}

/// What the visible terminal's rows showed.
#[derive(Debug, Default)]
pub(crate) struct Seen {
    /// The newest stamp read.
    newest: u64,
    /// Arrival minus stamp, in nanoseconds, while measuring.
    pub(crate) samples: Vec<u64>,
    /// Stamps that arrived before their time, while measuring.
    pub(crate) negative: u64,
    /// Frames received while measuring.
    pub(crate) frames: u64,
    /// Their bytes as JSON, the frame the daemon writes less its envelope.
    pub(crate) bytes: u64,
    /// Times the feed lost the daemon.
    pub(crate) disconnects: u64,
}

impl Seen {
    /// A frame read at `arrival`: each stamp newer than the newest is a
    /// sample. A row the frame repeats, as a scroll or a resubscription
    /// does, counts nothing twice.
    pub(crate) fn frame(&mut self, frame: &Frame, arrival: u64, measuring: bool) {
        if measuring {
            self.frames += 1;
            let bytes = serde_json::to_vec(frame).map_or(0, |json| json.len());
            self.bytes += u64::try_from(bytes).unwrap_or(u64::MAX);
        }
        for row in &frame.rows {
            let text: String = row.runs.iter().map(|run| run.text.as_str()).collect();
            for stamp in stamps(&text) {
                if stamp <= self.newest {
                    continue;
                }
                self.newest = stamp;
                if !measuring {
                    continue;
                }
                match arrival.checked_sub(stamp) {
                    Some(latency) => self.samples.push(latency),
                    None => self.negative += 1,
                }
            }
        }
    }
}

fn lock(seen: &Mutex<Seen>) -> std::sync::MutexGuard<'_, Seen> {
    seen.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The printers, one per Workspace, and the feed of the visible one.
#[derive(Debug)]
pub(crate) struct Printers {
    client: Client,
    terminals: Vec<TerminalId>,
    seen: Arc<Mutex<Seen>>,
    measuring: Arc<AtomicBool>,
    feed: Option<JoinHandle<()>>,
}

impl Printers {
    /// Starts the printer in each of `workspaces` and follows the first
    /// one's at [`VISIBLE`]; none for none.
    pub(crate) async fn start(
        client: &Client,
        workspaces: &[WorkspaceId],
    ) -> Result<Self, BenchError> {
        if workspaces.is_empty() {
            return Ok(Self {
                client: client.clone(),
                terminals: Vec::new(),
                seen: Arc::default(),
                measuring: Arc::new(AtomicBool::new(false)),
                feed: None,
            });
        }
        let mut terminals = Vec::new();
        for workspace in workspaces {
            let start = StartTerminal::Run {
                script: Some(PRINTER.to_owned()),
                restart: false,
            };
            let info = client
                .start_terminal(*workspace, start)
                .await
                .map_err(failed("starting a printer"))?;
            terminals.push(info.id);
        }
        let visible = *terminals
            .first()
            .ok_or_else(|| BenchError::Setup("no Workspace".to_owned()))?;
        let feed = client
            .subscribe_terminal(visible, VISIBLE, CELL, None)
            .await
            .map_err(failed("following a printer"))?;
        // Shown, the dock resizes the terminal to its pane.
        let resize = TerminalOp::Resize {
            size: VISIBLE,
            cell: CELL,
        };
        client
            .terminal_op(visible, resize)
            .await
            .map_err(failed("resizing a printer"))?;
        let (seen, measuring) = (Arc::default(), Arc::new(AtomicBool::new(false)));
        let follow = {
            let (seen, measuring) = (Arc::clone(&seen), Arc::clone(&measuring));
            tokio::spawn(async move {
                let mut feed = feed;
                lock(&seen).frame(feed.first(), monotonic_nanos(), false);
                while let Ok(event) = feed.next().await {
                    let arrival = monotonic_nanos();
                    let on = measuring.load(Ordering::Relaxed);
                    match event {
                        TerminalEvent::Frame(frame) | TerminalEvent::Resubscribed(frame) => {
                            lock(&seen).frame(&frame, arrival, on);
                        }
                        TerminalEvent::Disconnected => lock(&seen).disconnects += 1,
                    }
                }
            })
        };
        Ok(Self {
            client: client.clone(),
            terminals,
            seen,
            measuring,
            feed: Some(follow),
        })
    }

    /// How many there are.
    pub(crate) fn count(&self) -> usize {
        self.terminals.len()
    }

    /// Opens or closes the measured window.
    pub(crate) fn measure(&self, on: bool) {
        self.measuring.store(on, Ordering::SeqCst);
    }

    /// Stops following the visible one: dropping its feed unsubscribes, so
    /// no terminal has a watcher.
    pub(crate) async fn hide(&mut self) {
        if let Some(feed) = self.feed.take() {
            feed.abort();
            // An aborted task answers a cancellation, which is the point.
            let _cancelled = feed.await;
        }
    }

    /// Stops and closes every printer, and answers what the visible one's
    /// feed saw.
    pub(crate) async fn stop(mut self) -> Result<Seen, BenchError> {
        self.hide().await;
        for terminal in &self.terminals {
            self.client
                .stop_terminal(*terminal, true)
                .await
                .map_err(failed("stopping a printer"))?;
        }
        Ok(std::mem::take(&mut *lock(&self.seen)))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use ensemblr_core::terminal::{Frame, GridSize, Modes, Row, Run, ScrollView};

    use super::{Seen, settings};

    fn frame(rows: &[&[&str]]) -> Frame {
        Frame {
            size: GridSize::DEFAULT,
            full: true,
            rows: rows
                .iter()
                .zip(0..)
                .map(|(runs, line)| Row {
                    line,
                    runs: runs
                        .iter()
                        .map(|text| Run {
                            text: (*text).to_owned(),
                            ..Run::default()
                        })
                        .collect(),
                    links: Vec::new(),
                })
                .collect(),
            cursor: None,
            selection: None,
            scroll: ScrollView::default(),
            modes: Modes::default(),
        }
    }

    #[test]
    fn a_rows_stamp_counts_once_though_a_scroll_sends_it_again() {
        let mut seen = Seen::default();

        seen.frame(&frame(&[&[" [[t:100]] ", "line"]]), 1_000, true);
        seen.frame(
            &frame(&[&[" [[t:100]] line"], &[" [[t:300]]", " next"]]),
            1_500,
            true,
        );

        assert_eq!(seen.samples, [900, 1_200]);
        assert_eq!((seen.frames, seen.negative), (2, 0));
        assert!(seen.bytes > 0);
    }

    #[test]
    fn stamps_before_the_window_only_move_the_newest_on() {
        let mut seen = Seen::default();

        seen.frame(&frame(&[&[" [[t:100]]"]]), 1_000, false);
        seen.frame(&frame(&[&[" [[t:100]]"], &[" [[t:5000]]"]]), 2_000, true);

        assert_eq!(seen.samples, [] as [u64; 0]);
        assert_eq!((seen.frames, seen.negative), (1, 1));
    }

    #[test]
    fn the_printer_is_each_repos_run_script_with_this_binarys_path() {
        let toml = settings(Path::new("/var/tmp/b/ensemblr-bench")).unwrap();

        assert_eq!(
            toml,
            "[scripts.run.printer]\ncommand = \"'/var/tmp/b/ensemblr-bench' print-lines --per-second 20 --stamp-every 5\"\n"
        );
        let parsed = ensemblr_core::settings::parse(&toml);
        assert_eq!(parsed.diagnostics, Vec::new());
        let script = parsed.settings.scripts.default_script().unwrap();
        assert_eq!(
            (script.name.as_str(), script.command.as_str()),
            (
                "printer",
                "'/var/tmp/b/ensemblr-bench' print-lines --per-second 20 --stamp-every 5"
            )
        );
        assert!(settings(Path::new("/tmp/it's/bench")).is_err());
        assert!(settings(Path::new("/tmp/a\"b/bench")).is_err());
    }
}
