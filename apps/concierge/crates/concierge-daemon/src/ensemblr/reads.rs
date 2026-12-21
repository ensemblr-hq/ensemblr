//! What a Task reads of its linked Ensemblr Projects: each one's clone and
//! its Workspaces' directory, as Ensemblr's mint names them, read-only
//! (ADR 0187).

use std::path::{Path, PathBuf};

use ensemblr_bridge::ops::EnsemblrProject;

/// What a Task reads of the linked Ensemblr `projects`: each one's clone
/// and its Workspaces' directory where Ensemblr named one that is an
/// absolute path to a directory here. A Project with neither is left out.
///
/// # Errors
///
/// A message for the user when one holds `home`: the Task writes its own
/// state there, so Concierge couldn't keep that one read-only.
pub(crate) async fn readable(
    projects: &[EnsemblrProject],
    home: &Path,
) -> Result<Vec<EnsemblrProject>, String> {
    let home = tokio::fs::canonicalize(home)
        .await
        .unwrap_or_else(|_| home.to_owned());
    let mut readable = Vec::new();
    for project in projects {
        let checkout = directory(project, project.checkout.as_deref(), &home).await?;
        let workspaces = directory(project, project.workspaces.as_deref(), &home).await?;
        if checkout.is_some() || workspaces.is_some() {
            readable.push(EnsemblrProject {
                checkout,
                workspaces,
                ..project.clone()
            });
        }
    }
    Ok(readable)
}

/// Every directory of `projects`, each clone before its Workspaces.
pub(crate) fn directories(projects: &[EnsemblrProject]) -> Vec<PathBuf> {
    projects
        .iter()
        .flat_map(|project| project.checkout.iter().chain(project.workspaces.iter()))
        .cloned()
        .collect()
}

/// `path` of `project`, when it is absolute and names a directory, links
/// resolved. The error is a message for the user when it holds `home`.
async fn directory(
    project: &EnsemblrProject,
    path: Option<&Path>,
    home: &Path,
) -> Result<Option<PathBuf>, String> {
    let Some(path) = path.filter(|path| path.is_absolute()) else {
        return Ok(None);
    };
    let Ok(resolved) = tokio::fs::canonicalize(path).await else {
        return Ok(None);
    };
    if !tokio::fs::metadata(&resolved)
        .await
        .is_ok_and(|metadata| metadata.is_dir())
    {
        return Ok(None);
    }
    if home.starts_with(&resolved) {
        return Err(format!(
            "The linked Ensemblr Project \"{}\" is at {}, which holds your home directory, so \
             Concierge can't keep it read-only. Unlink it from this Task and its Project.",
            project.name,
            path.display()
        ));
    }
    Ok(Some(resolved))
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use ensemblr_bridge::ops::EnsemblrProject;

    use super::{directories, readable};
    /// Returns an Ensemblr Project fixture for the supplied identifiers.
    fn linked(
        name: &str,
        checkout: Option<PathBuf>,
        workspaces: Option<PathBuf>,
    ) -> EnsemblrProject {
        EnsemblrProject {
            origin: None,
            project_id: name.to_owned(),
            name: name.to_owned(),
            checkout,
            workspaces,
        }
    }

    #[tokio::test]
    async fn only_existing_absolute_directories_are_read() {
        let top = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(top.path()).unwrap();
        let home = top.path().join("home");
        let checkout = base.join("repos/api");
        let workspaces = base.join("workspaces/api");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&checkout).unwrap();
        let file = top.path().join("file");
        std::fs::write(&file, "").unwrap();
        let projects = [
            linked("api", Some(checkout.clone()), Some(workspaces.clone())),
            linked("file", Some(file), None),
            linked("relative", Some(PathBuf::from("repos/api")), None),
            linked("gone", Some(top.path().join("gone")), None),
        ];

        let read = readable(&projects, &home).await;

        assert_eq!(read, Ok(vec![linked("api", Some(checkout.clone()), None)]));
        std::fs::create_dir_all(&workspaces).unwrap();
        let read = readable(&projects, &home).await.unwrap();
        assert_eq!(directories(&read), [checkout, workspaces]);
        assert_eq!(readable(&[], Path::new("/")).await, Ok(Vec::new()));
    }

    #[tokio::test]
    async fn a_linked_path_is_read_where_it_resolves_to() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        let real = top.path().join("real");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(real.join("code")).unwrap();
        let link = top.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let through = link.join("../real/code");

        let found = readable(&[linked("api", Some(through), Some(link))], &home)
            .await
            .unwrap();

        let resolved = std::fs::canonicalize(&real).unwrap();
        assert_eq!(directories(&found), [resolved.join("code"), resolved]);
    }

    #[tokio::test]
    async fn a_clone_that_holds_home_refuses_the_launch() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        std::fs::create_dir_all(&home).unwrap();

        for holder in [home.clone(), top.path().to_owned()] {
            let refused = readable(&[linked("dotfiles", Some(holder), None)], &home).await;

            assert!(
                refused.as_ref().is_err_and(|message| message
                    .starts_with("The linked Ensemblr Project \"dotfiles\" is at ")
                    && message.ends_with(
                        "so Concierge can't keep it read-only. Unlink it from \
                     this Task and its Project."
                    )),
                "{refused:?}"
            );
        }
    }
}
