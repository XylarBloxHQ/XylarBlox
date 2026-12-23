<p align="center">
  <img src="data/icons/hicolor/256x256/apps/org.xylarblox.XylarBlox.png" alt="XylarBlox logo" width="160">
</p>

<h1 align="center">
 XylarBlox, by XylarBloxHQ.
</h1>

 <p align="center">
    <a href="https://discord.gg/W8jXfngc8z">
      <img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord" width="140">
   </a>
 </p>

<p align="center">
  A bootstrapper for the macOS Roblox Player & Studio client, running on Linux through <a href="https://github.com/microlift/rosemary">Rosemary</a>.
</p>

## Install

<a href='https://flathub.org/apps/org.xylarblox.XylarBlox'>
  <img width='180' alt='Get it on Flathub' src='https://flathub.org/api/badge?locale=en'/>
</a>

or via the installation script:

```
curl -fsSL https://xylarbloxhq.org/install.sh | bash
```

This installs the newest XylarBlox as an AppImage in `~/.local/bin` and adds it to the app menu. Run it again to update.
Options go after `bash -s --`, for example `curl -fsSL https://xylarbloxhq.org/install.sh | bash -s -- --flatpak`:

- `--flatpak`: install the Flatpak bundle instead
- `--native`: build XylarBlox on this computer instead
- `--tarball`: same as native, but with pre-compiled binaries
- `--version TAG`: install a specific release, such as `v0.50.0-alpha.3`
- `--uninstall`: remove XylarBlox but keep its data and your Roblox sign-in; add `--purge` to delete those too

The installer checks every download against the release's `SHA256SUMS` before installing it.

## Build instructions

**Prerequisites:**

- Git
- Rust 1.88+
- GTK4, `gtk4-layer-shell` and libadwaita
- clang for VR support (optional; without it XylarBlox builds without VR)
- flatpak-builder for building Flatpaks
- curl for building AppImages

**Fetch source:**

```
git clone https://github.com/XylarBloxHQ/XylarBlox && cd xylarblox
```

**Build directly from source:**

```
cargo build
```

**Build Flatpak:**

```
cd build/flatpak && flatpak-builder --force-clean --user --install-deps-from=flathub --repo=repo --install build-dir org.xylarblox.XylarBlox.yml
```

**Build AppImage:**

```
./build/appimage/build.sh
```

The AppImage is written to `build/appimage/XylarBlox-x86_64.AppImage`.

**Build a Debian package (on Ubuntu 26.04):**

```
./build/deb/build.sh
```

The package is written to `build/deb/XylarBlox-v<version>-amd64.deb`. It needs `libgtk-4-dev`, `libadwaita-1-dev`, `libwebkitgtk-6.0-dev`, `libsoup-3.0-dev`, `clang`, `lld` and `dpkg-dev`.

**Nix:**

Try it without installing:

```sh
nix run github:XylarBloxHQ/XylarBlox
```

Flake input:

```Nix
{
  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    xylarblox.url = "github:XylarBloxHQ/XylarBlox";
  };
}
```

```Nix
{
  environment.systemPackages = with pkgs; [
    inputs.xylarblox.packages.${pkgs.stdenv.hostPlatform.system}.xylarblox
  ];
}
```

## Rosemary builds

XylarBlox downloads its own build of Rosemary from [rosemary-xbhq](https://github.com/XylarBloxHQ/rosemary-xbhq/releases), for x86-64 and aarch64. Until that repository has a release XylarBlox can use, it falls back to the builds published under the project's old name.

A release is picked up when:

- it's public, and neither a draft nor a prerelease
- its tag looks like `v0.6.2-xbhq.1`
- it has `SHA256SUMS` and `rosemary-steam-tool-<version>-<architecture>.tar.zst` (or `.tar.gz`)

## Relevant directories

- `~/.local/share/xylarblox`: Where XylarBlox stores its data
- `~/.local/share/xylarblox/prefix`: The Rosemary prefix Roblox runs in
- `~/.local/share/xylarblox/rosemary/<version>`: Installed Rosemary versions
- `~/.local/share/xylarblox/roblox`: The Roblox Player installation
- `~/.local/share/xylarblox/logs`: XylarBlox and Roblox logs
- `~/.local/share/xylarblox/modifications`: Your own files that XylarBlox overlays onto the Roblox client (see the Mods settings)
- `~/.local/share/xylarblox/mods-backup`: The original Roblox files that mods replaced, so they can be put back
- `~/.cache/xylarblox/downloads`: Downloaded files, such as Rosemary and Roblox packages
- `~/.cache/xylarblox/vr`: The VR library Rosemary loads into Roblox
- `~/.local/share/butter/runners` and `~/.var/app/io.github.microlift.butter/data/butter/runners`: Butter runner directories that XylarBlox also detects runners from

## License

GPL-3.0-only.
