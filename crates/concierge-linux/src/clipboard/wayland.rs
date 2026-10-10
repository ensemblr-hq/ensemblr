//! The clipboard's file list from the compositor, over `ext-data-control-v1`
//! or wlroots' older `zwlr-data-control-unstable-v1`. Unlike
//! `wl_data_device`, data control needs no keyboard focus and takes no part
//! in drag and drop, so the read runs on a connection of its own and leaves
//! GPUI's, and the composer's file drop, alone.

use std::fmt::Display;
use std::io;
use std::os::fd::{AsFd as _, BorrowedFd, OwnedFd};
use std::sync::Mutex;
use std::time::Instant;

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::{
    Connection, Dispatch, Proxy as _, QueueHandle, delegate_noop, event_created_child,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{
    self, ExtDataControlDeviceV1,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::{
    self, ExtDataControlOfferV1,
};
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_device_v1::{
    self, ZwlrDataControlDeviceV1,
};
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_manager_v1::ZwlrDataControlManagerV1;
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_offer_v1::{
    self, ZwlrDataControlOfferV1,
};

use super::{FILE_LIST_TYPES, ReadError, read_pipe};

/// The clipboard's file list as its owner writes it: `None` when the
/// clipboard holds none. Gives up on the owner at `deadline`.
pub(super) fn file_list(deadline: Instant) -> Result<Option<Vec<u8>>, ReadError> {
    let connection =
        Connection::connect_to_env().map_err(|error| ReadError::NoWayland(error.to_string()))?;
    let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(failed)?;
    let handle = queue.handle();
    let seat: WlSeat = globals.bind(&handle, 1..=1, ()).map_err(failed)?;
    if let Ok(manager) = globals.bind::<ExtDataControlManagerV1, _, _>(&handle, 1..=1, ()) {
        manager.get_data_device(&seat, &handle, ());
    } else if let Ok(manager) = globals.bind::<ZwlrDataControlManagerV1, _, _>(&handle, 1..=1, ()) {
        manager.get_data_device(&seat, &handle, ());
    } else {
        return Err(ReadError::NoDataControl);
    }
    // A new device is told the selection at once.
    let mut state = State::default();
    queue.roundtrip(&mut state).map_err(failed)?;
    let Some(offer) = state.selection else {
        return Ok(None);
    };
    let offered = offer.types();
    let Some(mime_type) = FILE_LIST_TYPES
        .into_iter()
        .find(|wanted| offered.iter().any(|offered| offered == wanted))
    else {
        return Ok(None);
    };
    let (reader, writer) = io::pipe()?;
    offer.receive(mime_type, writer.as_fd());
    connection.flush().map_err(failed)?;
    // Only the owner's copy of the writing end may stay open, or the read
    // never sees the end of the list.
    drop(writer);
    read_pipe(OwnedFd::from(reader), deadline).map(Some)
}

fn failed(error: impl Display) -> ReadError {
    ReadError::Wayland(error.to_string())
}

/// What the device has said so far.
#[derive(Default)]
struct State {
    selection: Option<Offer>,
}

/// The selection, from whichever protocol the compositor speaks.
enum Offer {
    Ext(ExtDataControlOfferV1),
    Wlr(ZwlrDataControlOfferV1),
}

impl Offer {
    /// The types the selection's owner offers.
    fn types(&self) -> Vec<String> {
        let types = match self {
            Self::Ext(offer) => offer.data::<Types>(),
            Self::Wlr(offer) => offer.data::<Types>(),
        };
        types.map(Types::get).unwrap_or_default()
    }

    /// Asks the owner to write the selection as `mime_type` into `fd`.
    fn receive(&self, mime_type: &str, fd: BorrowedFd<'_>) {
        match self {
            Self::Ext(offer) => offer.receive(mime_type.to_owned(), fd),
            Self::Wlr(offer) => offer.receive(mime_type.to_owned(), fd),
        }
    }
}

/// The types an offer says it has, as their events arrive.
#[derive(Debug, Default)]
struct Types(Mutex<Vec<String>>);

impl Types {
    fn add(&self, mime_type: String) {
        if let Ok(mut types) = self.0.lock() {
            types.push(mime_type);
        }
    }

    fn get(&self) -> Vec<String> {
        self.0.lock().map(|types| types.clone()).unwrap_or_default()
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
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

delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ExtDataControlManagerV1);
delegate_noop!(State: ZwlrDataControlManagerV1);

impl Dispatch<ExtDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_data_control_device_v1::Event::Selection { id } = event {
            state.selection = id.map(Offer::Ext);
        }
    }

    event_created_child!(State, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, Types::default()),
    ]);
}

impl Dispatch<ExtDataControlOfferV1, Types> for State {
    fn event(
        _: &mut Self,
        _: &ExtDataControlOfferV1,
        event: ext_data_control_offer_v1::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_data_control_offer_v1::Event::Offer { mime_type } = event {
            types.add(mime_type);
        }
    }
}

impl Dispatch<ZwlrDataControlDeviceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrDataControlDeviceV1,
        event: zwlr_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_data_control_device_v1::Event::Selection { id } = event {
            state.selection = id.map(Offer::Wlr);
        }
    }

    event_created_child!(State, ZwlrDataControlDeviceV1, [
        zwlr_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ZwlrDataControlOfferV1, Types::default()),
    ]);
}

impl Dispatch<ZwlrDataControlOfferV1, Types> for State {
    fn event(
        _: &mut Self,
        _: &ZwlrDataControlOfferV1,
        event: zwlr_data_control_offer_v1::Event,
        types: &Types,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_data_control_offer_v1::Event::Offer { mime_type } = event {
            types.add(mime_type);
        }
    }
}
