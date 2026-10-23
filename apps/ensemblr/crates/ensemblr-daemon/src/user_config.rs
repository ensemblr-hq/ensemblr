//! `config.json` read through `ensemblr_core::config`, its last good copy
//! kept when an edit breaks it, read again whenever `live::Live::config_changes`
//! ticks. Phase 4 never writes it (phase 4, Builder C).
