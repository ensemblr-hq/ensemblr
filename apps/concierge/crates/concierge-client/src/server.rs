//! A Sync server's address the way both clients name it.

/// The host, and port, of a Sync server's address: `sync.example.com`.
#[must_use]
pub fn server_host(server: &str) -> &str {
    let rest = server.split_once("://").map_or(server, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use super::server_host;

    #[test]
    fn the_scheme_and_the_path_are_left_off() {
        assert_eq!(server_host("https://a.example/"), "a.example");
        assert_eq!(server_host("http://a.example:8470"), "a.example:8470");
        assert_eq!(server_host("a.example"), "a.example");
    }
}
