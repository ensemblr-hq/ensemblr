//! Phase 12's words (ADR 0115): what each `control` failure code says, the
//! lead's. Builder B's words for the confirmation card and the focus
//! requests go beside these; Builder C's questionnaire reuses phase 8's.

use ensemblr_client::ControlFailure;

/// What `failure` says.
pub(crate) fn failure(failure: &ControlFailure) -> String {
    match failure {
        ControlFailure::Unavailable => "Agents can't reach Ensemblr right now.".to_owned(),
        ControlFailure::UnknownConfirmation { .. } => {
            "That request was already answered or withdrawn.".to_owned()
        }
    }
}
