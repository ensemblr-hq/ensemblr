//! `managed`'s diagnostics (phase 15 §1.3): a lock with no usable managed
//! value says so, and keeps the user's value locked; a managed value that
//! doesn't validate says what is wrong with it. The values themselves are
//! layered in [`super::resolve`].

use serde_json::Value;

use super::Reader;
use super::patch::validate;
use super::resolve::{app_path, locked};
use super::spec::SettingId;
use crate::diagnostics::{DiagnosticCode, ValueKind, child};

impl Reader {
    /// `managed`, in `raw`, the whole file.
    pub(super) fn managed(&mut self, raw: &Value) {
        let managed = &raw["managed"];
        if self.object("$.managed", managed).is_none() {
            return;
        }
        for (key, value) in [
            ("locked", &managed["locked"]),
            ("values", &managed["values"]),
        ] {
            if !value.is_null() && !value.is_object() {
                self.notes
                    .wrong_type(&child("$.managed", key), ValueKind::Table);
            }
        }
        for id in SettingId::ALL.iter().copied().filter(|id| locked(raw, *id)) {
            let Some(path) = app_path(id) else {
                continue;
            };
            let segments: Vec<&str> = path.collect();
            let value = segments
                .iter()
                .try_fold(&managed["values"], |node, segment| node.get(*segment));
            match value {
                None => {
                    let at = segments
                        .iter()
                        .fold("$.managed.locked".to_owned(), |at, s| child(&at, s));
                    self.notes.warn(&at, DiagnosticCode::LockedWithoutValue);
                }
                Some(value) => {
                    if let Err(code) = validate(id, value) {
                        let at = segments
                            .iter()
                            .fold("$.managed.values".to_owned(), |at, s| child(&at, s));
                        self.notes.warn(&at, code);
                    }
                }
            }
        }
    }
}
