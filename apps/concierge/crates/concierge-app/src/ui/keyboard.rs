//! The keyboard's way around Concierge's windows: `ensemblr_ui::focus`, which
//! Ensemblr shares. Its tests drive Concierge's windows.

#[cfg(test)]
pub(crate) use ensemblr_ui::focus::RING;
pub(crate) use ensemblr_ui::focus::{
    FocusNext, FocusPrevious, Reach, Reachable, TabStops, bind_keys,
};

#[cfg(test)]
mod tests;
