#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$(realpath "$0")")"

project="$(realpath ../..)"
target="${CARGO_TARGET_DIR:-$project/target}"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$project/Cargo.toml" | head -n1)"
staging="$PWD/staging"
root="$staging/root"
output="$PWD/XylarBlox-v$version-amd64.deb"

(cd "$project" && cargo build --release --locked --workspace)

rm -rf "$staging"
install -Dm755 "$target/release/xylarblox" "$root/usr/bin/xylarblox"
install -Dm755 "$target/release/xylarblox-web-window" "$root/usr/bin/xylarblox-web-window"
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
printf 'xylarblox (%s) resolute; urgency=medium\n\n  * Release %s.\n\n -- Mrmariix <248965667+mrmariixx@users.noreply.github.com>  %s\n' \
    "$version" "$version" "$(date -R)" | gzip -9n > "$root/usr/share/doc/xylarblox/changelog.gz"
chmod -R u+rwX,go+rX,go-w "$root"

mkdir -p "$staging/debian" "$root/DEBIAN"
printf 'Source: xylarblox\n\nPackage: xylarblox\nArchitecture: any\n' > "$staging/debian/control"
libraries="$(cd "$staging" && dpkg-shlibdeps -O root/usr/bin/* | sed -n 's/^shlibs:Depends=//p')"
size="$(du -sk --exclude=DEBIAN "$root" | cut -f1)"
sed "s|@VERSION@|$version|; s|@SIZE@|$size|; s|@LIBRARIES@|$libraries|" control.in > "$root/DEBIAN/control"
(cd "$root" && find usr -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums)

dpkg-deb --root-owner-group -Zzstd -z19 --build "$root" "$output"
rm -rf "$staging"
