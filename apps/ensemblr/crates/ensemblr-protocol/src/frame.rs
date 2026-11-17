//! Frames: a 4-byte big-endian length, then that many bytes of JSON
//! (ADR 0012, ADR 0105). They are both apps' frames, kept in
//! `ensemblr-socket` and re-exported here (ADR 0204), so a change to them
//! raises [`crate::PROTOCOL_VERSION`] by hand: this crate's fingerprint
//! doesn't see them (ADR 0174).

pub use ensemblr_socket::frame::{
    FrameError, MAX_FRAME, read_frame, read_message, write_frame, write_message,
};
