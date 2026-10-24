//! `ensemblr project add|list|remove`.

use std::path::PathBuf;

use clap::Subcommand;
use ensemblr_client::Client;

use crate::refs::ProjectRef;
use crate::render;
use crate::{CliError, json, out};

/// What to do with Projects.
#[derive(Debug, Subcommand)]
pub(crate) enum ProjectCommand {
    /// Open a git checkout as a Project, in place, or clone one into the
    /// root's `repos/` with `gh`.
    Add {
        /// The checkout's root.
        #[arg(required_unless_present = "clone", conflicts_with = "clone")]
        path: Option<PathBuf>,
        /// Clone this repository instead: `owner/repo` or a URL.
        #[arg(long, value_name = "OWNER/REPO|URL")]
        clone: Option<String>,
        /// Print the Project as JSON.
        #[arg(long)]
        json: bool,
    },
    /// List the Projects.
    List {
        /// Print them as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Forget a Project with no live Workspaces. Its files stay.
    Remove {
        /// Its name, its id, or the start of its id.
        project: ProjectRef,
    },
}

/// Carries out a `project` command.
pub(crate) async fn project(client: &Client, command: ProjectCommand) -> Result<(), CliError> {
    match command {
        ProjectCommand::Add { path, clone, json } => {
            let project = match (path, clone) {
                (_, Some(repository)) => client.clone_project(repository).await?,
                (Some(path), None) => {
                    let path = std::path::absolute(&path).map_err(|source| CliError::Path {
                        path: path.clone(),
                        source,
                    })?;
                    client.add_project(path).await?
                }
                (None, None) => {
                    return Err(CliError::Usage(
                        "name a checkout or --clone a repository".to_owned(),
                    ));
                }
            };
            if json {
                out(&json::pretty(&project)?)
            } else {
                out(&render::project_line(&project))
            }
        }
        ProjectCommand::List { json } => {
            let projects = client.list_projects().await?;
            if json {
                out(&json::pretty(&projects)?)
            } else {
                out(&render::project_table(&projects))
            }
        }
        ProjectCommand::Remove { project } => {
            let id = project.resolve(client).await?;
            client.remove_project(id).await?;
            eprintln!("Removed the Project; its files stay where they are.");
            Ok(())
        }
    }
}
