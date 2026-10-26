//! Builder A (phase 16): other Machines' events into this Machine's log,
//! each once (`ensemblr_log`'s insert), and the Subjects they touched,
//! which the records fold again; and what a sync round reads of the log:
//! this Machine's stream, how far it holds the others', a Subject's
//! events and the writes as they commit.

use std::sync::mpsc::Receiver;

use ensemblr_base::MachineId;
use ensemblr_event::{Recorded, Subject};
use ensemblr_log::{Batch, Continuity, Inserted, LogError};

use super::{PAGE, Store, StoreError};

impl Store {
    /// Inserts `events`, which other Machines wrote: the Subjects they
    /// touched, each once, in the order first touched. An event held
    /// already changes nothing; one held with another payload is left out
    /// and logged, since ids are never reused (ADR 0073). A Collaborator's
    /// Machines come with gaps, so no event has to follow the last one held.
    pub(crate) fn ingest(
        &mut self,
        events: &[Recorded<String>],
    ) -> Result<Vec<Subject>, StoreError> {
        self.log.write(|write| {
            let mut touched: Vec<Subject> = Vec::new();
            for event in events {
                match write.insert(event, Continuity::Gaps) {
                    Ok(Inserted::New(_)) => {
                        if let Some(subject) = event.subject
                            && !touched.contains(&subject)
                        {
                            touched.push(subject);
                        }
                    }
                    Ok(Inserted::Held) => {}
                    Err(LogError::ConflictingEvent { id }) => {
                        tracing::error!(%id, "left out an event held with other contents");
                    }
                    Err(error) => return Err(StoreError::from(error)),
                }
            }
            Ok(touched)
        })
    }

    /// This database's Machine id, which its stream has on the server.
    pub(crate) const fn machine(&self) -> MachineId {
        self.log.machine()
    }

    /// How far the log holds each other Machine's events, for a pull.
    pub(crate) fn holds(&self) -> Result<Vec<(MachineId, u64)>, StoreError> {
        let own = self.log.machine();
        Ok(ensemblr_log::holds(self.log.connection())?
            .into_iter()
            .filter(|(machine, _)| *machine != own)
            .collect())
    }

    /// The highest sequence number of this Machine's own events.
    pub(crate) fn last_own(&self) -> Result<u64, StoreError> {
        Ok(ensemblr_log::last_sequence(
            self.log.connection(),
            self.log.machine(),
        )?)
    }

    /// This Machine's events after `after`, in order: at most
    /// `max_events`, and as many as fit `max_bytes` of payload.
    pub(crate) fn own_after(
        &self,
        after: u64,
        max_events: usize,
        max_bytes: usize,
    ) -> Result<Vec<Recorded<String>>, StoreError> {
        Ok(self.log.table().events_after(
            self.log.connection(),
            self.log.machine(),
            after,
            max_events,
            max_bytes,
        )?)
    }

    /// Every event of `subject`, in log order, a page at a time.
    pub(crate) fn subject_events(
        &self,
        subject: Subject,
    ) -> Result<Vec<Recorded<String>>, StoreError> {
        let mut events = Vec::new();
        let mut after = None;
        loop {
            let page =
                self.log
                    .table()
                    .subject_events(self.log.connection(), subject, after, PAGE)?;
            let full = page.len() == PAGE;
            after = page.last().map(|last| (last.at, last.id));
            events.extend(page);
            if !full {
                return Ok(events);
            }
        }
    }

    /// Every write's new events from now on, as it commits.
    pub(crate) fn subscribe(&mut self) -> Receiver<Batch> {
        self.log.subscribe()
    }
}

#[cfg(test)]
mod tests;
