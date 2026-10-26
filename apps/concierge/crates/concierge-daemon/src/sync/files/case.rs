//! Names that differ only by case, on a file system that can't hold both:
//! the first in the log is brought down and the other is left out, and is
//! shown as being on the Machine that has it (ADR 0074, 0075). The check
//! is `ensemblr_sync::files::case`, which Ensemblr's `.context/` shares.

pub(super) use ensemblr_sync::files::case::Placed;
