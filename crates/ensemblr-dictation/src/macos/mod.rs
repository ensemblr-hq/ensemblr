//! The microphone on macOS, through Core Audio.

mod capture;

pub(crate) use capture::Capture;
