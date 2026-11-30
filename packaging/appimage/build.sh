#!/usr/bin/env bash
# Builds target/appimage/<App>-<version>-x86_64.AppImage (ADR 0024), for the
# app its first argument names: `concierge` (the default) or `ensemblr`.
#
# Runs on Ubuntu 24.04, whose glibc is the oldest the AppImage runs on, after
# build-deps.sh. `just appimage` runs it on the release workflow's runner and
# `just appimage-docker` in an ubuntu:24.04 container anywhere else.
#
# linuxdeploy copies the binaries and the libraries they link into an AppDir
# and points their RUNPATH at it; appimagetool packs the AppDir behind the
# static type-2 runtime, which needs only `fusermount3` on the host.
#
# What the AppImage leaves to the host:
# - glibc and everything else on linuxdeploy's excludelist, which includes
#   libX11, libxcb, libwayland-client, fontconfig and freetype.
# - The GPU stack: the Vulkan loader, libGL, libEGL, libdrm and libgbm. GPUI
#   opens Vulkan with dlopen, so linuxdeploy never sees it; the check at the
#   end makes sure none of them got in.
# - libpipewire-0.3, which the daemon links for Computer use. A bundled copy
#   would load the host's SPA plugins with its own ABI. Every desktop with the
#   ScreenCast portal has it.
# What it bundles: libxkbcommon and libxkbcommon-x11, which GPUI links, and
# whatever they need beyond the excludelist.
set -euo pipefail

root=$(cd "$(dirname "$0")/../.." && pwd)
here="$root/packaging/appimage"
out="$root/target/appimage"
version=$("$root/packaging/version.sh")
app=${1:-concierge}

linuxdeploy_url=https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
linuxdeploy_sha256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
appimagetool_url=https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
appimagetool_sha256=ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0
runtime_url=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d

# Both apps are release builds, so the updater treats them as self-updating
# copies (ADR 0218).
export ENSEMBLR_BUILD_CHANNEL=release

# Per app: the Cargo packages whose binaries ship, the binaries, the desktop
# entry's id and the file name's prefix. Concierge's daemon finds
# concierge-sandbox-init and concierge-computer-use-mcp next to itself;
# Ensemblr's ships its daemon, CLI and app, as its Nix package does.
case "$app" in
concierge)
    name=EnsemblrConcierge
    app_id=dev.ensemblr.concierge
    packages=(concierge-daemon ensemblr-sandbox concierge-computer-use concierge-cli concierge-app)
    binaries=(concierge-daemon concierge-sandbox-init concierge-computer-use-mcp concierge concierge-app)
    desktop_file="$root/packaging/linux/$app_id.desktop"
    icon_file="$root/packaging/linux/$app_id.svg"
    apprun="$here/AppRun"
    ;;
ensemblr)
    name=Ensemblr
    packages=(ensemblr-daemon ensemblr-cli ensemblr-app)
    binaries=(ensemblr-daemon ensemblr ensemblr-app)
    # The entry the Nix package installs, whatever its id is called; the
    # icon's name is the entry's `Icon=`.
    desktop_file=$(grep -l '^Exec=ensemblr-app$' "$root"/packaging/linux/*.desktop)
    if [ ! -f "$desktop_file" ]; then
        echo "appimage: no desktop entry in packaging/linux starts ensemblr-app" >&2
        exit 1
    fi
    app_id=$(sed -n 's/^Icon=//p' "$desktop_file")
    icon_file="$root/packaging/linux/ensemblr-icons/512.png"
    apprun="$here/AppRun.ensemblr"
    ;;
*)
    echo "appimage: unknown app '$app'; use concierge or ensemblr" >&2
    exit 1
    ;;
esac
appimage="$out/$name-$version-x86_64.AppImage"

# Neither GPU drivers nor PipeWire come from the AppImage; see above.
host_libraries=('libvulkan.so*' 'libGL.so*' 'libGLX*' 'libGLdispatch*' 'libEGL*'
    'libdrm.so*' 'libgbm.so*' 'libpipewire-0.3.so*' 'libspa-*')

fail() {
    echo "appimage: $*" >&2
    exit 1
}

check_host() {
    [ "$(uname -m)" = x86_64 ] || fail "only x86_64 is built"
    # shellcheck source=/dev/null
    . /etc/os-release
    if [ "${ID-}" != ubuntu ] || [ "${VERSION_ID-}" != 24.04 ]; then
        fail "build on Ubuntu 24.04, whose glibc the AppImage needs at least; elsewhere run \`just appimage-docker\`"
    fi
    if ! command -v cargo >/dev/null && [ -f "$HOME/.cargo/env" ]; then
        # shellcheck source=/dev/null
        . "$HOME/.cargo/env"
    fi
    command -v cargo >/dev/null || fail "no cargo; run packaging/appimage/build-deps.sh first"
}

# fetch URL SHA256 FILE: downloads URL to FILE unless FILE already has that
# checksum, and refuses a download that doesn't.
fetch() {
    local url=$1 sum=$2 file=$3
    if echo "$sum  $file" | sha256sum --check --status 2>/dev/null; then
        return
    fi
    curl --fail --location --silent --show-error --output "$file.part" "$url"
    echo "$sum  $file.part" | sha256sum --check --quiet || fail "$url doesn't have the pinned checksum"
    chmod +x "$file.part"
    mv "$file.part" "$file"
}

build_binaries() {
    local arguments=()
    for package in "${packages[@]}"; do
        arguments+=(-p "$package")
    done
    # The build Settings' About shows (ADR 0040). The release passes them in,
    # as git can't read its worktree in the container. Without either, as in a
    # bare container, About says "development build".
    local commit=${CONCIERGE_GIT_COMMIT:-${ENSEMBLR_GIT_COMMIT:-}}
    local date=${CONCIERGE_BUILD_DATE:-${ENSEMBLR_BUILD_DATE:-}}
    [ -n "$commit" ] || commit=$(git_head --short=12 2>/dev/null || true)
    [ -n "$date" ] || date=$(git_show --format=%cs 2>/dev/null || true)
    # A target directory of its own: these binaries link Ubuntu's libraries
    # and the dev shell's link Nix's, so neither should overwrite the other.
    CONCIERGE_GIT_COMMIT="$commit" CONCIERGE_BUILD_DATE="$date" \
        ENSEMBLR_GIT_COMMIT="$commit" ENSEMBLR_BUILD_DATE="$date" \
        CARGO_TARGET_DIR="$out/cargo" cargo build --release --locked "${arguments[@]}"
}

# git on the checkout, which in a container belongs to someone else.
git_head() {
    command -v git >/dev/null || return 1
    git -c safe.directory="$root" -C "$root" rev-parse "$@" HEAD
}

git_show() {
    command -v git >/dev/null || return 1
    git -c safe.directory="$root" -C "$root" show -s "$@" HEAD
}

# Stages the packaged binaries, libraries and entry point in AppDir $1.
make_appdir() {
    local appdir=$1 arguments=()
    for binary in "${binaries[@]}"; do
        arguments+=(--executable "$out/cargo/release/$binary")
    done
    for library in "${host_libraries[@]}"; do
        arguments+=(--exclude-library "$library")
    done
    rm -rf "$appdir"
    local icon=$out/icon/$app_id.${icon_file##*.}
    mkdir -p "$out/icon"
    cp "$icon_file" "$icon"
    "$out/tools/linuxdeploy" --appdir "$appdir" "${arguments[@]}" \
        --desktop-file "$desktop_file" --icon-file "$icon" \
        --custom-apprun "$apprun"
    cp "$here/glibc.sh" "$appdir/glibc.sh"
}

# Unpacks the AppImage, asks every program for its version and makes sure
# nothing the host provides was bundled.
check_appimage() {
    local scratch
    scratch=$(mktemp -d)
    (cd "$scratch" && env -u APPIMAGE_EXTRACT_AND_RUN "$appimage" --appimage-extract >/dev/null)
    local bin="$scratch/squashfs-root/usr/bin" lib="$scratch/squashfs-root/usr/lib"
    for binary in "${binaries[@]}"; do
        case "$binary" in
        *-init | *-mcp | ensemblr-app) ;;
        *) "$bin/$binary" --version ;;
        esac
    done
    for library in "${host_libraries[@]}"; do
        if compgen -G "$lib/$library" >/dev/null; then
            fail "bundled $library, which has to come from the host"
        fi
    done
    echo "appimage: bundled libraries:"
    ls "$lib"
    rm -rf "$scratch"
}

# Builds, checks and packs the selected AppImage, then prints its path and size.
main() {
    check_host
    mkdir -p "$out/tools"
    fetch "$linuxdeploy_url" "$linuxdeploy_sha256" "$out/tools/linuxdeploy"
    fetch "$appimagetool_url" "$appimagetool_sha256" "$out/tools/appimagetool"
    fetch "$runtime_url" "$runtime_sha256" "$out/tools/runtime-x86_64"
    # The tools are AppImages themselves; containers and runners have no FUSE.
    export APPIMAGE_EXTRACT_AND_RUN=1

    build_binaries
    make_appdir "$out/AppDir-$app"
    "$here/glibc-symbols.sh" "$apprun" "$out/AppDir-$app"
    rm -f "$appimage"
    ARCH=x86_64 VERSION=$version "$out/tools/appimagetool" --no-appstream \
        --runtime-file "$out/tools/runtime-x86_64" "$out/AppDir-$app" "$appimage"
    check_appimage
    echo "appimage: built $appimage ($(du -h "$appimage" | cut -f1))"
}

main "$@"
