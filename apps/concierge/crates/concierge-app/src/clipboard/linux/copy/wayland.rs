//! Owning the clipboard on Wayland, over `ext-data-control-v1` or wlroots'
//! older `zwlr-data-control-unstable-v1`, the protocols the clipboard's file
//! list is read over. Data control sets the selection without keyboard
//! focus, on a connection of the app's own, so GPUI's is never touched.

use std::fmt::Display;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::thread;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{
    self, ExtDataControlDeviceV1,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::ExtDataControlOfferV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::{
    self, ExtDataControlSourceV1,
};
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_device_v1::{
    self, ZwlrDataControlDeviceV1,
};
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_manager_v1::ZwlrDataControlManagerV1;
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::ZwlrDataControlOfferV1;
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_source_v1::{
    self, ZwlrDataControlSourceV1,
};

use super::{CopyError, Format, bytes_for, write_paste};

/// Makes the app the clipboard's owner, offering `formats`, and leaves a
/// thread serving them until another owner takes over.
pub(super) fn own(formats: Arc<[Format]>) -> Result<(), CopyError> {
    let connection =
        Connection::connect_to_env().map_err(|error| CopyError::NoWayland(error.to_string()))?;
    let (globals, mut queue) = registry_queue_init::<Owner>(&connection).map_err(failed)?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).map_err(failed)?;
    let selection = if let Ok(manager) =
        globals.bind::<ExtDataControlManagerV1, _, _>(&handle, 1..=1, ())
    {
        let source = manager.create_data_source(&handle, ());
        let device = manager.get_data_device(&seat, &handle, ());
        Selection::Ext { source, device }
    } else if let Ok(manager) = globals.bind::<ZwlrDataControlManagerV1, _, _>(&handle, 1..=1, ()) {
        let source = manager.create_data_source(&handle, ());
        let device = manager.get_data_device(&seat, &handle, ());
        Selection::Wlr { source, device }
    } else {
        return Err(CopyError::NoDataControl);
    };
    for format in formats.iter() {
        selection.offer(format.mime_type);
    }
    selection.set();
    let mut owner = Owner {
        formats,
        selection: Some(selection),
    };
    queue.roundtrip(&mut owner).map_err(failed)?;
    if owner.selection.is_none() {
        return Err(CopyError::Taken);
    }
    thread::Builder::new()
        .name("clipboard-picture".to_owned())
        .spawn(move || serve(&mut queue, &mut owner))
        .map(drop)
        .map_err(CopyError::Thread)
}

fn failed(error: impl Display) -> CopyError {
    CopyError::Wayland(error.to_string())
}

/// Answers pastes until the selection is someone else's or the connection
/// fails.
fn serve(queue: &mut EventQueue<Owner>, owner: &mut Owner) {
    while owner.selection.is_some() {
        if let Err(error) = queue.blocking_dispatch(owner) {
            tracing::warn!(%error, "the clipboard's Wayland connection failed");
            return;
        }
    }
    tracing::debug!("the copied picture is no longer on the clipboard");
}

/// The selection the app set, through whichever protocol the compositor
/// speaks.
enum Selection {
    Ext {
        source: ExtDataControlSourceV1,
        device: ExtDataControlDeviceV1,
    },
    Wlr {
        source: ZwlrDataControlSourceV1,
        device: ZwlrDataControlDeviceV1,
    },
}

impl Selection {
    fn offer(&self, mime_type: &str) {
        match self {
            Self::Ext { source, .. } => source.offer(mime_type.to_owned()),
            Self::Wlr { source, .. } => source.offer(mime_type.to_owned()),
        }
    }

    fn set(&self) {
        match self {
            Self::Ext { source, device } => device.set_selection(Some(source)),
            Self::Wlr { source, device } => device.set_selection(Some(source)),
        }
    }

    fn destroy(&self) {
        match self {
            Self::Ext { source, device } => {
                source.destroy();
                device.destroy();
            }
            Self::Wlr { source, device } => {
                source.destroy();
                device.destroy();
            }
        }
    }
}

/// The app as the clipboard's owner: what it offers, and the selection
/// while it is still the app's.
struct Owner {
    formats: Arc<[Format]>,
    selection: Option<Selection>,
}

impl Owner {
    /// An app pasting asks for the picture as `mime_type`, to be written
    /// into `fd`.
    fn send(&self, mime_type: &str, fd: OwnedFd) {
        let Some(bytes) = bytes_for(&self.formats, mime_type) else {
            tracing::debug!(
                mime_type,
                "a paste asked for a type the picture isn't offered as"
            );
            return;
        };
        if let Err(error) = write_paste(fd, bytes) {
            tracing::debug!(%error, mime_type, "couldn't hand the copied picture to a paste");
        }
    }

    /// Another owner took the clipboard, or the seat went away.
    fn let_go(&mut self) {
        if let Some(selection) = self.selection.take() {
            selection.destroy();
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Owner {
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

delegate_noop!(Owner: ignore WlSeat);
delegate_noop!(Owner: ExtDataControlManagerV1);
delegate_noop!(Owner: ZwlrDataControlManagerV1);
delegate_noop!(Owner: ignore ExtDataControlOfferV1);
delegate_noop!(Owner: ignore ZwlrDataControlOfferV1);

impl Dispatch<ExtDataControlSourceV1, ()> for Owner {
    fn event(
        owner: &mut Self,
        _: &ExtDataControlSourceV1,
        event: ext_data_control_source_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_source_v1::Event::Send { mime_type, fd } => owner.send(&mime_type, fd),
            ext_data_control_source_v1::Event::Cancelled => owner.let_go(),
            _ => {}
        }
    }
}

impl Dispatch<ZwlrDataControlSourceV1, ()> for Owner {
    fn event(
        owner: &mut Self,
        _: &ZwlrDataControlSourceV1,
        event: zwlr_data_control_source_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_data_control_source_v1::Event::Send { mime_type, fd } => {
                owner.send(&mime_type, fd);
            }
            zwlr_data_control_source_v1::Event::Cancelled => owner.let_go(),
            _ => {}
        }
    }
}

/// The device announces every selection, the app's own included; the offers
/// it makes for them are let go of at once.
impl Dispatch<ExtDataControlDeviceV1, ()> for Owner {
    fn event(
        owner: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_data_control_device_v1::Event::Selection { id: Some(offer) }
            | ext_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } => {
                offer.destroy();
            }
            ext_data_control_device_v1::Event::Finished => owner.let_go(),
            _ => {}
        }
    }

    event_created_child!(Owner, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, ()),
    ]);
}

impl Dispatch<ZwlrDataControlDeviceV1, ()> for Owner {
    fn event(
        owner: &mut Self,
        _: &ZwlrDataControlDeviceV1,
        event: zwlr_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_data_control_device_v1::Event::Selection { id: Some(offer) }
            | zwlr_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } => {
                offer.destroy();
            }
            zwlr_data_control_device_v1::Event::Finished => owner.let_go(),
            _ => {}
        }
    }

    event_created_child!(Owner, ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, ()),
    ]);
}
