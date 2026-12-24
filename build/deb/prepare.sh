#!/usr/bin/env bash
set -euo pipefail

here="$(dirname "$(realpath "$0")")"
sources="${1:-/src}"
prefix=/usr/lib/xylarblox/bundled
export DEBIAN_FRONTEND=noninteractive

[ "$(. /etc/os-release && echo "$VERSION_ID")" = 24.04 ] || { echo "Run this in Ubuntu 24.04" >&2; exit 1; }

printf '%s\n' 'Types: deb-src' 'URIs: http://archive.ubuntu.com/ubuntu/' 'Suites: resolute' \
    'Components: main universe' 'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg' \
    > /etc/apt/sources.list.d/newer-sources.sources
apt-get update
apt-get install -y --no-install-recommends \
    build-essential ca-certificates curl ninja-build pkg-config clang lld dpkg-dev flex bison \
    gettext sassc python3-packaging file glslc desktop-file-utils shared-mime-info iso-codes \
    libffi-dev libmount-dev libselinux1-dev libpcre2-dev zlib1g-dev libfreetype-dev \
    libfontconfig-dev libfribidi-dev libthai-dev libpixman-1-dev libpng-dev libjpeg-dev \
    libtiff-dev libexpat1-dev libxml2-dev libx11-dev libxext-dev libxrender-dev libxcb1-dev \
    libxcb-render0-dev libxcb-shm0-dev libxrandr-dev libxcursor-dev libxi-dev libxdamage-dev \
    libxfixes-dev libxinerama-dev libxkbcommon-dev libepoxy-dev libgraphene-1.0-dev \
    libgdk-pixbuf-2.0-dev libappstream-dev libvulkan-dev libdrm-dev librsvg2-dev \
    libcairo2-dev libwebkitgtk-6.0-dev libsoup-3.0-dev

mkdir -p "$sources"
cd "$sources"
for package in wayland wayland-protocols harfbuzz cairo meson; do
    compgen -G "${package}_*.dsc" > /dev/null || apt-get source --download-only "$package/resolute"
    [ -n "$(find . -maxdepth 1 -type d -name "$package-[0-9]*")" ] \
        || tar -xf "$(find . -name "${package}_*.orig.tar.*z")" --no-same-owner
done

while read -r _ archive; do
    name="${archive%%-*}"
    version="${archive#*-}"
    version="${version%.tar.xz}"
    [ -f "$archive" ] || curl -fsSLO "https://download.gnome.org/sources/$name/${version%.*}/$archive"
done < "$here/sources.sha256"
sha256sum -c "$here/sources.sha256"
while read -r _ archive; do
    [ -d "${archive%.tar.xz}" ] || tar -xf "$archive" --no-same-owner
done < "$here/sources.sha256"

printf '#!/bin/sh\nexec python3 "%s/meson.py" "$@"\n' "$(realpath meson-[0-9]*)" > /usr/local/bin/meson
chmod +x /usr/local/bin/meson
"$here/libraries.sh" "$sources" "$prefix"
