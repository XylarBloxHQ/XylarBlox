<p align="center">
  <img src="data/icons/hicolor/256x256/apps/org.xylarblox.XylarBlox.png" alt="XylarBlox logo" width="160">
</p>

<h1 align="center">
 XylarBlox, by XylarBloxHQ.
</h1>

 <p align="center">
    <a href="https://discord.gg/CQ6Et3Kws7">
      <img src="https://img.shields.io/badge/Discord-join-5865F2?logo=discord&logoColor=white" alt="Discord" width="140">
   </a>
 </p>

<p align="center">
  A bootstrapper for the macOS Roblox Player & Studio client, running on Linux through <a href="https://github.com/microlift/rosemary">Rosemary</a>.
</p>

## Install

**For the moment, XylarBlox is only available for Ubuntu** (24.04 and 26.04, x86-64).

<a href="https://github.com/Raye-Linux/store">
  <img src="assets/raye-store-badge.png" alt="Get it on Raye Store" width="220">  ///// NOT YET
</a>

You can also download the `.deb` package from [Releases](https://github.com/XylarBloxHQ/XylarBlox/releases/latest) and open it to install it.

## Build instructions

These are for developers. Only the Ubuntu package is released for the moment.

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

**Build a Debian package (as root in an Ubuntu 24.04 container):**

```
./build/deb/prepare.sh
./build/deb/build.sh
```

The package is written to `build/deb/XylarBlox-v<version>-amd64.deb`. `prepare.sh` installs the build dependencies and builds the GTK and libadwaita that the package carries, because Ubuntu 24.04 ships older ones. The package needs glibc 2.39-0ubuntu8.14 or newer; when it is missing, XylarBlox offers to update it from the system's repositories.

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

XylarBlox downloads its own build of Rosemary from [rosemary-xbhq](https://github.com/XylarBloxHQ/rosemary-xbhq/releases), for x86-64 and aarch64.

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
