#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Build on macOS with native GTK4 development libraries." >&2
    exit 1
fi
case "$(uname -m)" in
    arm64) target=aarch64-apple-darwin; architecture=arm64; default_minimum=15.0 ;;
    x86_64) target=x86_64-apple-darwin; architecture=x86_64; default_minimum=14.0 ;;
    *) echo "Unsupported macOS architecture" >&2; exit 1 ;;
esac
pkg-config --atleast-version=4.18 gtk4
cellar="${XYLARBLOX_CELLAR:-$(brew --cellar 2>/dev/null || echo /usr/local/Cellar)}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-$default_minimum}"
cargo test --locked --release -p xylarblox --target "$target"
cargo build --locked --release -p xylarblox --target "$target"
lipo -verify_arch "$architecture" "target/$target/release/xylarblox"
python3 build/macos/package.py "target/$target/release/xylarblox" \
    "target/dist/XylarBlox-macOS-$architecture.zip" --architecture "$architecture" \
    --cellar "$cellar"
verification_directory="$(mktemp -d)"
trap 'rm -rf "$verification_directory"' EXIT
unzip -q "target/dist/XylarBlox-macOS-$architecture.zip" -d "$verification_directory"
python3 build/macos/verify.py "$verification_directory/XylarBlox.app"
