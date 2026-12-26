//! Bounded metadata replies shared by tracker calls.

use super::{MAX_AGENT_PAYLOAD_CHARS, Metadata, Named, Value, json};

/// `all` as `linear_get_metadata` answers it, cut to the agent's payload;
/// `truncated` when Linear or the cut left rows out.
pub(super) fn metadata_answer(all: &Metadata, viewer: &[Value]) -> Value {
    let mut budget = MAX_AGENT_PAYLOAD_CHARS;
    let mut cut = all.truncated;
    let mut take = |rows: Vec<Value>| {
        let mut kept = Vec::new();
        for row in rows {
            let size = row.to_string().len() + 1;
            if size > budget {
                cut = true;
                break;
            }
            budget -= size;
            kept.push(row);
        }
        kept
    };
    let rows = |rows: &[Named]| rows.iter().map(|row| json!(row)).collect::<Vec<_>>();
    let states = take(all.states.iter().map(|row| json!(row)).collect());
    let teams = take(all.teams.iter().map(|row| json!(row)).collect());
    let users = take(rows(&all.users));
    let projects = take(rows(&all.projects));
    let labels = take(rows(&all.labels));
    let message = if cut {
        "Use these ids, not names, in every Linear write. Some lists are cut: \
         one you need may be missing; ask the user for its id."
    } else {
        "Use these ids, not names, in every Linear write."
    };
    json!({
        "status": "ok",
        "message": message,
        "states": states,
        "teams": teams,
        "users": users,
        "projects": projects,
        "labels": labels,
        "viewer": viewer,
        "truncated": cut,
    })
}
