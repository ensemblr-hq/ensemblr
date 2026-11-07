//! The microphone on Linux, through `PipeWire`.

mod capture;

pub(crate) use capture::Capture;
