#!/usr/bin/env bash
# Shared identity and path calculation for Ensemblr's macOS artifacts.
set -euo pipefail

ENSEMBLR_PACKAGING_ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
ENSEMBLR_PACKAGING_OUT=${ENSEMBLR_MAC_OUT:-"$ENSEMBLR_PACKAGING_ROOT/target/macos"}

ensemblr_packaging_fail() {
    echo "ensemblr macOS packaging: $*" >&2
    exit 1
}

ensemblr_packaging_identity() {
    ENSEMBLR_BUILD_CHANNEL=${ENSEMBLR_BUILD_CHANNEL:-release}
    case $ENSEMBLR_BUILD_CHANNEL in
    release)
        ENSEMBLR_APP_NAME=Ensemblr
        ENSEMBLR_APP_ID=dev.soldunov.ensemblr
        ENSEMBLR_ARTIFACT_NAME=Ensemblr
        ENSEMBLR_LOG_VARIABLE=ENSEMBLR_LOG_FILE
        ;;
    canary)
        ENSEMBLR_APP_NAME="Ensemblr Canary"
        ENSEMBLR_APP_ID=dev.soldunov.ensemblr-canary
        ENSEMBLR_ARTIFACT_NAME=Ensemblr-Canary
        ENSEMBLR_LOG_VARIABLE=ENSEMBLR_CANARY_LOG_FILE
        ;;
    dev)
        ENSEMBLR_APP_NAME="Ensemblr Next"
        ENSEMBLR_APP_ID=dev.soldunov.ensemblr-next
        ENSEMBLR_ARTIFACT_NAME=Ensemblr-Next
        ENSEMBLR_LOG_VARIABLE=ENSEMBLR_NEXT_LOG_FILE
        ;;
    *) ensemblr_packaging_fail "unknown ENSEMBLR_BUILD_CHANNEL $ENSEMBLR_BUILD_CHANNEL" ;;
    esac
    ENSEMBLR_AGENT_LABEL=$ENSEMBLR_APP_ID.daemon

    local arch=${ENSEMBLR_MAC_ARCH:-native}
    if [ "$arch" = native ]; then
        case $(uname -m) in
        arm64 | aarch64) arch=arm64 ;;
        x86_64) arch=x64 ;;
        *) ensemblr_packaging_fail "unsupported host architecture $(uname -m)" ;;
        esac
    fi
    case $arch in
    arm64)
        ENSEMBLR_RUST_TARGET=aarch64-apple-darwin
        ENSEMBLR_ARTIFACT_ARCH=arm64
        ;;
    x64 | x86_64)
        ENSEMBLR_RUST_TARGET=x86_64-apple-darwin
        ENSEMBLR_ARTIFACT_ARCH=x64
        ;;
    *) ensemblr_packaging_fail "unknown ENSEMBLR_MAC_ARCH $arch" ;;
    esac

    case ${ENSEMBLR_BUILD_PACKAGE_MANAGER:-} in
    "" | homebrew | nix) ;;
    *) ensemblr_packaging_fail "unknown ENSEMBLR_BUILD_PACKAGE_MANAGER $ENSEMBLR_BUILD_PACKAGE_MANAGER" ;;
    esac

    ENSEMBLR_APP=$ENSEMBLR_PACKAGING_OUT/$ENSEMBLR_APP_NAME.app
    ENSEMBLR_VERSION=$("$ENSEMBLR_PACKAGING_ROOT/packaging/version.sh")
    ENSEMBLR_ARTIFACT_BASE=$ENSEMBLR_ARTIFACT_NAME-$ENSEMBLR_VERSION-$ENSEMBLR_ARTIFACT_ARCH
    ENSEMBLR_CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$ENSEMBLR_PACKAGING_ROOT/target"}
    ENSEMBLR_RELEASE_DIR=$ENSEMBLR_CARGO_TARGET_DIR/$ENSEMBLR_RUST_TARGET/release
    export ENSEMBLR_BUILD_CHANNEL
}

ensemblr_packaging_describe() {
    ensemblr_packaging_identity
    printf '%s\n' \
        "app_name=$ENSEMBLR_APP_NAME" \
        "app_id=$ENSEMBLR_APP_ID" \
        "agent_label=$ENSEMBLR_AGENT_LABEL" \
        "rust_target=$ENSEMBLR_RUST_TARGET" \
        "artifact_arch=$ENSEMBLR_ARTIFACT_ARCH" \
        "artifact_base=$ENSEMBLR_ARTIFACT_BASE"
}

ensemblr_packaging_uses_developer_id() {
    [ "${APPLE_SIGNING_IDENTITY:--}" != - ]
}

ensemblr_packaging_app_uses_developer_id() {
    local signature
    command -v codesign >/dev/null ||
        ensemblr_packaging_fail "no codesign; the app signature cannot be inspected"
    signature=$(codesign --display --verbose=2 "$ENSEMBLR_APP" 2>&1) ||
        ensemblr_packaging_fail "$ENSEMBLR_APP has no readable signature"
    ! grep -qx 'Signature=adhoc' <<<"$signature"
}

ensemblr_packaging_require_app_staple() {
    [ -d "$ENSEMBLR_APP" ] ||
        ensemblr_packaging_fail "there is no $ENSEMBLR_APP"
    if ! ensemblr_packaging_app_uses_developer_id; then
        ensemblr_packaging_uses_developer_id &&
            ensemblr_packaging_fail \
                "$ENSEMBLR_APP is signed ad hoc; rebuild it with the selected Developer ID"
        return 0
    fi
    command -v xcrun >/dev/null ||
        ensemblr_packaging_fail "no xcrun; Developer ID artifacts require a notarized app"
    xcrun stapler validate "$ENSEMBLR_APP" ||
        ensemblr_packaging_fail \
            "$ENSEMBLR_APP has no valid notarization staple; notarize it before archiving"
}

if [[ ${BASH_SOURCE[0]} == "$0" ]]; then
    case ${1:-} in
    describe) ensemblr_packaging_describe ;;
    require-app-staple)
        ensemblr_packaging_identity
        ensemblr_packaging_require_app_staple
        ;;
    *) ensemblr_packaging_fail "usage: common.sh describe|require-app-staple" ;;
    esac
fi
