//! A tab's timeline as plain data (phase 8, Builder A):
//!
//! - `window`: the bounded window of entries a tab holds, oldest first,
//!   and the row operations each change makes, as index arithmetic, so a
//!   list splices only what changed (O(changed), never O(history));
//! - `rows`: what each row shows, [`Row`] and [`EntryRow`], the seam with
//!   Builder B's renderers;
//! - `live`: the blocks the Harness is still writing, folded from the
//!   feed's `Begin`, `Append` and `Entry { completes }`;
//! - `prompts`: every prompt of the Session, the rows' and the ones past
//!   them, as the rail ticks them.
//!
//! The timeline is append only (phase 6): a row stands for one top-level
//! entry, and the entries that complete it follow it in the store and are
//! paired here, by call or request id.

pub(crate) mod lines;
pub(crate) mod live;
pub(crate) mod prompts;
pub(crate) mod rows;
pub(crate) mod window;

pub(crate) use rows::Row;
