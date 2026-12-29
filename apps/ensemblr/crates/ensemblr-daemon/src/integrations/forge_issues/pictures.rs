//! A picture an issue names, fetched through `gh` or `glab` with the user's
//! sign-in (ADR 0313). Because it carries that sign-in, only two addresses are
//! taken: an attachment of GitHub's, and an upload of the issue's own GitLab
//! project. What comes back is kept only when it is a picture, under the
//! repository and the signed-in user.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::SystemTime;

use ensemblr_core::forge::Forge;
use ensemblr_protocol::{BlobFailure, Failure};
use sha2::{Digest as _, Sha256};
use tokio::io::AsyncReadExt as _;
use tokio::process::Command;

use super::call::{self, Ask};
use super::detail::{self, Target};
use super::index;
use crate::integrations::linear::assets::{evict, keep};
use crate::review::run::READ_PATIENCE;
use crate::shared::Shared;
use crate::spawn;

/// The largest picture fetched.
const MOST: u64 = 20 * 1024 * 1024;

/// What a GitHub attachment's address starts with; its uuid follows.
const GITHUB_ASSET: &str = "https://github.com/user-attachments/assets/";

/// Where a picture is.
#[derive(Debug, PartialEq, Eq)]
enum Source<'a> {
    Github {
        address: &'a str,
    },
    Gitlab {
        secret: &'a str,
        name: &'a str,
    },
}

/// The source of `address`, as an issue of `forge` wrote it; `None` for any
/// other address.
fn source(forge: Forge, address: &str) -> Option<Source<'_>> {
    match forge {
        Forge::Github => {
            let id = address.strip_prefix(GITHUB_ASSET)?;
            (id.len() == 36 && uuid::Uuid::try_parse(id).is_ok())
                .then_some(Source::Github { address })
        }
        Forge::Gitlab => {
            let (secret, name) = address.strip_prefix("/uploads/")?.split_once('/')?;
            let hex = (32..=64).contains(&secret.len())
                && secret.bytes().all(|byte| byte.is_ascii_hexdigit());
            let one = !matches!(name, "" | "." | "..")
                && !name
                    .chars()
                    .any(|c| c.is_control() || matches!(c, '/' | '\\' | '%' | '?' | '#'));
            (hex && one).then_some(Source::Gitlab { secret, name })
        }
    }
}

/// The file holding the picture `address` of the issue whose page is `url`,
/// fetched when it isn't kept yet.
///
/// # Errors
///
/// [`ForgeIssueRefusal::UnknownRepository`](ensemblr_protocol::ForgeIssueRefusal)
/// for an issue of no Project's repository, [`BlobFailure::NotFound`] for
/// another address, a picture that can't be had or one too large.
pub(crate) async fn fetch(
    shared: &Arc<Shared>,
    url: &str,
    address: &str,
) -> Result<PathBuf, Failure> {
    let target = detail::target(shared, url).await?;
    let gone = || Failure::Blob(BlobFailure::NotFound);
    let source = source(target.repository.repo.forge, address).ok_or_else(gone)?;
    let viewer = viewer(shared, &target).await.ok_or_else(gone)?;
    let folder = shared.config.places.data_dir.join("forge-assets");
    let mut digest = Sha256::new();
    for part in [&target.repository.id(), &viewer, address] {
        digest.update(part.as_bytes());
        digest.update([0]);
    }
    let name = format!("{:x}", digest.finalize());
    for extension in ["png", "jpg", "gif", "webp"] {
        let path = folder.join(format!("{name}.{extension}"));
        if let Ok(file) = File::options().write(true).open(&path) {
            let _touched = file.set_modified(SystemTime::now());
            return Ok(path);
        }
    }
    let bytes = download(shared, &target, &source).await.ok_or_else(gone)?;
    let extension = match crate::blobs::sniff(&bytes) {
        Some("image/png") => "png",
        Some("image/jpeg") => "jpg",
        Some("image/gif") => "gif",
        Some("image/webp") => "webp",
        _ => return Err(gone()),
    };
    let path = folder.join(format!("{name}.{extension}"));
    let written = path.clone();
    tokio::task::spawn_blocking(move || {
        keep(&folder, &written, &bytes)?;
        evict(&folder, &written);
        Ok::<_, std::io::Error>(())
    })
    .await
    .map_err(|_| Failure::Internal)?
    .map_err(|error| {
        tracing::warn!(%error, "couldn't keep an issue's picture");
        Failure::Internal
    })?;
    Ok(path)
}

/// Who is signed in to the host of `target`, as last read, else asked.
async fn viewer(shared: &Arc<Shared>, target: &Target) -> Option<String> {
    let repo = &target.repository.repo;
    if let Some(known) = super::known_viewer(shared, &repo.host) {
        return Some(known);
    }
    let ask = Ask {
        shared,
        dir: &target.dir,
        waited: true,
    };
    let viewer = call::viewer(ask, repo.forge, &repo.host).await.ok()?;
    super::signed_in(shared, &repo.host, &viewer.login);
    Some(viewer.login)
}

/// The bytes at `source`, asked of the CLI of `target`'s forge.
async fn download(shared: &Shared, target: &Target, source: &Source<'_>) -> Option<Vec<u8>> {
    let repo = &target.repository.repo;
    let permit = shared
        .review
        .forge
        .permit(repo.forge, &repo.host, true)
        .await;
    let config = &shared.config;
    let command = match source {
        Source::Github { address } => {
            let mut command = spawn::command(config, &config.gh);
            command.args(["api", address]);
            command
        }
        Source::Gitlab { secret, name } => {
            let project = index::encoded(&repo.path);
            let name = index::encoded(name).replace('+', "%20");
            let path = format!("projects/{project}/uploads/{secret}/{name}");
            let mut command = spawn::command(config, &config.glab);
            crate::glab::scope_api_tokens(config, &mut command, Some(&repo.host)).await;
            let args = ["api", "--hostname", &repo.host, &path].map(str::to_owned);
            let args = crate::glab::host_arguments(&mut command, &args);
            command.args(args);
            command
        }
    };
    let bytes = tokio::time::timeout(READ_PATIENCE, capped(command, &target.dir)).await;
    drop(permit);
    bytes.ok()?
}

/// What `command`, run in `dir`, prints, when it succeeds and prints no more
/// than [`MOST`]: past that it is killed.
async fn capped(mut command: Command, dir: &Path) -> Option<Vec<u8>> {
    command
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| tracing::warn!(%error, "couldn't start a forge CLI"))
        .ok()?;
    let mut bytes = Vec::new();
    let out = child.stdout.take()?;
    out.take(MOST + 1).read_to_end(&mut bytes).await.ok()?;
    if u64::try_from(bytes.len()).is_ok_and(|len| len > MOST) {
        return None;
    }
    child.wait().await.ok()?.success().then_some(bytes)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::forge::Forge;

    use super::{Source, source};

    #[test]
    fn a_picture_s_address_is_taken_whole_or_not_at_all() {
        let id = "1b4e28ba-2fa1-11d2-883f-0016d3cca427";
        let github = format!("https://github.com/user-attachments/assets/{id}");
        assert_eq!(
            source(Forge::Github, &github),
            Some(Source::Github { address: &github })
        );
        let braced = format!("https://github.com/user-attachments/assets/{{{id}}}");
        assert_eq!(source(Forge::Github, &braced), None);
        let secret = "0123456789abcdef0123456789abcdef";
        let upload = format!("/uploads/{secret}/écran.png");
        assert_eq!(
            source(Forge::Gitlab, &upload),
            Some(Source::Gitlab {
                secret,
                name: "écran.png"
            })
        );
        assert_eq!(source(Forge::Gitlab, &github), None);
        assert_eq!(source(Forge::Github, &upload), None);
    }
}
