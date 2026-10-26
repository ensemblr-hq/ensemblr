//! Builder A (phase 16): other Machines' events into this Machine's log,
//! each once (`ensemblr_log`'s insert; a conflict is a sync problem), and
//! the Subjects they touched, which the records fold again.

use ensemblr_event::{Recorded, Subject};

use super::{Store, StoreError};

impl Store {
    /// Inserts `events`, which other Machines wrote: the Subjects they
    /// touched.
    #[expect(
        dead_code,
        clippy::unused_self,
        clippy::unnecessary_wraps,
        reason = "A's engine calls it; step 0's stub"
    )]
    pub(crate) fn ingest(
        &mut self,
        _events: &[Recorded<String>],
    ) -> Result<Vec<Subject>, StoreError> {
        Ok(Vec::new())
    }
}
