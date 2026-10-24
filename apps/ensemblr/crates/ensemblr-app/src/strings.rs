//! Every word the UI shows (ADR 0115: English first, one module, the
//! daemon sends codes): one function per thing named, one match arm per
//! code, so a new code doesn't compile until it has its words. The tray,
//! the menus, the palette and the notifications use the same functions.

pub(crate) mod board;
pub(crate) mod commands;
pub(crate) mod failures;
pub(crate) mod notices;
pub(crate) mod review;
pub(crate) mod shell;
pub(crate) mod sidebar;
pub(crate) mod terminals;
pub(crate) mod tray;
