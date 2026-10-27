//! Whether the compositor offers wlr-layer-shell, for Settings'
//! Diagnostics. It asks once, on a Wayland connection of its own, and keeps
//! the answer: a compositor doesn't gain or lose the protocol while it runs.

use std::sync::OnceLock;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::{Connection, Dispatch, QueueHandle};

use crate::model::diagnostics::{LAYER_SHELL_GLOBAL, LayerShell};

/// The answer, once asked.
static FOUND: OnceLock<LayerShell> = OnceLock::new();

/// Whether the compositor offers a layer shell. The first call asks it and
/// blocks for a round trip, so call it off the UI thread.
pub(crate) fn probe() -> LayerShell {
    FOUND.get_or_init(ask).clone()
}

fn ask() -> LayerShell {
    let Ok(connection) = Connection::connect_to_env() else {
        return LayerShell::NotWayland;
    };
    match registry_queue_init::<Registry>(&connection) {
        Ok((globals, _queue)) => {
            let offered = globals.contents().with_list(|list| {
                list.iter()
                    .any(|global| global.interface == LAYER_SHELL_GLOBAL)
            });
            if offered {
                LayerShell::Available
            } else {
                LayerShell::Missing
            }
        }
        Err(error) => LayerShell::Unknown(error.to_string()),
    }
}

/// Holds nothing: the global list is all the probe reads.
struct Registry;

impl Dispatch<WlRegistry, GlobalListContents> for Registry {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
