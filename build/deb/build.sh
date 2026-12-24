#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(realpath "$0")")"

project="$(realpath ../..)"
target="${CARGO_TARGET_DIR:-$project/target}"
libraries_prefix=/usr/lib/xylarblox/bundled
minimum_glibc=2.39-0ubuntu8.14
minimum_gtk=4.22
minimum_libadwaita=1.9
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$project/Cargo.toml" | head -n1)"
staging="$(mktemp -d)"
trap 'rm -rf "$staging"' EXIT
root="$staging/root"
private="$root/usr/lib/xylarblox"
output="$PWD/XylarBlox-v$version-amd64.deb"

[ -e "$libraries_prefix/lib/libadwaita-1.so.0" ] \
    || { echo "Run build/deb/prepare.sh in Ubuntu 24.04 first" >&2; exit 1; }

export PKG_CONFIG_PATH="$libraries_prefix/lib/pkgconfig:$libraries_prefix/share/pkgconfig"
export RUSTFLAGS='-C link-arg=-Wl,--disable-new-dtags,-rpath,$ORIGIN/../lib'
export LD_LIBRARY_PATH="$libraries_prefix/lib"
(cd "$project" && cargo build --release --locked --workspace)

bundled_libraries_of() {
    ldd "$@" | awk -v prefix="$libraries_prefix/" 'index($3, prefix) == 1 { print $3 }' | sort -u
}

for program in xylarblox xylarblox-web-window; do
    install -Dm755 "$target/release/$program" "$private/bundled/bin/$program"
    mkdir -p "$private/system/bin"
    ln "$private/bundled/bin/$program" "$private/system/bin/$program"
done
mkdir -p "$private/bundled/lib"
bundled_libraries_of "$private"/bundled/bin/* | while read -r library; do
    install -m644 -s "$(realpath "$library")" "$private/bundled/lib/$(basename "$library")"
done
unset LD_LIBRARY_PATH
mkdir -p "$private/bundled/share/glib-2.0/schemas"
cp "$libraries_prefix"/share/glib-2.0/schemas/*.xml "$private/bundled/share/glib-2.0/schemas/"
"$libraries_prefix/bin/glib-compile-schemas" "$private/bundled/share/glib-2.0/schemas"

mkdir -p "$root/usr/bin"
sed "s|@GLIBC@|$minimum_glibc|; s|@GTK@|$minimum_gtk|; s|@LIBADWAITA@|$minimum_libadwaita|" \
    xylarblox.sh > "$root/usr/bin/xylarblox"
chmod 755 "$root/usr/bin/xylarblox"
install -m755 update-glibc.sh "$private/update-glibc"

install -Dm644 "$project/build/flatpak/org.xylarblox.XylarBlox.desktop" \
    "$root/usr/share/applications/org.xylarblox.XylarBlox.desktop"
install -Dm644 "$project/build/flatpak/org.xylarblox.XylarBlox.metainfo.xml" \
    "$root/usr/share/metainfo/org.xylarblox.XylarBlox.metainfo.xml"
install -Dm644 "$project/data/org.xylarblox.XylarBlox.xml" \
    "$root/usr/share/mime/packages/org.xylarblox.XylarBlox.xml"
mkdir -p "$root/usr/share/icons"
cp -r "$project/data/icons/hicolor" "$root/usr/share/icons/"
install -Dm644 copyright "$root/usr/share/doc/xylarblox/copyright"
install -m644 "$project"/assets/fonts/*-OFL.txt "$root/usr/share/doc/xylarblox/"
printf 'xylarblox (%s) noble; urgency=medium\n\n  * Release %s.\n\n -- Mrmariix <248965667+mrmariixx@users.noreply.github.com>  %s\n' \
    "$version" "$version" "$(date -R)" | gzip -9n > "$root/usr/share/doc/xylarblox/changelog.gz"
chmod -R u+rwX,go+rX,go-w "$root"

mkdir -p "$staging/debian" "$root/DEBIAN"
printf 'Source: xylarblox\n\nPackage: xylarblox\nArchitecture: any\n' > "$staging/debian/control"
libraries="$(cd "$staging" && dpkg-shlibdeps -O --ignore-missing-info \
    -Sroot -lroot/usr/lib/xylarblox/bundled/lib \
    root/usr/lib/xylarblox/bundled/bin/* root/usr/lib/xylarblox/bundled/lib/* \
    | sed -n 's/^shlibs:Depends=//p' | sed 's/libc6 ([^)]*), //')"
size="$(du -sk --exclude=DEBIAN "$root" | cut -f1)"
sed "s|@VERSION@|$version|; s|@SIZE@|$size|; s|@GLIBC@|$minimum_glibc|; s|@LIBRARIES@|$libraries|" \
    control.in > "$root/DEBIAN/control"
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)

dpkg-deb --root-owner-group -Zzstd -z19 --build "$root" "$output"
