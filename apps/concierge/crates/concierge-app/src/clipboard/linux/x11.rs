//! The clipboard's file list from the X server: on an X11 session, and on
//! a Wayland compositor without data control, whose clipboard Xwayland
//! carries. The read runs on a connection of its own, with a window of its
//! own for the clipboard's owner to answer.

use std::fmt::Display;
use std::time::Instant;

use x11rb::connection::Connection as _;
use x11rb::errors::ReplyOrIdError;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ConnectionExt as _, CreateWindowAux, GetPropertyReply, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;

use super::{ReadError, wait_readable};

/// The most of an answer read, in the 32-bit units X11 counts properties
/// in: `MAX_LIST_BYTES`.
const MAX_LONGS: u32 = 1 << 18;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        CLIPBOARD,
        TARGETS,
        INCR,
        TEXT_URI_LIST: b"text/uri-list",
        GNOME_COPIED_FILES: b"x-special/gnome-copied-files",
        CONCIERGE_PASTE,
    }
}

/// The clipboard's file list as its owner writes it: `None` when the
/// clipboard holds none. Gives up on the owner at `deadline`.
pub(super) fn file_list(deadline: Instant) -> Result<Option<Vec<u8>>, ReadError> {
    let (connection, screen) =
        x11rb::connect(None).map_err(|error| ReadError::NoX11(error.to_string()))?;
    let root = connection
        .setup()
        .roots
        .get(screen)
        .map(|screen| screen.root)
        .ok_or_else(|| ReadError::X11("the display has no such screen".to_owned()))?;
    let atoms = Atoms::new(&connection)
        .map_err(failed)?
        .reply()
        .map_err(failed)?;
    let window = selection_window(&connection, root).map_err(failed)?;
    let reader = Reader {
        connection,
        window,
        atoms,
        deadline,
    };
    let Some(targets) = reader.convert(atoms.TARGETS)? else {
        return Ok(None);
    };
    let offered: Vec<Atom> = targets.value32().map(Iterator::collect).unwrap_or_default();
    let Some(target) = [atoms.TEXT_URI_LIST, atoms.GNOME_COPIED_FILES]
        .into_iter()
        .find(|wanted| offered.contains(wanted))
    else {
        return Ok(None);
    };
    Ok(reader.convert(target)?.map(|list| list.value))
}

/// Creates a window on `root` over `connection` that is never shown, to own
/// the selection or to receive it, and returns it.
///
/// # Errors
///
/// Why the server wouldn't make it.
pub(super) fn selection_window(
    connection: &RustConnection,
    root: Window,
) -> Result<Window, ReplyOrIdError> {
    let window = connection.generate_id()?;
    connection.create_window(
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
    )?;
    Ok(window)
}

fn failed(error: impl Display) -> ReadError {
    ReadError::X11(error.to_string())
}

/// One read of the clipboard: the connection, the window the owner answers
/// on, and when to stop waiting for it.
struct Reader {
    connection: RustConnection,
    window: Window,
    atoms: Atoms,
    deadline: Instant,
}

impl Reader {
    /// Asks the clipboard's owner for the clipboard as `target` and waits
    /// for its answer: `None` when it has none to give.
    fn convert(&self, target: Atom) -> Result<Option<GetPropertyReply>, ReadError> {
        let Self {
            connection,
            window,
            atoms,
            deadline,
        } = self;
        connection
            .convert_selection(
                *window,
                atoms.CLIPBOARD,
                target,
                atoms.CONCIERGE_PASTE,
                x11rb::CURRENT_TIME,
            )
            .map_err(failed)?;
        connection.flush().map_err(failed)?;
        loop {
            while let Some(event) = connection.poll_for_event().map_err(failed)? {
                let Event::SelectionNotify(notify) = event else {
                    continue;
                };
                if notify.requestor != *window || notify.target != target {
                    continue;
                }
                // No owner, or one that can't give `target`.
                if notify.property == x11rb::NONE {
                    return Ok(None);
                }
                let answer = connection
                    .get_property(
                        true,
                        *window,
                        atoms.CONCIERGE_PASTE,
                        AtomEnum::ANY,
                        0,
                        MAX_LONGS,
                    )
                    .map_err(failed)?
                    .reply()
                    .map_err(failed)?;
                // An answer sent in pieces is far longer than a list worth
                // attaching.
                if answer.type_ == atoms.INCR || answer.bytes_after > 0 {
                    return Err(ReadError::TooLong);
                }
                return Ok(Some(answer));
            }
            wait_readable(connection.stream(), *deadline)?;
        }
    }
}
