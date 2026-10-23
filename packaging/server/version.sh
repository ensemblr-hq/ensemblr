#!/bin/sh
# Prints the Sync server's version, `version` under [package] in
# apps/concierge/crates/concierge-server/Cargo.toml. The server has a version of its own,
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
' "$(dirname "$0")/../../apps/concierge/crates/concierge-server/Cargo.toml"
