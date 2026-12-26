//! Which github.com repository a remote's address names.

/// `owner/repo` from `remote`, a GitHub URL or an scp-like address, whatever
/// its SSH user; `None` for any other.
pub(crate) fn github_repository(remote: &str) -> Option<String> {
    if !remote.contains("://") {
        let (host, path) = ensemblr_core::project_key::host_and_path(remote)?;
        return github_repository_path(&path).filter(|_| host == "github.com");
    }
    let remote = url::Url::parse(remote).ok()?;
    if !matches!(remote.scheme(), "git" | "http" | "https" | "ssh")
        || remote.host_str() != Some("github.com")
        || remote.query().is_some()
        || remote.fragment().is_some()
    {
        return None;
    }
    github_repository_path(remote.path())
}

/// `owner/repo` from the path part of a verified GitHub remote.
pub(super) fn github_repository_path(path: &str) -> Option<String> {
    let rest = path.trim_start_matches('/');
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    (parts.next().is_none() && !owner.is_empty() && !repo.is_empty())
        .then(|| format!("{owner}/{repo}"))
}

#[cfg(test)]
mod tests {
    use super::github_repository;

    /// Checks that scp-like addresses with any SSH user, `https` and `ssh`
    /// URLs name their repository, with or without `.git` and a last slash,
    /// and that a local path names none.
    #[test]
    fn a_github_url_names_its_repository() {
        for url in [
            "git@github.com:octocat/hello.git",
            "org-123@github.com:octocat/hello.git",
            ".bot@github.com:octocat/hello.git",
            "https://github.com/octocat/hello",
            "https://github.com/octocat/hello.git/",
            "ssh://git@github.com/octocat/hello.git",
        ] {
            assert_eq!(
                github_repository(url).as_deref(),
                Some("octocat/hello"),
                "{url}"
            );
        }
        assert_eq!(github_repository("/srv/git/hello.git"), None);
    }

    /// Checks that a host that only starts or ends with `github.com` is
    /// refused, and so is a GitHub URL with a query or a fragment.
    #[test]
    fn a_host_that_only_contains_githubs_name_is_not_github() {
        for url in [
            "https://evilgithub.com/octocat/hello.git",
            "https://github.com.evil.example/octocat/hello.git",
            "git@evilgithub.com:octocat/hello.git",
            "git@github.com.evil.example:octocat/hello.git",
            "https://github.com/octocat/hello.git?token=secret",
            "https://github.com/octocat/hello.git#fragment",
        ] {
            assert_eq!(github_repository(url), None, "{url}");
        }
    }
}
