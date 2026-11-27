//! The plain activity data the chat reads from the Session feed.

/// A chat's current goal, background work and supported controls.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the activity state lands in phase 22 N4")
)]
pub(crate) type Activity = ensemblr_client::SessionActivity;
