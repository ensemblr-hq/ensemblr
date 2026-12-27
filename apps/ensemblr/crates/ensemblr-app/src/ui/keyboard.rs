//! What the keyboard tests measure across Ensemblr's views, as Concierge's
//! `ui/keyboard` does for its own: no control under the 28 px floor, a
//! tooltip on every icon-only button, and Tab and Shift+Tab reaching every
//! region of the Main window and Settings, the same stops both ways.

#[cfg(test)]
mod hit_targets;
#[cfg(test)]
mod rows;
#[cfg(test)]
pub(in crate::ui) mod tab_order;
