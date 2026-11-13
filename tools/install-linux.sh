#!/usr/bin/env bash
# Run from the extracted package. Copies this app only, without system changes.
set -euo pipefail
package_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if [[ ! -x "$package_dir/bin/xylarblox" ]]; then
    printf 'Run install.sh from the extracted XylarBlox package.\n' >&2
    exit 1
fi
install_dir="${XYLARBLOX_INSTALL_DIR:-$HOME/.local/opt/XylarBlox}"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$install_dir/bin" "$install_dir/assets" "$install_dir/docs" "$data_dir/applications" "$HOME/.local/bin"
install -m755 "$package_dir/bin/xylarblox" "$install_dir/bin/.xylarblox-new-$$"
mv -f -- "$install_dir/bin/.xylarblox-new-$$" "$install_dir/bin/xylarblox"
cp -R "$package_dir/assets/." "$install_dir/assets/"
install -m644 "$package_dir/README.md" "$package_dir/THIRD_PARTY.md" "$install_dir/"
cp -R "$package_dir/docs/." "$install_dir/docs/"
ln -sfn "$install_dir/bin/xylarblox" "$HOME/.local/bin/xylarblox"
cat > "$data_dir/applications/io.xylar.XylarBlox.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=XylarBlox
Comment=Rust-powered Roblox launcher
Exec="$install_dir/bin/xylarblox"
Icon=$install_dir/assets/XylarBloxWHITE.png
Terminal=false
Categories=Game;
StartupWMClass=xylarblox
DESKTOP
printf 'Installed XylarBlox to %s. Qt 6 Quick and curl must be installed.\n' "$install_dir"
