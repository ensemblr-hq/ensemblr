//! The chat tabs (phase 8): what the centre shows for a Workspace. Each
//! module is one part's (the phase 8 contracts):
//!
//! - `view` (C): [`view::ChatTabsView`], the shown Workspace's tab strip,
//!   its open tab's timeline and, under it, the composer or the card that
//!   replaces it, each its own cached view, so a keystroke redraws the
//!   composer alone and a streamed delta the timeline alone;
//! - `timeline` (A): the virtualized timeline, its scrolling, the Jump to
//!   latest control; its `row` and `empty` modules are B's;
//! - `attention` (B): the approval and question cards;
//! - `composer` (C): the composer;
//! - `sub_agent`: the read-only strip in a sub-agent's composer's place;
//! - `tabs` (C): the tab strip.

pub(crate) mod activity;
pub(crate) mod attachment;
pub(crate) mod attention;
pub(crate) mod composer;
pub(crate) mod start_problem;
pub(crate) mod sub_agent;
pub(crate) mod tabs;
pub(crate) mod timeline;
pub(crate) mod view;
