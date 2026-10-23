//! Owning the clipboard on the X server: on an X11 session, and on a
//! Wayland compositor without data control, which carries Xwayland's
//! clipboard over to Wayland apps (GNOME's). A window of the app's own owns
//! `CLIPBOARD` and answers for `TARGETS` and the picture's types, in pieces
//! (ICCCM's INCR) when the picture won't fit in one request.

use std::fmt::Display;
use std::ops::Range;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use rustix::event::PollFlags;
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux, EventMask,
    PropMode, Property, PropertyNotifyEvent, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent,
    SelectionRequestEvent, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{CopyError, Format, STALL_TIMEOUT, wait_for};

/// The largest piece of the picture sent in one request. The X server takes
/// far bigger ones with BIG-REQUESTS, but the apps reading them aren't all
/// as generous; 256 KiB is what a server without it takes.
const MAX_CHUNK: usize = 256 << 10;

/// What a `ChangeProperty` request takes besides its data, BIG-REQUESTS'
/// longer length included, rounded up.
const CHANGE_PROPERTY_HEADER: usize = 32;

/// How often a piecewise answer is checked for a reader that stopped
/// reading.
const TICK: Duration = Duration::from_secs(1);

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        INCR,
    }
}

/// Makes the app the clipboard's owner, offering `formats`, and leaves a
/// thread serving them until another owner takes over.
pub(super) fn own(formats: &[Format]) -> Result<(), CopyError> {
    let (connection, screen) =
        x11rb::connect(None).map_err(|error| CopyError::NoX11(error.to_string()))?;
    let root = connection
        .setup()
        .roots
        .get(screen)
        .map(|screen| screen.root)
        .ok_or_else(|| CopyError::X11("the display has no such screen".to_owned()))?;
    let atoms = Atoms::new(&connection)
        .map_err(failed)?
        .reply()
        .map_err(failed)?;
    let offered = formats
        .iter()
        .map(|format| {
            let atom = connection
                .intern_atom(false, format.mime_type.as_bytes())
                .map_err(failed)?
                .reply()
                .map_err(failed)?
                .atom;
            Ok((atom, Arc::clone(&format.bytes)))
        })
        .collect::<Result<Vec<_>, CopyError>>()?;
    let window = connection.generate_id().map_err(failed)?;
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .map_err(failed)?;
    connection
        .set_selection_owner(window, atoms.CLIPBOARD, x11rb::CURRENT_TIME)
        .map_err(failed)?;
    let owner = connection
        .get_selection_owner(atoms.CLIPBOARD)
        .map_err(failed)?
        .reply()
        .map_err(failed)?
        .owner;
    if owner != window {
        return Err(CopyError::Taken);
    }
    let chunk = chunk_size(connection.maximum_request_bytes());
    let server = Server {
        connection,
        atoms,
        offered,
        chunk,
        transfers: Vec::new(),
        owner: true,
    };
    thread::Builder::new()
        .name("clipboard-picture".to_owned())
        .spawn(move || server.serve())
        .map(drop)
        .map_err(CopyError::Thread)
}

fn failed(error: impl Display) -> CopyError {
    CopyError::X11(error.to_string())
}

/// The most of the picture one request carries, given the most the server
/// takes in one.
fn chunk_size(maximum_request_bytes: usize) -> usize {
    maximum_request_bytes
        .saturating_sub(CHANGE_PROPERTY_HEADER)
        .clamp(1, MAX_CHUNK)
}

/// What to answer a request for the clipboard as `target`.
#[derive(Debug, PartialEq, Eq)]
enum Answer<'a> {
    /// The types the picture is offered as.
    Targets(Vec<Atom>),
    /// The picture as `target`.
    Data(&'a Arc<[u8]>),
    /// A type the picture isn't offered as.
    Refuse,
}

fn answer<'a>(target: Atom, atoms: &Atoms, offered: &'a [(Atom, Arc<[u8]>)]) -> Answer<'a> {
    if target == atoms.TARGETS {
        let types = offered.iter().map(|(atom, _)| *atom);
        return Answer::Targets(std::iter::once(atoms.TARGETS).chain(types).collect());
    }
    offered
        .iter()
        .find(|(atom, _)| *atom == target)
        .map_or(Answer::Refuse, |(_, bytes)| Answer::Data(bytes))
}

/// An answer sent in pieces: the next goes once the reader deletes the
/// last one from `property` on `requestor`.
struct Transfer {
    requestor: Window,
    property: Atom,
    target: Atom,
    bytes: Arc<[u8]>,
    sent: usize,
    done: bool,
    last_read: Instant,
}

impl Transfer {
    /// The bytes of the next piece, at most `chunk` long: an empty one once
    /// all are sent, which tells the reader it has them all, and `None`
    /// after that.
    fn next_piece(&mut self, chunk: usize) -> Option<Range<usize>> {
        if self.done {
            return None;
        }
        let end = self.sent.saturating_add(chunk).min(self.bytes.len());
        let piece = self.sent..end;
        self.done = piece.is_empty();
        self.sent = end;
        Some(piece)
    }
}

/// The clipboard's owner on the X server, on a thread of its own.
struct Server {
    connection: RustConnection,
    atoms: Atoms,
    offered: Vec<(Atom, Arc<[u8]>)>,
    chunk: usize,
    transfers: Vec<Transfer>,
    /// Whether the app still owns the clipboard. Once it doesn't, the
    /// pieces already promised are still sent.
    owner: bool,
}

impl Server {
    fn serve(mut self) {
        while self.owner || !self.transfers.is_empty() {
            match self.next_event() {
                Ok(Some(event)) => self.handle(event),
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(%error, "the clipboard's X11 connection failed");
                    return;
                }
            }
            // A reader that stopped reading, or whose window is gone.
            let now = Instant::now();
            self.transfers
                .retain(|transfer| now.duration_since(transfer.last_read) < STALL_TIMEOUT);
        }
        tracing::debug!("the copied picture is no longer on the clipboard");
    }

    /// The next event; `None` when a piecewise answer is waiting and none
    /// came for a [`TICK`].
    fn next_event(&self) -> Result<Option<Event>, CopyError> {
        if let Some(event) = self.connection.poll_for_event().map_err(failed)? {
            return Ok(Some(event));
        }
        if self.transfers.is_empty() {
            return self.connection.wait_for_event().map(Some).map_err(failed);
        }
        wait_for(
            self.connection.stream(),
            PollFlags::IN,
            Instant::now() + TICK,
        )
        .map_err(failed)?;
        self.connection.poll_for_event().map_err(failed)
    }

    fn handle(&mut self, event: Event) {
        let handled = match event {
            Event::SelectionClear(clear) if clear.selection == self.atoms.CLIPBOARD => {
                self.owner = false;
                Ok(())
            }
            Event::SelectionRequest(request) => self.answer(&request),
            Event::PropertyNotify(notify) if notify.state == Property::DELETE => {
                self.send_next_piece(&notify)
            }
            Event::Error(error) => {
                tracing::debug!(?error, "the X server refused a clipboard request");
                Ok(())
            }
            _ => Ok(()),
        };
        if let Err(error) = handled {
            tracing::debug!(%error, "couldn't answer a paste of the copied picture");
        }
    }

    /// Answers an app asking for the clipboard, and tells it so.
    fn answer(&mut self, request: &SelectionRequestEvent) -> Result<(), CopyError> {
        // Clients older than ICCCM 2 name no property; the target stands in.
        let property = if request.property == x11rb::NONE {
            request.target
        } else {
            request.property
        };
        let ours = self.owner && request.selection == self.atoms.CLIPBOARD;
        let answered = if ours {
            match answer(request.target, &self.atoms, &self.offered) {
                Answer::Targets(targets) => {
                    self.connection
                        .change_property32(
                            PropMode::REPLACE,
                            request.requestor,
                            property,
                            AtomEnum::ATOM,
                            &targets,
                        )
                        .map_err(failed)?;
                    true
                }
                Answer::Data(bytes) => {
                    let bytes = Arc::clone(bytes);
                    self.send(request.requestor, property, request.target, bytes)?;
                    true
                }
                Answer::Refuse => false,
            }
        } else {
            false
        };
        let notify = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if answered { property } else { x11rb::NONE },
        };
        self.connection
            .send_event(false, request.requestor, EventMask::NO_EVENT, notify)
            .map_err(failed)?;
        self.connection.flush().map_err(failed)
    }

    /// Puts `bytes` in `property` on `requestor`, or starts sending them in
    /// pieces when they won't fit in one request.
    fn send(
        &mut self,
        requestor: Window,
        property: Atom,
        target: Atom,
        bytes: Arc<[u8]>,
    ) -> Result<(), CopyError> {
        if bytes.len() <= self.chunk {
            self.connection
                .change_property8(PropMode::REPLACE, requestor, property, target, &bytes)
                .map_err(failed)?;
            return Ok(());
        }
        // Told of the reader's deletes before it can make the first.
        self.connection
            .change_window_attributes(
                requestor,
                &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )
            .map_err(failed)?;
        let size = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        self.connection
            .change_property32(
                PropMode::REPLACE,
                requestor,
                property,
                self.atoms.INCR,
                &[size],
            )
            .map_err(failed)?;
        self.transfers
            .retain(|transfer| (transfer.requestor, transfer.property) != (requestor, property));
        self.transfers.push(Transfer {
            requestor,
            property,
            target,
            bytes,
            sent: 0,
            done: false,
            last_read: Instant::now(),
        });
        Ok(())
    }

    /// A reader took the last piece: sends the next, or ends the transfer.
    fn send_next_piece(&mut self, notify: &PropertyNotifyEvent) -> Result<(), CopyError> {
        let Some(index) = self.transfers.iter().position(|transfer| {
            transfer.requestor == notify.window && transfer.property == notify.atom
        }) else {
            return Ok(());
        };
        let Some(transfer) = self.transfers.get_mut(index) else {
            return Ok(());
        };
        let Some(piece) = transfer.next_piece(self.chunk) else {
            self.transfers.swap_remove(index);
            return Ok(());
        };
        transfer.last_read = Instant::now();
        let (requestor, property, target) =
            (transfer.requestor, transfer.property, transfer.target);
        let bytes = Arc::clone(&transfer.bytes);
        if transfer.done {
            self.transfers.swap_remove(index);
        }
        self.connection
            .change_property8(
                PropMode::REPLACE,
                requestor,
                property,
                target,
                bytes.get(piece).unwrap_or_default(),
            )
            .map_err(failed)?;
        self.connection.flush().map_err(failed)
    }
}

#[cfg(test)]
mod tests;
