#!/usr/bin/env bash
# The crate guardrail (ADR 0102). The crates in crates/ (shared) and
# apps/ensemblr/ (Ensemblr's) go public under Apache-2.0 one day; Concierge's,
# in apps/concierge/, stay private. So this fails, naming each offending edge
# or crate, when:
#
# - a crate in crates/ or apps/ensemblr/ depends on a concierge-* crate, as a
#   normal, dev or build dependency;
# - a crate in crates/ depends on one of Ensemblr's own, in apps/ensemblr/;
# - a crate in apps/concierge/ depends on one of Ensemblr's own: Concierge
#   reaches Ensemblr only over its control layer (ADR 0112), and uses the
#   shared crates alone;
# - a crate's `license` isn't its side's: Apache-2.0 for the public side,
#   LicenseRef-Proprietary for Concierge's.
#
# It reads `cargo metadata --no-deps`, or the file CRATE_BOUNDARIES_METADATA
# names (scripts/tests/check-crate-boundaries.sh feeds it fixtures).
# Plain bash 3.2 and jq, so it runs on the Mac as it does on Linux.
set -euo pipefail

if [ -n "${CRATE_BOUNDARIES_METADATA:-}" ]; then
    metadata=$(<"$CRATE_BOUNDARIES_METADATA")
else
    metadata=$(cargo metadata --format-version 1 --no-deps \
        --manifest-path "$(dirname "$0")/../Cargo.toml")
fi

# Prints one line per problem, nothing when there is none.
read -r -d '' program <<'JQ' || true
.workspace_root as $root
| [ .packages[]
    | (.manifest_path | ltrimstr($root + "/") | rtrimstr("/Cargo.toml")) as $dir
    | . + {
        dir: $dir,
        side: (if ($dir | startswith("crates/")) then "shared"
               elif ($dir | startswith("apps/ensemblr/")) then "ensemblr"
               elif ($dir | startswith("apps/concierge/")) then "concierge"
               else "none" end)
      } ]
  as $packages
| ($packages | map({ key: .name, value: .side }) | from_entries) as $sides
| { shared: "Apache-2.0", ensemblr: "Apache-2.0", concierge: "LicenseRef-Proprietary" } as $licenses
| $packages[]
| . as $from
| "\(.name) (\(.dir))" as $who
| ( select(.side == "none")
    | "\($who) is outside crates/, apps/ensemblr/ and apps/concierge/, so it has no side" ),
  ( $licenses[.side] as $want
    | select($want != null and $from.license != $want)
    | "\($who) has license \($from.license | tojson); crates on its side are \($want)" ),
  ( select(.side == "shared" or .side == "ensemblr")
    | .dependencies[]
    | (if .source == null then $sides[.name] else null end) as $to
    | "\($who) -> \(.name)\(if .kind then " [\(.kind)]" else "" end)" as $edge
    | if $to == "concierge" or (.name | startswith("concierge-")) then
        "\($edge): a public crate can't depend on one of Concierge's"
      elif $from.side == "shared" and $to == "ensemblr" then
        "\($edge): a shared crate can't depend on one of Ensemblr's own"
      else empty end ),
  ( select(.side == "concierge")
    | .dependencies[]
    | select(.source == null and $sides[.name] == "ensemblr")
    | "\($who) -> \(.name)\(if .kind then " [\(.kind)]" else "" end): a Concierge crate can't depend on one of Ensemblr's own" )
JQ

problems=$(jq -r "$program" <<<"$metadata")
if [ -n "$problems" ]; then
    printf '%s\n' "$problems" | sed 's/^/boundaries: /' >&2
    exit 1
fi
echo "boundaries: $(jq '.packages | length' <<<"$metadata") crates, each on its side"
