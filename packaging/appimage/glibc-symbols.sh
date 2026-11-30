#!/usr/bin/env bash
set -euo pipefail

# Checks each ELF file under AppDir $2 against the glibc floor in AppRun $1.
# Only version requirements count. A bundled library can define versions of
# its own that no object in the AppImage imports. glibc 2.36 introduced
# the GLIBC_ABI_DT_RELR requirement for packed relative relocations.
check_symbols() {
    local minimum elf kind versions name version
    minimum=$(sed -n 's/^minimum_glibc=//p' "$1")
    if [[ ! $minimum =~ ^[0-9]+\.[0-9]+$ ]]; then
        echo "appimage: invalid glibc floor in $1" >&2
        return 1
    fi
    find "$2" -type f -print0 |
        while IFS= read -r -d '' elf; do
            kind=$(LC_ALL=C file -b "$elf")
            case $kind in ELF\ *) ;; *) continue ;; esac
            versions=$(LC_ALL=C readelf --version-info "$elf" |
                awk '/^Version / { needs = ($2 == "needs") }
                     needs && $2 == "Name:" && $3 ~ /^GLIBC_/ { print $3 }')
            for name in $versions; do
                case $name in
                    GLIBC_ABI_DT_RELR) version=2.36 ;;
                    *) version=${name#GLIBC_} ;;
                esac
                if [[ ! $version =~ ^[0-9]+(\.[0-9]+)+$ ]] ||
                    [ "$(printf '%s\n%s\n' "$version" "$minimum" | LC_ALL=C sort -V | tail -n 1)" != "$minimum" ]; then
                    echo "appimage: $elf requires $name, above the glibc $minimum floor in $1" >&2
                    return 1
                fi
            done
        done
}

check_symbols "$@"
