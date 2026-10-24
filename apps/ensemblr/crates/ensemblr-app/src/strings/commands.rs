//! Each command's label and each reason one is disabled (phase 7,
//! Builder B). The menu bar, the in-app menus, the tray and the palette
//! show these.

use crate::command::{CommandId, DisabledReason};

/// What `id` is called in every menu.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn label(id: CommandId) -> &'static str {
    let _ = id;
    unimplemented!("phase 7, Builder B")
}

/// Why a command is disabled, for its tooltip and the palette.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn reason(reason: DisabledReason) -> &'static str {
    let _ = reason;
    unimplemented!("phase 7, Builder B")
}
