#!/usr/bin/env bash
set -euo pipefail
project_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$project_dir"
cargo build --release --offline
arch=$(uname -m)
package_dir="$project_dir/dist/XylarBlox-linux-$arch"
mkdir -p "$package_dir/bin" "$package_dir/assets" "$package_dir/docs"
install -m755 target/release/xylarblox "$package_dir/bin/xylarblox"
install -m644 assets/XylarBloxWHITE.png assets/XylarBloxDARK.png "$package_dir/assets/"
mkdir -p "$package_dir/assets/icons"
install -m644 assets/icons/LICENSE assets/icons/SOURCE.json "$package_dir/assets/icons/"
install -m644 README.md THIRD_PARTY.md "$package_dir/"
install -m644 docs/*.md "$package_dir/docs/"
if [[ -d docs/validation ]]; then cp -R docs/validation "$package_dir/docs/"; fi
install -m755 tools/install-linux.sh "$package_dir/install.sh"
tar -C dist -czf "dist/XylarBlox-linux-$arch.tar.gz" "XylarBlox-linux-$arch"
printf 'Package: %s\n' "$project_dir/dist/XylarBlox-linux-$arch.tar.gz"
