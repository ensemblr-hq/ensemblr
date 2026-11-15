//! Scenes of several Environments (phase 19, part B §10.5), one file per
//! part: this is the aggregator `snapshots::scenes` reads.

mod bytes;
mod copy;
mod picker;
pub(in crate::ui::snapshots) mod settings;

use super::Scene;

pub(super) fn scenes() -> Vec<Scene> {
    [
        bytes::scenes(),
        picker::scenes(),
        settings::scenes(),
        copy::scenes(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
