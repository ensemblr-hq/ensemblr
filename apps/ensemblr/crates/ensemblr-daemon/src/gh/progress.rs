//! A clone's output, cut into [`CloneLine`]s as it arrives: git redraws
//! its progress with carriage returns, so a run of them keeps only its
//! last, and the log shows one updating `Receiving objects: 45%` line
//! rather than hundreds.

use ensemblr_protocol::settings::CloneLine;

/// The longest line kept, in bytes; git's are far shorter.
const LINE_MAX: usize = 400;

/// What git and `gh` start a line with when something failed.
const PROBLEMS: [&str; 4] = ["fatal:", "error:", "ERROR:", "GraphQL:"];

/// Cuts one stream into lines.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    pending: Vec<u8>,
}

impl Lines {
    /// The lines `bytes` finished. Of several progress lines in a row only
    /// the last is kept: each replaces the one before. A carriage return
    /// at the very end waits for the next bytes, which may make it `\r\n`.
    pub(crate) fn feed(&mut self, bytes: &[u8]) -> Vec<CloneLine> {
        self.pending.extend_from_slice(bytes);
        let mut out: Vec<CloneLine> = Vec::new();
        let mut rest: &[u8] = &self.pending;
        // One line off the front per pass, while its end is known.
        while let Some(at) = rest.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
            let Some((text, end)) = rest.split_at_checked(at) else {
                break;
            };
            let (open, after) = match end {
                [b'\r', b'\n', after @ ..] => (false, after),
                // It may be the start of `\r\n`: wait for what follows.
                [b'\r'] | [] => break,
                [b'\r', after @ ..] => (true, after),
                [_, after @ ..] => (false, after),
            };
            push(&mut out, text, open);
            rest = after;
        }
        let taken = self.pending.len().saturating_sub(rest.len());
        self.pending.drain(..taken);
        // A line with no end in sight goes out as it is.
        if self.pending.len() > LINE_MAX {
            push(&mut out, &self.pending, true);
            self.pending.clear();
        }
        out
    }

    /// What is left once the stream ended.
    pub(crate) fn finish(&mut self) -> Option<CloneLine> {
        let mut out = Vec::new();
        let rest = std::mem::take(&mut self.pending);
        let rest = rest.strip_suffix(b"\r").unwrap_or(&rest);
        push(&mut out, rest, false);
        out.pop()
    }
}

/// Adds `bytes` as a line to `out`, replacing an open one before it; an
/// empty line adds nothing.
fn push(out: &mut Vec<CloneLine>, bytes: &[u8], open: bool) {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_end();
    if text.is_empty() {
        return;
    }
    if out.last().is_some_and(|last| last.open) {
        out.pop();
    }
    out.push(line(text, open));
}

/// `text` as a line, cut to [`LINE_MAX`].
pub(crate) fn line(text: &str, open: bool) -> CloneLine {
    // The last whole character that fits.
    let end = text
        .char_indices()
        .map(|(at, c)| at + c.len_utf8())
        .take_while(|end| *end <= LINE_MAX)
        .last()
        .unwrap_or(0);
    let text = text.get(..end).unwrap_or_default();
    CloneLine {
        text: text.to_owned(),
        open,
        problem: PROBLEMS.iter().any(|said| text.starts_with(said)),
    }
}

#[cfg(test)]
mod tests {
    use super::Lines;

    fn texts(lines: &[ensemblr_protocol::settings::CloneLine]) -> Vec<(&str, bool)> {
        lines
            .iter()
            .map(|line| (line.text.as_str(), line.open))
            .collect()
    }

    #[test]
    fn a_run_of_progress_keeps_only_its_last_line() {
        let mut lines = Lines::default();

        let fed = lines.feed(
            b"Cloning into 'demo'...\nReceiving objects:  10% (1/10)\rReceiving objects:  45% (4/10)\r",
        );

        assert_eq!(
            texts(&fed),
            [
                ("Cloning into 'demo'...", false),
                ("Receiving objects:  10% (1/10)", true)
            ],
            "the last carriage return waits for what follows it"
        );
        let more = lines.feed(b"Receiving objects: 100% (10/10), done.\n");
        assert_eq!(
            texts(&more),
            [("Receiving objects: 100% (10/10), done.", false)],
            "45% was replaced before it went out"
        );
    }

    #[test]
    fn crlf_ends_a_line_even_split_across_reads() {
        let mut lines = Lines::default();

        let first = lines.feed(b"remote: Enumerating objects: 5, done.\r");
        let second = lines.feed(b"\nfatal: repository not found\n");

        assert_eq!(texts(&first), Vec::<(&str, bool)>::new());
        assert_eq!(
            texts(&second),
            [
                ("remote: Enumerating objects: 5, done.", false),
                ("fatal: repository not found", false)
            ]
        );
        assert!(second[1].problem);
        assert!(!second[0].problem);
    }

    #[test]
    fn what_is_left_at_the_end_is_a_line() {
        let mut lines = Lines::default();

        assert_eq!(
            texts(&lines.feed(b"Updating files:  50%")),
            Vec::<(&str, bool)>::new()
        );
        let last = lines.finish().unwrap();

        assert_eq!(last.text, "Updating files:  50%");
        assert!(!last.open);
        assert!(lines.finish().is_none());
    }

    #[test]
    fn a_line_without_an_end_goes_out_cut_short() {
        let mut lines = Lines::default();

        let fed = lines.feed("é".repeat(300).as_bytes());

        assert_eq!(fed.len(), 1);
        assert!(fed[0].text.len() <= super::LINE_MAX);
    }
}
