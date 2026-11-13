#!/bin/sh
# Builds assets/runtime/libXylarCompat.dylib (x86_64 Mach-O for Darling) from
# src/runtime/compat/xylar_compat.c with clang and the Rust toolchain's lld.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
lld=${LLD:-$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | sed -n 's/^host: //p')/bin/rust-lld}
clang -target x86_64-apple-macos11 -O2 -fPIC -ffreestanding -fno-builtin -fno-stack-protector \
    -Wall -Werror -c "$root/src/runtime/compat/xylar_compat.c" -o "$work/xylar_compat.o"
mkdir -p "$root/assets/runtime"
"$lld" -flavor darwin -arch x86_64 -platform_version macos 11.0 11.0 -dylib \
    -install_name @rpath/libXylarCompat.dylib -undefined dynamic_lookup \
    -o "$root/assets/runtime/libXylarCompat.dylib" "$work/xylar_compat.o"
echo "$root/assets/runtime/libXylarCompat.dylib"
