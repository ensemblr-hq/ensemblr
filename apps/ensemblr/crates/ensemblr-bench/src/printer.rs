//! `ensemblr-bench print-lines` (phase 9, plan §6): the run script the
//! bench's terminals run. Lines of about 90 columns in SGR colours, a wide
//! glyph on every 10th, and on every `stamp_every`th a stamp ` [[t:N]]` at
//! its start, `N` on `CLOCK_MONOTONIC` as the fake Harness stamps its
//! text, so the bench times them reaching its client. The same binary as
//! the bench, so starting ten costs no compile and no fork storm.

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::time::{Duration, Instant};

use ensemblr_fake_harness::{monotonic_nanos, push_stamp};

/// What fills a line to about 90 columns.
const FILLER: &str = "the quick brown fox jumps over the lazy dog while the bench reads every row";

/// Line `number`, stamped with `stamp` nanoseconds when it is given.
pub(crate) fn line(number: u64, stamp: Option<u64>) -> String {
    let mut line = String::new();
    if let Some(nanos) = stamp {
        // At the start, so a narrow terminal can't wrap it in two.
        push_stamp(&mut line, nanos);
        line.push(' ');
    }
    let colour = 31 + number % 6;
    // Writing into a String can't fail.
    let _infallible = write!(
        line,
        "\x1b[{colour}m{number:>8}\x1b[0m \x1b[1;3{}mprinter\x1b[0m ",
        number % 8
    );
    if number.is_multiple_of(10) {
        line.push_str("界 ");
    }
    let _infallible = writeln!(line, "\x1b[2m{FILLER}\x1b[0m");
    line
}

/// Prints `per_second` lines a second until its terminal goes, every
/// `stamp_every`th stamped (none at 0), on a fixed schedule so a slow
/// write doesn't shift the lines after it.
///
/// # Errors
///
/// None while the terminal is there: a write that fails ends it.
pub fn print_lines(per_second: u32, stamp_every: u32) -> io::Result<()> {
    let period = Duration::from_secs(1) / per_second.max(1);
    let mut out = io::stdout().lock();
    let mut next = Instant::now();
    for number in 1_u64.. {
        let stamped = stamp_every > 0 && number.is_multiple_of(u64::from(stamp_every));
        let text = line(number, stamped.then(monotonic_nanos));
        out.write_all(text.as_bytes())?;
        out.flush()?;
        next += period;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            // Behind: start again from now rather than burst.
            next = now;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ensemblr_fake_harness::stamps;

    use super::line;

    /// The columns `text` takes on screen, its escapes left out and a wide
    /// glyph counted twice.
    fn columns(text: &str) -> usize {
        let mut columns = 0;
        let mut escape = false;
        for character in text.trim_end().chars() {
            match character {
                '\x1b' => escape = true,
                'm' if escape => escape = false,
                _ if escape => {}
                '界' => columns += 2,
                _ => columns += 1,
            }
        }
        columns
    }

    #[test]
    fn a_line_is_about_90_coloured_columns_and_ends_its_colours() {
        for number in [1, 9, 10, 99_999_999] {
            let text = line(number, None);

            assert!(
                (85..=95).contains(&columns(&text)),
                "{number}: {}",
                columns(&text)
            );
            assert!(text.contains("\x1b[3"), "{text:?}");
            assert!(text.ends_with("\x1b[0m\n"), "{text:?}");
        }
        assert!(line(10, None).contains('界') && !line(11, None).contains('界'));
    }

    #[test]
    fn a_stamp_leads_the_line_where_the_bench_reads_it() {
        let text = line(5, Some(123_456_789));

        assert!(text.starts_with(" [[t:123456789]] "), "{text:?}");
        assert_eq!(stamps(&text).collect::<Vec<_>>(), [123_456_789]);
        assert_eq!(stamps(&line(6, None)).count(), 0);
    }
}
