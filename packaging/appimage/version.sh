#!/bin/sh
# Prints the workspace's version, `version` under [workspace.package] in the
# root Cargo.toml. The release workflow checks the tag against it.
set -e
awk '
    /^\[/ { section = $0 }
    section == "[workspace.package]" && /^version *=/ {
        gsub(/^version *= *"|".*$/, "")
        print
        exit
    }
' "$(dirname "$0")/../../Cargo.toml"
