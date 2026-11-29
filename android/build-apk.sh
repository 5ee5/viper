#!/bin/sh
# Build target/android-artifacts/release/apk/viper.apk in Docker.
# Extra arguments go to `cargo quad-apk build --release`, e.g. --nosign.
#
# The debug signing key is kept in $VIPER_ANDROID_KEYS (default
# ~/.config/viper-android), so each build installs over the last one on a
# phone. Files the container writes go to the repo folder's owner, even
# when run with sudo.
set -eu
cd "$(dirname "$0")/.."
keys="${VIPER_ANDROID_KEYS:-${XDG_CONFIG_HOME:-$HOME/.config}/viper-android}"
mkdir -p "$keys"
docker build -t viper-apk android
docker run --rm \
    -v "$PWD":/root/src -v "$keys":/root/.android -w /root/src \
    -e OWNER="$(stat -c %u:%g .)" \
    viper-apk \
    sh -c 'cargo quad-apk build --release "$@"; s=$?; chown -R "$OWNER" target /root/.android; exit $s' \
    sh "$@"
