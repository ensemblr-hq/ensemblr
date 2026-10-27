#!/usr/bin/env bash
set -euo pipefail

printf '%s\n' "$*" >"${ENSEMBLR_STAPLER_LOG:?}"
