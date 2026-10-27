//! The diff fixture (phase 10, plan §4). When the app is measured, the
//! first repo's base gets `big.rs` and `big.ts`, 12,000 lines each, and
//! [`SMALL`] small files. The visible Workspace's worktree then changes
//! 4,800 lines of each big file in 400 hunks, about 13,000 rows unified,
//! and every small file, so its Changes list has length too. The app
//! opens the big files' diffs and scrolls through them; each ends in a
//! comment line, which a cold open rewrites.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

/// The big files, by their path in the repo.
pub(crate) const BIG: [&str; 2] = ["big.rs", "big.ts"];

/// How many small files change.
const SMALL: usize = 1000;

/// Six-line blocks in each big file.
const BLOCKS: usize = 2000;

/// Under the root, once the visible worktree has its changes.
const MARKER: &str = "diff-fixture";

/// A big file, Rust or TypeScript, as the base has it or as the worktree
/// changes it.
fn big(rust: bool, changed: bool) -> String {
    let mut text = String::with_capacity(BLOCKS * 220);
    for block in 0..BLOCKS {
        // Three blocks of every five change, four lines each: 400 hunks.
        let edit = changed && block % 5 < 3;
        let (verb, name, bias) = if edit {
            ("Shifts", "shifted", 7)
        } else {
            ("Scales", "value", 3)
        };
        // Writing into a String can't fail.
        let _infallible = if rust {
            let op = if edit { "wrapping_add" } else { "wrapping_mul" };
            write!(
                text,
                "/// {verb} an input by {block}, then folds it.\n\
                 pub fn {name}_{block}(input: u64) -> u64 {{\n    \
                 let scaled = input.{op}({block});\n    \
                 if scaled % 2 == 0 {{ scaled / 2 }} else {{ scaled * {bias} + 1 }}\n\
                 }}\n\n"
            )
        } else {
            let op = if edit { '+' } else { '*' };
            write!(
                text,
                "/** {verb} an input by {block}, then folds it. */\n\
                 export function {name}_{block}(input: number): number {{\n  \
                 const scaled = input {op} {block};\n  \
                 return scaled % 2 === 0 ? scaled / 2 : scaled * {bias} + 1;\n\
                 }}\n\n"
            )
        };
    }
    text.push_str("// The fixture ends here.\n");
    text
}

/// The `index`th small file's path and text.
fn small(index: usize, changed: bool) -> (String, String) {
    let value = if changed { index + 1 } else { index };
    (
        format!("src/many/m{index}.rs"),
        format!("pub const M{index}: usize = {value};\n"),
    )
}

/// Writes every file of the fixture under `dir`, as the base has it or as
/// the worktree changes it.
fn write_all(dir: &Path, changed: bool) -> io::Result<()> {
    fs::create_dir_all(dir.join("src/many"))?;
    for (file, rust) in BIG.into_iter().zip([true, false]) {
        fs::write(dir.join(file), big(rust, changed))?;
    }
    for index in 0..SMALL {
        let (path, text) = small(index, changed);
        fs::write(dir.join(path), text)?;
    }
    Ok(())
}

/// Puts the fixture's base into `repo`, before its first commit.
pub(crate) fn seed_base(repo: &Path) -> io::Result<()> {
    write_all(repo, false)
}

/// Changes the fixture in `worktree`, the visible Workspace's, and marks
/// `root` as having it.
pub(crate) fn change(worktree: &Path, root: &Path) -> io::Result<()> {
    write_all(worktree, true)?;
    fs::write(root.join(MARKER), "")
}

/// Whether the visible Workspace under `root` has the fixture's changes.
pub(crate) fn present(root: &Path) -> bool {
    root.join(MARKER).is_file()
}

#[cfg(test)]
mod tests {
    use super::{BIG, BLOCKS, big};

    #[test]
    fn each_big_file_is_12_000_lines_with_4_800_changed_in_400_runs() {
        for (file, rust) in BIG.into_iter().zip([true, false]) {
            let (base, changed) = (big(rust, false), big(rust, true));
            let pairs: Vec<(&str, &str)> = base.lines().zip(changed.lines()).collect();
            assert_eq!(base.lines().count(), BLOCKS * 6 + 1, "{file}");
            assert_eq!(changed.lines().count(), base.lines().count(), "{file}");
            let edited = pairs.iter().filter(|(old, new)| old != new).count();
            assert_eq!(edited, 4_800, "{file}");
            // A run of changes ends where six unchanged lines follow: a hunk.
            let mut runs = 0;
            let mut quiet = usize::MAX;
            for (old, new) in &pairs {
                if old == new {
                    quiet = quiet.saturating_add(1);
                } else {
                    if quiet > 6 {
                        runs += 1;
                    }
                    quiet = 0;
                }
            }
            assert_eq!(runs, 400, "{file}");
            assert!(base.ends_with("// The fixture ends here.\n"), "{file}");
        }
    }
}
