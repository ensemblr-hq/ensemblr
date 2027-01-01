//! The look Concierge has and Ensemblr can share (ADR 0102, 0104): the
//! theme and fonts, the icons, the window frame and the blur behind its
//! translucent chrome, an agent's Markdown, and small parts the views share.
//!
//! Nothing here knows a Task, a Project or any other app's model. An app
//! calls [`theme::init`] (or [`theme::init_with`] for Ensemblr's
//! [`theme::Look`]) where `gpui_component::init` would go, serves
//! [`assets::Assets`], frames its windows with [`window_frame`], and draws
//! its title band with [`title_bar`], its content panel and raised controls
//! with [`chrome`], and reads the time through [`clock`] (phase 7). Both
//! apps' Settings panes are built from [`settings_parts`] (phase 15), and
//! both step through an agent's Questions with [`question`] (phase 8). Both
//! draw a chat's history through [`timeline`] (ADR 0131), grow their
//! multi-line fields with [`grow`], open their dialogs and confirmations
//! through [`dialog`], every tooltip through [`tooltip`], every split
//! button through [`split_button`], and a composer's dictation through
//! [`dictation`]. Both composers show the model through [`model_trigger`]
//! and change it in [`model_picker`], with the Harnesses' [`harness_mark`]s,
//! and how full the context window is through [`context_ring`].
//! Both list a chat's Connectors in [`connectors`]' panel. A control inside
//! a control (a tab's ×, a field's clear) is a [`nested`] one. Every control's
//! hover, pressed, selected, focus and disabled look comes from [`state`].

#[cfg(target_os = "macos")]
pub mod appkit;
pub mod assets;
mod background_blur;
pub mod bounded_image;
pub mod chrome;
#[cfg(test)]
mod clamp_tests;
pub mod claude_sign_in;
pub mod clock;
pub mod commands;
pub mod composer_frame;
pub mod connectors;
pub mod context_ring;
pub mod copied;
pub mod dialog;
pub mod dictation;
pub mod failures;
#[cfg(feature = "test-support")]
pub mod fake_daemon;
pub mod file_icon;
pub mod focus;
pub mod grow;
pub mod harness_mark;
pub mod highlight;
pub mod icon_size;
pub mod ink;
pub mod keys;
pub mod labels;
pub mod language;
pub mod markdown;
pub mod measure;
pub mod menu;
pub mod menu_fit;
mod model;
pub mod model_picker;
pub mod model_trigger;
pub mod nav_row;
pub mod nested;
pub mod nested_scroll;
pub mod parts;
pub mod paths;
pub mod pill;
pub mod probe;
pub mod question;
pub mod refresh;
pub mod result_list;
pub mod scrollbars;
pub mod settings_parts;
#[cfg(feature = "test-support")]
pub mod snapshots;
#[cfg(any(test, feature = "test-support"))]
pub mod source_scan;
pub mod space;
pub mod split_button;
pub mod star_invite;
pub mod state;
pub mod status_mark;
pub mod tab_strip;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod theme;
pub mod timeline;
pub mod title_bar;
pub mod toast;
pub mod tooltip;
pub mod trade_mark;
pub mod type_ramp;
pub mod updates;
pub mod window_frame;
mod words;
