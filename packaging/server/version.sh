#!/bin/sh
# Prints the Sync server's version, `version` under [package] in
# crates/concierge-server/Cargo.toml. The server has a version of its own,
# apart from the app's: the `server-v<version>` release workflow checks its tag
# against this and names the Docker image after it.
set -e
awk '
    /^\[/ { section = $0 }
    section == "[package]" && /^version *=/ {
        gsub(/^version *= *"|".*$/, "")
        print
        exit
    }
' "$(dirname "$0")/../../crates/concierge-server/Cargo.toml"
