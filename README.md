<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/XylarBloxDARK.png">
  <img src="assets/XylarBloxWHITE.png" alt="XylarBlox logo" width="128">
</picture>

# XylarBlox

**Roblox Player on Linux, powered by yx.**<br>
The yx integration is experimental.

[![Release](https://img.shields.io/github/v/release/XylarBloxHQ/XylarBlox?style=for-the-badge&color=111111)](https://github.com/XylarBloxHQ/XylarBlox/releases/latest)
[![License](https://img.shields.io/badge/license-GPL--3.0-111111?style=for-the-badge)](LICENSE)
[![Platforms](https://img.shields.io/badge/platform-Linux-111111?style=for-the-badge)](#install)
[![Discord](https://img.shields.io/badge/discord-join-111111?style=for-the-badge&logo=discord&logoColor=white)](https://discord.gg/CQ6Et3Kws7)

[Install](#install) · [Themes](#themes) · [Features](#features) · [Build](docs/building.md) · [Help](#help) · [Contributing](#contributing)

<img src="assets/screenshots/launcher.png" alt="The XylarBlox home page and settings" width="860">

</div>

XylarBlox is a launcher for Roblox Player on Linux. The current development branch uses the [yx runtime](https://github.com/XylarBloxHQ/yx-runtime), which runs the official macOS Roblox app. XylarBlox downloads the runtime and Roblox when you choose **Get yx**. The app and its files are not modified by the runtime.

Rosemary and the Android engine are no longer selectable in this launcher. Roblox Studio is not offered in the Linux launcher while its yx integration is unfinished. Existing saved settings are moved to yx when the launcher starts.

## Install

Build the current yx-only launcher from `main` by following the [build guide](docs/building.md). Published XylarBlox packages may predate this change. After starting the launcher, choose **Get yx** to install the supported runtime and Roblox Player.

You can also install [yx directly](https://github.com/XylarBloxHQ/yx-runtime#install). Its Linux, FreeBSD and macOS support and requirements are documented in that repository. XylarBlox's yx integration on Linux is experimental; FreeBSD and macOS launcher support has not been validated here.

## Themes

XylarBlox includes drawn themes and optional video themes on Linux. Animation pauses while you play and follows the system's reduced animation setting.

<div align="center">
  <img src="assets/screenshots/themes.webp" alt="XylarBlox themes" width="860">
</div>

Pick a theme in **Settings → General**.

## Features

- Launch Roblox Player, open Roblox links and return to recent games and servers.
- Keep separate Roblox account profiles and sign-in files.
- Choose the FPS cap, renderer, video memory limit and render scale for yx. Lower render scale changes image detail and remains an explicit choice.
- Use themes, Discord status, logs and the system tray.

Some settings inherited from earlier runtimes are not implemented by yx. The yx integration is experimental; see the [runtime README](https://github.com/XylarBloxHQ/yx-runtime) for current compatibility and performance limits.

## Help

Ask on [Discord](https://discord.gg/CQ6Et3Kws7) or [open an issue](https://github.com/XylarBloxHQ/XylarBlox/issues). The [privacy policy](PRIVACY.md) lists the services contacted by XylarBlox.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md), the [AI usage policy](AI_USAGE_POLICY.md) and the [build guide](docs/building.md). [Translations](https://crowdin.com/project/xylarblox) are welcome.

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
