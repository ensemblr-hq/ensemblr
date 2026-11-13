//! The Ensemblr Projects a Project or Task links, as the log writes them
//! down: each its id and the name it had when it was linked.

use concierge_core::EnsemblrProject;
use serde::{Deserialize, Serialize};

use super::{Corrupt, corrupt};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredEnsemblrProject {
    pub id: String,
    pub name: String,
}

impl StoredEnsemblrProject {
    pub fn from_list(projects: &[EnsemblrProject]) -> Vec<Self> {
        projects
            .iter()
            .map(|project| Self {
                id: project.id().to_owned(),
                name: project.name().to_owned(),
            })
            .collect()
    }

    pub fn to_list(stored: &[Self]) -> Result<Vec<EnsemblrProject>, Corrupt> {
        stored
            .iter()
            .map(|project| {
                EnsemblrProject::new(&project.id, &project.name)
                    .map_err(|error| corrupt(format_args!("{error}: {:?}", project.id)))
            })
            .collect()
    }
}
