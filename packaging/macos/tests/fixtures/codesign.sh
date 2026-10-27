#!/usr/bin/env bash
set -euo pipefail

case ${ENSEMBLR_TEST_SIGNATURE:?} in
adhoc) printf '%s\n' 'Signature=adhoc' >&2 ;;
developer-id) printf '%s\n' 'Authority=Developer ID Application: Example (EXAMPLE123)' >&2 ;;
*) exit 2 ;;
esac
