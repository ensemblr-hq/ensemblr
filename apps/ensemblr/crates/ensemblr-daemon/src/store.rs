//! The store: `ensemblr-log`'s log with `LOG_V1` first and the Machine's
//! local tables after it in the same file (ADR 0113, 0117). Records go into
//! the log as events; paths, ports, setup marks, archive locations and
//! personal overrides into the local tables (phase 4, Builder C).
