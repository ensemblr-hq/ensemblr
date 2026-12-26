//! One timeline for both apps (ADR 0131, `docs/timeline.md`): a plain
//! view-model each app maps its own events into ([`model`]), and the
//! components that draw it ([`Column`]). What differs between the apps is a
//! [`Preset`], never a fork: it sets wording and density, and no field of
//! it changes a layout rule.
//!
//! An app lays its history out as [`Line`]s, hands each row to
//! [`Column::row`] inside its own list, and acts on the user's presses
//! through the [`Actions`] it supplies; the components never call a client.
//! The column's spacing is [`spacing::gap_above`]'s, and a turn handed in
//! whole settles with [`settle`]. Beside the column, [`rail::Rail`] ticks
//! the user's prompts to jump between them; its module says how to add it.

pub mod actions;
pub mod chips;
mod draw;
pub mod image_read;
pub mod model;
pub mod preset;
pub mod rail;
pub mod read_pictures;
mod settle;
pub mod shell_words;
pub mod spacing;
mod unified;
pub mod words;

/// Lucide's branch (ISC licence, `crates/ensemblr-ui/assets/icons/LICENSE-LUCIDE`),
/// which the timeline and the app's text menu draw.
pub const GIT_BRANCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="6" x2="6" y1="3" y2="15"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/></svg>"##;

pub use self::actions::{Actions, FileAction, FilePlace, FilesPress, OpenTab, TabShown, TextPart};
pub use self::draw::work_breath as breath;
pub use self::draw::{
    CONTINUE_AT_RESET_OFF, CONTINUE_AT_RESET_ON, Column, GUTTER, LONE_TILE, NEEDS_YOU_EDGE,
    PREVIEW_HEIGHT, READING_WIDTH, ROW_GROUP, SNIPPET_LINES, STEP_INDENT, TILE, approval_card,
    fold_lift, folded_row, tile_size, verbatim_style,
};
pub use self::model::*;
pub use self::preset::{
    ChangesShown, Durations, InputShown, Preset, RichResults, Sending, Target, ToolLine,
};
pub use self::read_pictures::ReadPictures;
pub use self::settle::{Folded, Part, fold};
pub use self::unified::unified_lines;

#[cfg(test)]
mod tests;
