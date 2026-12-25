//! The two ways a Settings pane offers one of several choices: radios in a
//! group's box, and a picker that drops a menu down from a row. They are
//! `ensemblr_ui::settings_parts::choices`, which Ensemblr's Settings use
//! too (ADR 0116); their tests are there.

pub(crate) use ensemblr_ui::settings_parts::choices::{
    Choice, Pick, PickRow, RadioFocus, Radios, labelled_pick_button, pick_button, picker, radios,
};
