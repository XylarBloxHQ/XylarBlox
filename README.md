<div align="center">

<picture>
<source media="(prefers-color-scheme: light)" srcset="assets/XylarBloxDARK.png">
<img src="assets/XylarBloxWHITE.png" alt="XylarBlox logo" width="128">
</picture>

XylarBlox

Roblox and Roblox Studio on Linux, FreeBSD and macOS, with a launcher you'll want to look at.

![Release](https://img.shields.io/badge/release-latest-111111?style=for-the-badge) ![License](https://img.shields.io/badge/license-GPL--3.0-111111?style=for-the-badge) ![Platforms](https://img.shields.io/badge/platforms-Linux%20%7C%20FreeBSD%20%7C%20macOS-111111?style=for-the-badge) ![Performance](https://img.shields.io/badge/performance-benchmarks-111111?style=for-the-badge) ![Discord](https://img.shields.io/badge/discord-join-111111?style=for-the-badge&logo=discord&logoColor=white)

Install · Themes · Features · Build · Help

<img src="assets/screenshots/launcher.png" alt="The XylarBlox home page and settings" width="860">

</div>

On Linux, XylarBlox downloads the macOS Roblox client, keeps it up to date and runs it through Rosemary. You press one button and play.

Install

Download the file for your system from the latest release. All builds are for x86-64.

System	File	How to install it
Fedora 44 or newer	.rpm	sudo dnf install ./XylarBlox-v*-x86_64.rpm
Arch, CachyOS, EndeavourOS and Manjaro	.pkg.tar.zst	sudo pacman -U ./XylarBlox-v*-x86_64.pkg.tar.zst
Ubuntu, Linux Mint and most other distributions	.AppImage	chmod +x XylarBlox-v*.AppImage, then open it
Linux, by hand	.tar.gz	Unpack it and run bin/xylarblox. Needs GTK 4.18 and libadwaita 1.9

Then start XylarBlox and press Get Roblox.

FreeBSD: Experimental support is available on amd64 through the Linuxulator setup.

macOS: Platform support and installation instructions are not yet documented.

A .deb for Ubuntu 24.04, Linux Mint 22 and newer comes with the next release. Until then, use the AppImage there.

On Gentoo, you can compile XylarBlox and Rosemary for your own processor with one command.

You can also build it yourself as a Flatpak or with Nix.

Themes

Seven drawn looks everywhere, plus 9 video themes on Linux from the next release. The motion pauses while you play and follows your system's reduced animation setting.

<img src="assets/screenshots/themes.webp" alt="The XylarBlox themes side by side" width="860">

Theme	What it looks like
Monochrome	Black and white, with lines that draw themselves in
Mac Tahoe	Light glass over a gray grid
Noctalia	Midnight blue with lilac accents
Topo Drift	Contour lines of a landscape that keeps shifting
White Sakura	A white tree over misty water, with falling petals
Event Horizon	A black hole and its spinning disk
Paper Tide	Layers of gray paper moving like waves
9 video themes	Moving 4K wallpapers: Femme Soule, Marin Kitagawa, Weathering with You, 5 Centimeters per Second, Kyojuro Rengoku, Son Goku, Raphtalia, Doctor Doom and Mercedes SL65. The videos come from Community-Themes the first time you pick one
Your own video	Any MP4, WebM or MKV

Pick yours in Settings → General → App theme. Right below it, Font → Wide gives titles and buttons a broader look.

Features

Most features are designed for Linux and powered by Rosemary.

Play

Roblox Player and Roblox Studio in one place, installed and updated for you
Opens Roblox links from your browser, and place files from your file manager
Search a game from Home, paste a link, or jump back into a recent one
Recent servers, with one click to go back
Several accounts, each with its own sign-in and files, side by side if you like
Controllers: see which ones are connected, give Roblox access to them and set a deadzone for sticks that drift
VR through OpenXR

Tune

Performance boost: runs Roblox on your separate graphics card at the fastest power profile, and tells you what it does on your PC
FPS cap and graphics API or renderer. Frame pacing and a choice of graphics card
FastFlags editor that knows Roblox's allowlist
Picks the faster renderer by itself: OpenGL on older built-in AMD graphics, Metal through Vulkan elsewhere
Gamescope with FSR upscaling: Roblox draws fewer pixels and still fills the screen
Optional optical flow motion blur for Rosemary and Android. Turn on Gamescope in Settings and set Motion blur to 100 for normal strength or 0 to turn it off. This uses Gamescope's ReShade FX support on X11 or Wayland. It requires a compatible Vulkan driver and can increase GPU load. Android starts outside Gamescope until you sign in. Studio, VR and custom Gamescope wrappers are excluded. A manually selected Gamescope effect takes priority.
VKIntox shaders for Rosemary Metal and Android Vulkan. Install VKIntox and its SweetFX package for the launcher presets. Existing enable, sharpness and smoothing preferences carry over. Custom vkBasalt files remain available for reference. Use a VKIntox profile at $XDG_CONFIG_HOME/xylarblox/VKIntox.conf (defaults to ~/.config/xylarblox/VKIntox.conf) or set VKINTOX_CONFIG_FILE for custom effects.
MangoHud overlay, Feral GameMode and your own launch wrappers

Build

Connect Claude Code, Codex, Cursor and other AI tools to Roblox Studio through its MCP server (needs the next Rosemary)

Make it yours

Custom sounds, cursors, fonts and textures. The classic Roblox footsteps and pointers are available
Android shares the Mods font and pointer controls. For individual files, open Your files in the Android Mods page and mirror the APK path beneath assets/, for example content/textures/Cursors/KeyboardMouse/ArrowCursor.png. Files in this folder take priority over presets. The APK stays unchanged.
Mods are switched off automatically if they make Roblox crash
Discord status, playtime counter and system tray
English and Italian, and from the next release German, Polish, Turkish, Spanish and Argentine Spanish. Gubbyglish and UwUish too, if you must
Search the settings to find any option

Stay private (all optional, in Settings → Privacy)

Hide your personal files from Roblox, which can otherwise see your whole disk
Block Roblox's telemetry and crash-report servers, voice chat or any address you choose
Cut Roblox off from your keyring, SSH keys and other desktop services, and stop it leaving memory dumps
Ask before a website opens Roblox
Keep no server history, and clean up after every session or sign out
Lock XylarBlox's folders so other accounts on your computer can't read them
Diagnostics archives leave out cookies and join tickets

The privacy policy lists every service XylarBlox contacts.

Help
Ask on Discord.
Found a bug? Create an archive in Settings → General with the diagnostics button and attach it to an issue.
Looking for logs or mods? See where XylarBlox keeps its files.
Trying the Custom Roblox UI beta? See what it does and what it can't do.
Contributing

Read CONTRIBUTING.md and the AI usage policy first, then follow the build guide.

Want XylarBlox in your language? Translate it on Crowdin, no coding needed.

Contributors
	
<img src="https://github.com/mrmariixx.png?size=96" width="64" alt=""><br>Mrmariix	<img src="https://github.com/KingAR1000.png?size=96" width="64" alt=""><br>KingAR1000
<img src="https://github.com/Koulmoir.png?size=96" width="64" alt=""><br>Koulmoir	<img src="https://github.com/usbstarzz-ux.png?size=96" width="64" alt=""><br>usbstarzz-ux

Translations

Who	Language
Benja Notto Contrera (KrossStars)	Spanish and Argentine Spanish
May<3 (mayonezzexe)	Polish
Ninjas Dibo (ItzMulti)	German
Lutz Müller (Horst12309)	German
Miki ciaoSonoMichi2022 (michitaliano131l)	Italian
Cloaker	Turkish
Credits
Quadra — the MIT-licensed launcher XylarBlox is based on.
Rosemary — runs the macOS Roblox client on Linux.
hypr-motionblur by s1mpl3d — source of the optical flow and directional blur shaders adapted for Gamescope. See the original MIT license.
GTK and libadwaita — the desktop UI framework.
License

XylarBlox is licensed under GPL-3.0-only. The parts that come from Quadra keep their MIT license notice.

XylarBlox isn't affiliated with or endorsed by Roblox Corporation.
