//! The look Concierge has and Ensemblr can share (ADR 0102, 0104): the
//! theme and fonts, the icons, the window frame and the blur behind its
//! translucent chrome, Claude's Markdown, and small parts the views share.
//!
//! Nothing here knows a Task, a Project or any other app's model. An app
//! calls [`theme::init`] where `gpui_component::init` would go, serves
//! [`assets::Assets`], and frames its windows with [`window_frame`].

#[cfg(target_os = "macos")]
pub mod appkit;
pub mod assets;
mod background_blur;
pub mod markdown;
mod model;
pub mod parts;
#[cfg(feature = "test-support")]
pub mod snapshots;
pub mod theme;
pub mod window_frame;
