#!/usr/bin/env bash
set -euo pipefail

sources="$(realpath "$1")"
prefix="$2"
system_modules=/usr/lib/x86_64-linux-gnu
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig:$prefix/share/pkgconfig"
export PATH="$prefix/bin:$PATH"
export LDFLAGS="-Wl,--disable-new-dtags,-rpath,$prefix/lib"
export LD_LIBRARY_PATH="$prefix/lib"

build() {
    local name="$1" source
    shift
    source="$(find "$sources" -mindepth 1 -maxdepth 1 -type d -name "$name-[0-9]*" -print -quit)"
    [ -n "$source" ] || { echo "No source for $name" >&2; exit 1; }
    [ ! -e "$source/.installed" ] || return 0
    rm -rf "$source/build"
    meson setup "$source/build" "$source" --prefix="$prefix" --libdir=lib \
        --buildtype=release --wrap-mode=nodownload "$@"
    ninja -C "$source/build" install
    touch "$source/.installed"
}

build wayland -Ddocumentation=false -Dtests=false -Ddtd_validation=false
build wayland-protocols -Dtests=false
build glib -Dtests=false -Dintrospection=disabled -Dman-pages=disabled -Dnls=disabled \
    -Dgio_module_dir="$system_modules/gio/modules"
build cairo -Dtests=disabled -Dglib=enabled -Dspectre=disabled -Dsymbol-lookup=disabled
build harfbuzz -Dtests=disabled -Ddocs=disabled -Dintrospection=disabled -Dglib=enabled \
    -Dfreetype=enabled -Dcairo=disabled -Dicu=disabled -Dutilities=disabled
build pango -Dintrospection=disabled -Dbuild-testsuite=false -Dbuild-examples=false
build gtk -Dintrospection=disabled -Dmedia-gstreamer=disabled -Dprint-cups=disabled \
    -Dbuild-demos=false -Dbuild-tests=false -Dbuild-testsuite=false -Dbuild-examples=false \
    -Dvulkan=enabled
build libadwaita -Dintrospection=disabled -Dvapi=false -Dtests=false -Dexamples=false
