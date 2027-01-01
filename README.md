<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/XylarBloxDARK.png">
  <img src="assets/XylarBloxWHITE.png" alt="XylarBlox logo" width="128">
</picture>

# XylarBlox

**Roblox and Roblox Studio on Linux, with a launcher you'll want to look at.**<br>
FreeBSD and macOS support is experimental.

[![Release](https://img.shields.io/github/v/release/XylarBloxHQ/XylarBlox?style=for-the-badge&color=111111)](https://github.com/XylarBloxHQ/XylarBlox/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-111111?style=for-the-badge)](LICENSE)
[![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20FreeBSD%20%7C%20macOS-111111?style=for-the-badge)](#install)
[![Performance](https://img.shields.io/badge/performance-benchmarks-111111?style=for-the-badge)](docs/performance.md)
[![Discord](https://img.shields.io/badge/discord-join-111111?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/CQ6Et3Kws7)

[Install](#install) · [Themes](#themes) · [Features](#features) · [Build](docs/building.md) · [Help](#help) · [Contributing](#contributing)

<img src="assets/screenshots/launcher.png" alt="The XylarBlox home page and settings" width="860">

</div>

On Linux, XylarBlox downloads the macOS Roblox client, keeps it up to date and runs it through [Rosemary](https://github.com/microlift/rosemary). You press one button and play.

## Install

1. Download the file for your system from the [latest release](https://github.com/XylarBloxHQ/XylarBlox/releases/latest). All of them are for x86-64.
2. Install it with the command below.
3. Start XylarBlox and press **Get Roblox**.

| System | File | How to install it |
| --- | --- | --- |
| Fedora 44 or newer | `.rpm` | `sudo dnf install ./XylarBlox-v*-x86_64.rpm` |
| Arch, CachyOS, EndeavourOS, Manjaro | `.pkg.tar.zst` | `sudo pacman -U ./XylarBlox-v*-x86_64.pkg.tar.zst` |
| Ubuntu 24.04, Linux Mint 22 or newer | `.deb` | `sudo apt install ./XylarBlox-v*-amd64.deb` |
| Most other distributions | `.AppImage` | `chmod +x XylarBlox-v*.AppImage`, then open it |
| Linux, by hand | `.tar.gz` | Unpack it and run `bin/xylarblox`. Needs GTK 4.18 and libadwaita 1.9 |

**Gentoo:** [compile XylarBlox and Rosemary for your own processor](docs/gentoo.md) with one command.

**Flatpak and Nix:** [build it yourself](docs/building.md).

### Experimental platforms

- **FreeBSD (amd64):** download the `FreeBSD-amd64-Linuxulator.tar.gz` file and follow the [Linuxulator setup](docs/freebsd.md). It runs the Linux build, and we haven't tested it on FreeBSD yet.
- **macOS 15 or newer:** releases don't include a macOS download yet. You can [build it on a Mac](build/macos/README.md), but it still needs testing on real hardware.

## Themes

Seven drawn looks everywhere, plus nine video themes on Linux. The motion pauses while you play and follows your system's reduced animation setting.

<div align="center">
  <img src="assets/screenshots/themes.webp" alt="The XylarBlox themes side by side" width="860">
</div>

| Theme | What it looks like |
| --- | --- |
| **Monochrome** | Black and white, with lines that draw themselves in |
| **Mac Tahoe** | Light glass over a gray grid |
| **Noctalia** | Midnight blue with lilac accents |
| **Topo Drift** | Contour lines of a landscape that keeps shifting |
| **White Sakura** | A white tree over misty water, with falling petals |
| **Event Horizon** | A black hole and its spinning disk |
| **Paper Tide** | Layers of gray paper moving like waves |
| **Video themes** (Linux) | Moving 4K wallpapers, downloaded from [Community-Themes](https://github.com/XylarBloxHQ/Community-Themes) the first time you pick one |
| **Your own video** (Linux) | Any MP4, WebM or MKV |

<details>
<summary><b>The nine video themes</b></summary>
<br>

Femme Soule · Marin Kitagawa · Weathering with You · 5 Centimeters per Second · Kyojuro Rengoku · Son Goku · Raphtalia · Doctor Doom · Mercedes SL65

</details>

Pick yours in **Settings → General → App theme**. Right below it, **Font → Wide** gives titles and buttons a broader look.

## Features

Most features are made for Linux and need Rosemary or Linux itself.

### Play

- Roblox Player and Roblox Studio in one place. On Linux they are installed and updated for you
- The Android version of Roblox on Linux, with its own settings
- Opens Roblox links from your browser, and place files from your file manager
- Search a game from Home, paste a link, or jump back into a recent one
- Go back to a recent server with one click
- Several accounts, each with its own sign-in and files, side by side if you like
- Controllers: see which ones are connected, give Roblox access to them and set a deadzone for sticks that drift
- VR through OpenXR

### Tune

- Performance boost: runs Roblox on your separate graphics card at the fastest power profile, and tells you what it does on your PC
- FPS cap, graphics API or renderer, frame pacing and graphics card selection
- Picks the faster renderer by itself: OpenGL on older built-in AMD graphics, Metal through Vulkan elsewhere
- FastFlags editor that knows Roblox's allowlist
- Gamescope with FSR upscaling: Roblox draws fewer pixels and still fills the screen
- Optional motion blur and [VKIntox](https://github.com/VKIntox/VKIntox) shaders
- MangoHud overlay, Feral GameMode and your own launch wrappers

We publish our [benchmarks](docs/performance.md), including the results we lose.

<details>
<summary><b>Motion blur setup</b></summary>
<br>

Optical flow motion blur works with Rosemary and Android on Linux. Turn on **Gamescope** in Settings and set **Motion blur** to `100` for normal strength, or `0` to turn it off.

- It uses Gamescope's ReShade FX support on X11 or Wayland, needs a compatible Vulkan driver and can increase GPU load.
- Android starts outside Gamescope until you sign in.
- Studio, VR and custom Gamescope wrappers are excluded.
- A Gamescope effect that you select yourself takes priority.

</details>

<details>
<summary><b>VKIntox shader setup</b></summary>
<br>

VKIntox shaders work with Rosemary Metal and Android Vulkan. Install VKIntox and its SweetFX package to use the launcher presets. Your existing enable, sharpness and smoothing preferences carry over, and custom vkBasalt files remain available for reference.

For custom effects, put a profile in `$XDG_CONFIG_HOME/xylarblox/VKIntox.conf` (by default `~/.config/xylarblox/VKIntox.conf`) or set `VKINTOX_CONFIG_FILE`.

</details>

### Build

- Connect Claude Code, Codex, Cursor and other AI tools to Roblox Studio through its MCP server (needs the next Rosemary)

### Make it yours

- Custom sounds, cursors, fonts and textures, including the classic Roblox footsteps and pointers
- Mods are switched off automatically if they make Roblox crash
- Discord status, playtime counter and system tray
- English, Italian, German, Polish, Turkish, Spanish and Argentine Spanish. Gubbyglish and UwUish too, if you must
- Search the settings to find any option

<details>
<summary><b>Custom files on Android</b></summary>
<br>

Android shares the **Mods** font and pointer controls. To replace single files, open **Your files** in the Android Mods page and mirror the APK path beneath `assets/`, for example `content/textures/Cursors/KeyboardMouse/ArrowCursor.png`. Your files take priority over presets, and the APK stays unchanged.

</details>

### Stay private

All optional, in **Settings → Privacy**.

- Hide your personal files from Roblox, which can otherwise see your whole disk
- Block Roblox's telemetry and crash-report servers, voice chat or any address you choose
- Cut Roblox off from your keyring, SSH keys and other desktop services, and stop it leaving memory dumps
- Ask before a website opens Roblox
- Keep no server history, and clean up or sign out after every session
- Lock XylarBlox's folders so other accounts on your computer can't read them
- Diagnostics archives leave out cookies and join tickets

The [privacy policy](PRIVACY.md) lists every service XylarBlox contacts.

## Help

- Ask on [Discord](https://discord.gg/CQ6Et3Kws7).
- Found a bug? Create an archive in **Settings → General** with the diagnostics button and attach it to an [issue](https://github.com/XylarBloxHQ/XylarBlox/issues).
- Looking for logs or mods? See [where XylarBlox keeps its files](docs/files.md).
- Trying the Custom Roblox UI beta? See [what it does and what it can't do](docs/custom-ui.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [AI usage policy](AI_USAGE_POLICY.md) first, then follow the [build guide](docs/building.md).

Want XylarBlox in your language? [Translate it on Crowdin](https://crowdin.com/project/xylarblox), no coding needed.

## Contributors

<table>
  <tr>
    <td align="center"><a href="https://github.com/mrmariixx"><img src="https://github.com/mrmariixx.png?size=96" width="64" alt=""><br><b>Mrmariix</b></a></td>
    <td align="center"><a href="https://github.com/KingAR1000"><img src="https://github.com/KingAR1000.png?size=96" width="64" alt=""><br><b>KingAR1000</b></a></td>
    <td align="center"><a href="https://github.com/Koulmoir"><img src="https://github.com/Koulmoir.png?size=96" width="64" alt=""><br><b>Koulmoir</b></a></td>
    <td align="center"><a href="https://github.com/usbstarzz-ux"><img src="https://github.com/usbstarzz-ux.png?size=96" width="64" alt=""><br><b>usbstarzz-ux</b></a></td>
    <td align="center"><a href="https://github.com/ourseraphiel"><img src="https://github.com/ourseraphiel.png?size=96" width="64" alt=""><br><b>ourseraphiel</b></a></td>
    <td align="center"><a href="https://github.com/zjuqni"><img src="https://github.com/zjuqni.png?size=96" width="64" alt=""><br><b>zjuqni</b></a></td>
  </tr>
</table>

### Translators

| Who | Language |
| --- | --- |
| [Benja Notto Contrera (KrossStars)](https://crowdin.com/profile/KrossStars) | Spanish and Argentine Spanish |
| [May&lt;3 (mayonezzexe)](https://crowdin.com/profile/mayonezzexe) | Polish |
| [Ninjas Dibo (ItzMulti)](https://crowdin.com/profile/ItzMulti) | German |
| [Lutz Müller (Horst12309)](https://crowdin.com/profile/Horst12309) | German |
| [Miki ciaoSonoMichi2022 (michitaliano131l)](https://crowdin.com/profile/michitaliano131l) | Italian |
| [Cloaker](https://crowdin.com/profile/Cloaker) | Turkish |

## Credits

- [Quadra](https://github.com/QuadraHQ/Quadra), the MIT-licensed launcher XylarBlox is based on
- [Rosemary](https://github.com/microlift/rosemary), which runs macOS apps on Linux
- [hypr-motionblur](https://github.com/s1mpl3d/hypr-motionblur) by [s1mpl3d](https://github.com/s1mpl3d), based on Hypr-DarkWindow by micha4w. XylarBlox adapts its optical flow and directional blur shaders for Gamescope under the [original MIT license](gamescope/LICENSE-hypr-motionblur)
- [GTK](https://gtk.org) and [libadwaita](https://gnome.pages.gitlab.gnome.org/libadwaita/)

## License

XylarBlox is licensed under [GPL-3.0-only](LICENSE). The parts that come from Quadra keep their [MIT license notice](LICENSE-QUADRA), and so does the signature check that comes from Tetra.

XylarBlox isn't affiliated with or endorsed by Roblox Corporation.
