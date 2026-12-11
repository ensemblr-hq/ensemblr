//! What makes two clones one Project across Environments (ADR 0193): their
//! `origin`, written the one way. Pure, no I/O.

/// A Project's `origin`, normalised so clones of one repository on different
/// Machines give the same text: `git@github.com:Owner/Repo.git`,
/// `https://github.com/owner/repo` and `ssh://git@github.com:22/owner/repo`
/// all give `github.com/owner/repo`.
///
/// It drops the scheme, a user (and password), a port, a trailing `.git` and
/// trailing slashes, and lowercases the rest: GitHub, GitLab and Bitbucket
/// treat names without regard to case, so `Owner/Repo` and `owner/repo` are
/// one repository there. `None` for a local path, a `file://` URL, and
/// anything with no host or no path after it.
#[must_use]
pub fn normalize(origin: &str) -> Option<String> {
    let (host, path) = split(origin.trim())?;
    let path = path
        .trim_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/');
    if path.is_empty() || path.chars().any(char::is_whitespace) {
        return None;
    }
    Some(format!("{host}/{path}").to_lowercase())
}

/// A Project's `origin` as its host and its path, the path keeping its case
/// and nothing else of the address: no scheme, user, port, `.git` or
/// trailing slash. The host is lowercased. `None` where [`normalize`] is, and
/// for an address with a query or a fragment, which no forge remote has.
#[must_use]
pub fn host_and_path(origin: &str) -> Option<(String, String)> {
    let origin = origin.trim();
    if origin.contains(['?', '#']) {
        return None;
    }
    let (host, path) = split(origin)?;
    let path = path
        .trim_matches('/')
        .trim_end_matches(".git")
        .trim_end_matches('/');
    if path.is_empty() || path.chars().any(char::is_whitespace) {
        return None;
    }
    Some((host.to_lowercase(), path.to_owned()))
}

/// Like [`host_and_path`], but an `https://` origin keeps its port
/// (`git.example.test:8443`), because there the port is the web server's and a
/// forge's API lives on it. A port on an `ssh://` URL or an scp-like address
/// is an SSH port and is dropped, as is a default `:443`. The host is
/// lowercased. `None` where [`host_and_path`] is.
#[must_use]
pub fn authority_and_path(origin: &str) -> Option<(String, String)> {
    let (host, path) = host_and_path(origin)?;
    let origin = origin.trim();
    let Some((scheme, rest)) = origin.split_once("://") else {
        return Some((host, path));
    };
    if !scheme.eq_ignore_ascii_case("https") {
        return Some((host, path));
    }
    let authority = rest
        .split_once('/')
        .map_or(rest, |(authority, _)| authority);
    let port = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
        .rsplit_once(':')
        .map(|(_, port)| port)
        .filter(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
        .filter(|port| *port != "443");
    Some(port.map_or((host.clone(), path.clone()), |port| {
        (format!("{host}:{port}"), path)
    }))
}

/// The host and the path of a URL or an scp-like address.
fn split(origin: &str) -> Option<(String, &str)> {
    if let Some((scheme, rest)) = origin.split_once("://") {
        if scheme.eq_ignore_ascii_case("file") {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        return Some((host_of(authority)?, path));
    }
    // scp-like: `[user@]host:path`. Anything starting with `.`, `/` or `~`
    // is a local path, and so is a `/` before the first `:`.
    if origin.starts_with(['/', '.', '~']) {
        return None;
    }
    let (authority, path) = origin.split_once(':')?;
    if authority.contains('/') {
        return None;
    }
    Some((host_of(authority)?, path))
}

/// The host of `[user[:password]@]host[:port]`, without the rest. A bracketed
/// IPv6 address keeps its brackets.
fn host_of(authority: &str) -> Option<String> {
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = if host.starts_with('[') {
        host.split_once(']')
            .map(|(address, _)| format!("{address}]"))?
    } else {
        host.split_once(':')
            .map_or(host, |(host, _)| host)
            .to_owned()
    };
    (!host.is_empty() && !host.chars().any(char::is_whitespace)).then_some(host)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn the_host_and_path_keep_the_paths_case_and_refuse_a_query() {
        assert_eq!(
            super::host_and_path("git@GitLab.com:Group/Sub/Project.git"),
            Some(("gitlab.com".to_owned(), "Group/Sub/Project".to_owned()))
        );
        assert_eq!(
            super::host_and_path("https://user:t@git.example.test:8443/a/b/"),
            Some(("git.example.test".to_owned(), "a/b".to_owned()))
        );
        assert_eq!(
            super::host_and_path("https://github.com/o/r.git?token=x"),
            None
        );
        assert_eq!(super::host_and_path("/srv/git/hello.git"), None);
    }

    #[test]
    fn only_an_https_port_reaches_the_authority() {
        let pair = |host: &str| Some((host.to_owned(), "a/b".to_owned()));

        assert_eq!(
            super::authority_and_path("https://u:t@Git.Example.test:8443/a/b.git"),
            pair("git.example.test:8443")
        );
        assert_eq!(
            super::authority_and_path("https://git.test:443/a/b"),
            pair("git.test")
        );
        assert_eq!(
            super::authority_and_path("https://git.test/a/b"),
            pair("git.test")
        );
        assert_eq!(
            super::authority_and_path("ssh://git@git.test:2222/a/b"),
            pair("git.test")
        );
        assert_eq!(
            super::authority_and_path("git@git.test:a/b.git"),
            pair("git.test")
        );
        assert_eq!(super::authority_and_path("/srv/git/hello.git"), None);
    }

    #[test]
    fn the_same_repository_written_four_ways_is_one_key() {
        let key = Some("github.com/owner/repo".to_owned());

        assert_eq!(normalize("git@github.com:Owner/Repo.git"), key);
        assert_eq!(normalize("https://github.com/owner/repo"), key);
        assert_eq!(normalize("ssh://git@github.com:22/owner/repo"), key);
        assert_eq!(
            normalize("https://user:token@GitHub.com/owner/repo.git/"),
            key
        );
    }

    #[test]
    fn a_nested_group_on_another_host_keeps_every_segment() {
        assert_eq!(
            normalize("git@gitlab.example.com:group/sub/repo.git"),
            Some("gitlab.example.com/group/sub/repo".to_owned())
        );
        assert_eq!(
            normalize("https://gitlab.example.com:8443/group/repo"),
            Some("gitlab.example.com/group/repo".to_owned())
        );
    }

    #[test]
    fn a_local_path_has_no_key() {
        for local in [
            "/srv/git/repo.git",
            "./repo",
            "../repo",
            "~/repo",
            "repo",
            "file:///srv/git/repo.git",
            "",
        ] {
            assert_eq!(normalize(local), None, "{local:?}");
        }
    }

    #[test]
    fn an_address_with_no_path_has_no_key() {
        assert_eq!(normalize("https://github.com"), None);
        assert_eq!(normalize("https://github.com/"), None);
        assert_eq!(normalize("git@github.com:"), None);
        assert_eq!(normalize("https:///owner/repo"), None);
    }

    #[test]
    fn an_ipv6_host_keeps_its_brackets() {
        assert_eq!(
            normalize("ssh://git@[::1]:2222/owner/repo.git"),
            Some("[::1]/owner/repo".to_owned())
        );
    }
}
