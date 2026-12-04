#!/bin/sh
set -eu

[ "${1-}" = ___launch___ ] || exit 0
[ "$#" -eq 2 ] || exit 64
case "$2" in
    /*.app) ;;
    *) exit 64 ;;
esac
bundle=$(CDPATH= cd -P -- "${0%/*}/../../../../../.." && pwd -P) || exit 66
target=$(CDPATH= cd -P -- "$2" && pwd -P) || exit 66
[ "$target" = "$bundle" ] || exit 64
exec /usr/bin/open "$bundle"
