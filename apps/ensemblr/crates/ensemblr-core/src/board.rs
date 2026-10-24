//! The Board's order (ADR 0105: the daemon's, not the app's). A
//! Workspace's place in its column is a rank: a key that sorts as text, so
//! a card moves between two others by taking a key between theirs, and
//! nothing is renumbered. Two Machines moving cards at once never clash
//! (ADR 0113). Cards sort by `(rank, id)`; the empty rank, which every
//! Workspace starts with, sorts first, by id, so by creation.

/// A key that sorts after `before` and before `after`, as short as it can
/// be: base 62, `0-9A-Za-z`. `None` is the column's end on that side, and
/// both `None` an empty column. `before` sorts below `after`.
#[must_use]
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub fn rank_between(before: Option<&str>, after: Option<&str>) -> String {
    let _ = (before, after);
    unimplemented!("phase 7, Builder B")
}
