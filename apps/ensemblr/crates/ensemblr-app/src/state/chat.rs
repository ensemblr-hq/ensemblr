//! The chat tabs' GPUI entities (phase 8). Each module is one part's (the
//! phase 8 contracts):
//!
//! - `timeline` (A): [`timeline::SessionTimeline`], one per tab on screen:
//!   the Session's subscription, its window of entries, the list's state,
//!   the live tail parsed as it grows, which rows are expanded;
//! - `pictures`: the resolver of a Session's pictures, through the daemon;
//! - `render_cache` (A): each sealed entry's parsed text, by content, so
//!   nothing is parsed twice and a tab that isn't on screen holds none;
//! - `tabs` (C): [`tabs::TabsModel`], one per Workspace shown lately: its
//!   tabs, the open one's timeline and composer;
//! - `composer` (C): one tab's composer: the field and its tokens, the
//!   popups, attachments on their way, sending.

pub(crate) mod activity;
pub(crate) mod branch;
pub(crate) mod composer;
mod continue_at;
pub(crate) mod new_session;
pub(crate) mod pictures;
pub(crate) mod render_cache;
mod restart;
pub(crate) mod tabs;
mod takes;
pub(crate) mod timeline;
