#!/usr/bin/env bash
set -euo pipefail
runner=$(realpath "${1:?Pass the path to the Rosemary executable}")
cd "$(dirname "$0")/.."
mkdir -p target
test_root=$(mktemp -d "$PWD/target/cadence.XXXXXXXX")
trap 'rm -rf -- "$test_root"' EXIT
export XDG_DATA_HOME="$test_root/data" XDG_CONFIG_HOME="$test_root/config" XDG_CACHE_HOME="$test_root/cache"
export TMPDIR="$test_root/tmp" XDG_RUNTIME_DIR="$test_root/runtime"
mkdir -m 700 "$TMPDIR" "$XDG_RUNTIME_DIR"
export ROSEMARY_SERVER=off SDL_VIDEO_DRIVER=dummy ROSEMARY_AOT_CACHE=0 ROSEMARY_PREFIX_SETUP=download
unset ROSEMARY_SCREEN_REFRESH_RATE ROSEMARY_PREFIX_HOME
export XYLARBLOX_TEST_PREFIX="$test_root/prefix" XYLARBLOX_TEST_RUNNER="$runner" XYLARBLOX_TEST_PROBE="$test_root/display_probe"
clang -target x86_64-apple-macos11 -c tests/display_link_probe.c -o "$test_root/probe.o"
ld64.lld -arch x86_64 -platform_version macos 11.0 11.0 -undefined dynamic_lookup \
    -o "$XYLARBLOX_TEST_PROBE" "$test_root/probe.o" vr/libSystem.tbd
"$runner" prefix create "$XYLARBLOX_TEST_PREFIX"
cargo test -p xylarblox --locked --release measures_player_settings_with_rosemary -- --ignored --nocapture
