//! The run script's address detector, fed what the parser prints, so it
//! reads the text the terminal shows and never an escape sequence: a style
//! inside an address, a hyperlink around it, a cancelled string or a line
//! break inside a CSI all reach it as the screen has them. The forms it
//! looks for are [`Scanner`]'s.

use ensemblr_core::terminal::listening::Scanner;

/// How much printed text waits before the scanner reads it: bounds what
/// one read, a run of repeats included, holds.
const BATCH: usize = 4096;

/// Reads a run script's printed text for the first address it listens on.
#[derive(Debug, Default)]
pub(crate) struct Listen {
    scanner: Scanner,
    /// Printed text the scanner hasn't read yet.
    text: Vec<u8>,
    /// The first port found.
    found: Option<u16>,
}

impl Listen {
    /// Takes `text`, printed or a line break, reading a full batch at once.
    pub(crate) fn push(&mut self, text: &[u8]) {
        if self.found.is_some() {
            return;
        }
        self.text.extend_from_slice(text);
        if self.text.len() >= BATCH {
            self.read();
        }
    }

    /// Reads what waits, and answers the first port found so far.
    pub(crate) fn port(&mut self) -> Option<u16> {
        self.read();
        self.found
    }

    /// Hands the waiting text to the scanner, until a port is found.
    fn read(&mut self) {
        if self.found.is_none() {
            self.found = self.scanner.feed(&self.text);
        }
        self.text.clear();
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_core::terminal::{GridSize, Redactor};

    use crate::emulator::Emulator;

    /// What Vite 8 prints for its local address: the arrow green, the label
    /// bold, the address cyan with its port bold.
    const VITE: &[u8] = b"  \x1b[32m\xe2\x9e\x9c\x1b[39m  \x1b[1mLocal\x1b[22m:   \x1b[36mhttp://localhost:\x1b[1m41438\x1b[22m/\x1b[39m\r\n";

    /// A run script's emulator, its address detector on.
    fn run_script() -> Emulator {
        Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), false, true)
    }

    /// The port `chunks`, fed in order, name: the first one any feed reports.
    fn port_of(chunks: &[&[u8]]) -> Option<u16> {
        let mut emu = run_script();
        chunks.iter().find_map(|chunk| emu.feed(chunk).port)
    }

    #[test]
    fn vites_bold_port_is_found() {
        assert_eq!(port_of(&[VITE]), Some(41438));
    }

    #[test]
    fn vites_line_split_anywhere_is_found_once() {
        for split in 1..VITE.len() {
            let (first, second) = VITE.split_at(split);
            let mut emu = run_script();

            let first_port = emu.feed(first).port;
            let second_port = emu.feed(second).port;

            assert_eq!(first_port.or(second_port), Some(41438), "split at {split}");
            assert!(
                first_port.is_none() || second_port.is_none(),
                "split at {split}"
            );
        }
    }

    #[test]
    fn a_port_is_read_through_the_styles_and_links_around_it() {
        for (output, port) in [
            (
                &b"\x1b[4mlocal\x1b[1mhost\x1b[0m\x1b[2m:\x1b[0m3000\r\n"[..],
                3000,
            ),
            (
                b"\x1b[38;2;0;255;0mhttp://127.0.0.1:\x1b[1;4m8080\x1b[m\r\n",
                8080,
            ),
            (
                b"\x1b]8;;http://localhost:9999/\x1b\\http://localhost:4000/\x1b]8;;\x1b\\\r\n",
                4000,
            ),
            (
                b"\x1b]8;;http://localhost:9999/\x07http://localhost:4001/\x1b]8;;\x07\r\n",
                4001,
            ),
            (b"\x1b(B\x1b=localhost:\x1b[?25h5000\r\n", 5000),
            (b"\x1b[1\x18localhost:5001\r\n", 5001),
            (b"\x1b]0;title\x18localhost:5002\r\n", 5002),
            (b"\x1b(]localhost:5003\r\n", 5003),
            (
                b"Example app listening on \x1b[33mport\x1b[39m \x1b[1m3000\x1b[0m\r\n",
                3000,
            ),
        ] {
            assert_eq!(port_of(&[output]), Some(port), "{output:?}");
        }
    }

    #[test]
    fn what_the_screen_never_shows_names_no_port() {
        for output in [
            &b"\x1b]8;;http://localhost:9999/\x07\x1b]8;;\x07\r\n"[..],
            b"\x1b]0;localhost:3000\x07\r\n",
            b"\x1bPlocalhost:3000\x1b\\\r\n",
            b"\x1b_localhost:3000\x1b\\\r\n",
            b"localhost:3000\x1b[1mabc\r\n",
            b"local\x1b[1\nmhost:3000/\r\n",
        ] {
            assert_eq!(port_of(&[output]), None, "{output:?}");
        }
    }

    #[test]
    fn saved_scrollback_names_no_port() {
        let mut emu = run_script();
        emu.preload(b"  Local:   http://localhost:3000/\r\n");

        assert_eq!(emu.feed(b"restarting\r\n").port, None);
        assert_eq!(
            emu.feed(b"  Local:   http://localhost:3001/\r\n").port,
            Some(3001)
        );
    }

    #[test]
    fn a_terminal_that_isnt_a_run_script_reports_no_port() {
        let mut emu = Emulator::new(GridSize::DEFAULT, 1_000_000, Redactor::none(), true, false);

        assert_eq!(emu.feed(VITE).port, None);
    }

    #[test]
    fn a_port_after_a_long_run_of_repeats_is_still_found() {
        let mut output = b"x".to_vec();
        for _ in 0..200 {
            output.extend_from_slice(b"\x1b[200b");
        }
        output.extend_from_slice(b"\r\nListening on port 3002\r\n");

        assert_eq!(port_of(&[&output]), Some(3002));
    }
}
