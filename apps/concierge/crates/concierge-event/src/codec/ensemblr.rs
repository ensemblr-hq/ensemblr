//! The Ensemblr Projects a Project or Task links, as the log writes them
//! down: its Machine-local id, optional normalised repository origin and
//! the name it had when it was linked.

use concierge_core::EnsemblrProject;
use serde::{Deserialize, Serialize};

use super::{Corrupt, corrupt};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredEnsemblrProject {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub id: String,
    pub name: String,
}

impl StoredEnsemblrProject {
    /// Encodes `projects` into optional-origin stored links, preserving order.
    pub fn from_list(projects: &[EnsemblrProject]) -> Vec<Self> {
        projects
            .iter()
            .map(|project| Self {
                origin: project.origin().map(str::to_owned),
                id: project.id().to_owned(),
                name: project.name().to_owned(),
            })
            .collect()
    }

    /// Decodes `stored` links, returning corruption for invalid fields.
    pub fn to_list(stored: &[Self]) -> Result<Vec<EnsemblrProject>, Corrupt> {
        stored
            .iter()
            .map(|project| {
                EnsemblrProject::new(&project.id, &project.name)
                    .and_then(|link| link.with_origin(project.origin.clone()))
                    .map_err(|error| corrupt(format_args!("{error}: {:?}", project.id)))
            })
            .collect()
    }
}
