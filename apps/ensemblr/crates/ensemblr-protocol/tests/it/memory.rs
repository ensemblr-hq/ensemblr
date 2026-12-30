//! The shared memory's messages, whose tags nest inside each other.

use ensemblr_core::memory::{
    DraftProblem, Memory, MemoryDraft, MemoryId, MemoryKind, MemoryPlace, MemoryRow, SavedBy,
};
use ensemblr_protocol::{
    Failure, FleetRequest, FleetResponse, MemoryFailure, MemoryList, MemoryRequest, MemoryResponse,
    MemoryUpdate, Request, Response, Update,
};

use crate::round_trip::round_trip;

/// A made-up memory under `id`.
fn memory(id: MemoryId) -> Memory {
    Memory {
        id,
        place: MemoryPlace::Repository {
            origin: "forge.example/ada/engine".to_owned(),
        },
        draft: MemoryDraft {
            name: "tea".to_owned(),
            kind: MemoryKind::Feedback,
            description: "how Ada takes tea".to_owned(),
            text: "no sugar".to_owned(),
        },
        by: SavedBy::User {
            machine: "den".to_owned(),
            at: 1,
        },
    }
}

#[test]
fn every_memory_message_reads_back_as_it_was_written() {
    let kept = memory(
        "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e"
            .parse::<MemoryId>()
            .unwrap(),
    );
    round_trip(
        &Request::Memory(MemoryRequest::Save {
            place: kept.place.clone(),
            draft: kept.draft.clone(),
            replaces: Some(kept.id),
        }),
        "type",
        "memory",
    );
    round_trip(
        &Response::Memory(MemoryResponse::Memory {
            memory: kept.clone(),
        }),
        "type",
        "memory",
    );
    round_trip(
        &Update::Memory(MemoryUpdate::Changed {
            list: MemoryList::default(),
        }),
        "type",
        "memory",
    );
    round_trip(
        &Failure::Memory(MemoryFailure::Invalid {
            problem: DraftProblem::Text,
        }),
        "code",
        "memory",
    );
    round_trip(
        &FleetRequest::MemoryRows {
            want: vec![kept.id],
            give: vec![MemoryRow {
                id: kept.id,
                memory: None,
            }],
        },
        "op",
        "memory_rows",
    );
    round_trip(
        &FleetResponse::MemoryRows {
            rows: vec![MemoryRow {
                id: kept.id,
                memory: Some(kept),
            }],
        },
        "answer",
        "memory_rows",
    );
}
