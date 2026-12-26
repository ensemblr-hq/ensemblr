//! A test run read from what a command printed, for the line's "612
//! passed · 2 failed" and the failed tests it lists once opened: cargo's
//! test harness, nextest, pytest, and jest or vitest. Anything else is
//! plain output.

use ensemblr_ui::timeline::TestRun;

/// The test run `output` reports, if it reports one.
pub(super) fn read(output: &str) -> Option<TestRun> {
    let cargo: Vec<&str> = output
        .lines()
        .filter(|line| line.trim_start().starts_with("test result:"))
        .collect();
    let (passed, failed) = if cargo.is_empty() {
        output
            .lines()
            .rev()
            .find(|line| is_summary(line))
            .map(tally)?
    } else {
        // Each test binary prints its own result: they add up.
        cargo
            .iter()
            .map(|line| tally(line))
            // Saturating: the counts come from what an agent ran, and an
            // overflow would panic the render with overflow checks on.
            .fold((0_usize, 0_usize), |(p, f), (dp, df)| {
                (p.saturating_add(dp), f.saturating_add(df))
            })
    };
    Some(TestRun {
        passed,
        failed,
        failures: output.lines().filter_map(failure).map(Into::into).collect(),
    })
}

/// Whether `line` is a runner's closing summary.
fn is_summary(line: &str) -> bool {
    let line = line.trim();
    let counts = line.contains(" passed") || line.contains(" failed");
    // nextest, pytest's rule, jest's and vitest's "Tests" line.
    counts
        && (line.contains("tests run:")
            || line.starts_with('=')
            || line.starts_with("Tests:")
            || line.starts_with("Tests "))
}

/// The passed and failed counts on a summary line: each the number before
/// its word.
fn tally(line: &str) -> (usize, usize) {
    let words: Vec<&str> = line
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '|' | '(' | ')'))
        .filter(|word| !word.is_empty())
        .collect();
    let before = |word: &str| {
        words
            .windows(2)
            .filter_map(|pair| match pair {
                [number, said] if said.trim_end_matches('.') == word => {
                    number.parse::<usize>().ok()
                }
                _ => None,
            })
            .fold(0, usize::saturating_add)
    };
    (before("passed"), before("failed"))
}

/// What jest titles the block of logs it buffered, under the same bullet as a
/// failed test.
const JEST_CONSOLE: &str = "Console";

/// The test `line` says failed, if it says one did: its name. Cargo writes
/// `test path::name ... FAILED`, nextest `FAIL [   0.004s] crate path::name`,
/// pytest `FAILED tests/test_a.py::test_b - AssertionError` and jest
/// `● Suite › name`.
fn failure(line: &str) -> Option<String> {
    let line = line.trim();
    if let Some(name) = line
        .strip_prefix("test ")
        .and_then(|rest| rest.strip_suffix(" ... FAILED"))
    {
        return Some(name.to_owned());
    }
    if let Some(rest) = line.strip_prefix("FAIL [") {
        return rest.split_whitespace().last().map(str::to_owned);
    }
    if let Some(rest) = line.strip_prefix("FAILED ") {
        return rest.split(" - ").next().map(|name| name.trim().to_owned());
    }
    line.strip_prefix("● ")
        .filter(|name| *name != JEST_CONSOLE)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::read;

    fn counts(output: &str) -> Option<(usize, usize, Vec<String>)> {
        read(output).map(|run| {
            let failures = run.failures.iter().map(ToString::to_string).collect();
            (run.passed, run.failed, failures)
        })
    }

    #[test]
    fn cargo_test_adds_up_each_binarys_result() {
        let output = "running 3 tests\ntest a::b ... ok\ntest a::c ... FAILED\n\
            test result: FAILED. 2 passed; 1 failed; 0 ignored\n\
            test result: ok. 10 passed; 0 failed; 0 ignored";
        assert_eq!(counts(output), Some((12, 1, vec!["a::c".to_owned()])));
    }

    #[test]
    fn nextest_pytest_and_jest_report_their_counts_and_failures() {
        let nextest = "        FAIL [   0.004s] ensemblr-app model::x::breaks\n\
            Summary [   1.234s] 612 tests run: 610 passed, 2 failed, 0 skipped";
        assert_eq!(
            counts(nextest),
            Some((610, 2, vec!["model::x::breaks".to_owned()]))
        );
        let pytest = "FAILED tests/test_a.py::test_b - AssertionError\n\
            ===== 1 failed, 41 passed in 0.52s =====";
        assert_eq!(
            counts(pytest),
            Some((41, 1, vec!["tests/test_a.py::test_b".to_owned()]))
        );
        let jest = "  ● Login › redirects\nTests:       1 failed, 12 passed, 13 total";
        assert_eq!(
            counts(jest),
            Some((12, 1, vec!["Login › redirects".to_owned()]))
        );
    }

    #[test]
    fn jests_console_block_is_no_failed_test() {
        let jest = "  ● Console\n\n    console.log\n      hi\n\nTests:       1 passed, 1 total";
        assert_eq!(counts(jest), Some((1, 0, Vec::new())));
    }

    #[test]
    fn counts_past_usize_saturate_instead_of_panicking() {
        let max = usize::MAX;
        let cargo =
            format!("test result: ok. {max} passed; 0 failed\ntest result: ok. 1 passed; 0 failed");
        assert_eq!(counts(&cargo), Some((max, 0, Vec::new())));
        let line = format!("Tests: {max} passed, 1 passed, 0 failed");
        assert_eq!(counts(&line), Some((max, 0, Vec::new())));
    }

    #[test]
    fn other_output_is_no_test_run() {
        assert_eq!(counts("Compiling ensemblr-app\nFinished dev"), None);
        assert_eq!(counts("3 passed the bar"), None);
    }
}
