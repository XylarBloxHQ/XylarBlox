# XylarBlox

**A high-performance, cross-platform Roblox launcher built with Rust.**

XylarBlox is an independent Roblox launcher designed to provide a modern experience, comprehensive customization, and performance-focused features across Windows, macOS, and Linux.

## Features

- **Rust-powered:** Built with Rust for efficient resource management and low overhead.
- **Account Manager:** Manage and switch between Roblox accounts.
- **Game Discovery:** Browse and access Roblox experiences.
- **FastFlags Manager:** Configure supported Roblox FastFlags.
- **Performance Engine:** Customize graphics settings and performance profiles.
- **Instance Manager:** Manage supported Roblox instances.
- **Automatic Roblox updates:** Roblox is downloaded, verified and kept up to date inside XylarBlox.
- **Cross-platform:** Designed for Windows, macOS, and Linux.

## Supported Platforms

| Platform | Roblox Runtime |
|---|---|
| Windows | Official Roblox client, downloaded and updated inside XylarBlox |
| macOS | Official Roblox client, downloaded and updated inside XylarBlox |
| Linux | Official macOS Roblox client running in [MacOBlox](https://github.com/narezy/MacOBlox) |

### Linux runtime

On Linux, XylarBlox uses [MacOBlox](https://github.com/narezy/MacOBlox) only. It is installed privately inside XylarBlox's data folder; your regular Flatpak installation is not changed.

Runtime compatibility and available features may vary depending on the project and system configuration.

## Technology

XylarBlox uses Rust as its primary programming language.

The architecture is designed around modular components, including:

- Core application logic
- Platform integrations
- Roblox management
- Runtime adapters
- Account management
- Performance configuration
- FastFlags management
- Diagnostics and updates

## Performance

XylarBlox aims to reduce launcher overhead and provide configurable Roblox performance settings.

Its performance engine focuses on supported configuration options, graphics settings, and process management.

Actual in-game FPS depends on hardware, drivers, Roblox updates, and runtime compatibility. Performance improvements are not guaranteed and should be benchmarked under equivalent conditions.

## Project Status

**Currently in development.**

Features, platform compatibility, and runtime integrations may change during development.

Not every planned feature is necessarily implemented yet.

## Security

XylarBlox is designed to use supported authentication and configuration mechanisms.

- No plaintext password storage.
- Configuration validation.
- Backup and rollback support.
- No modification of Roblox binaries.
- No security or anti-cheat bypasses.

## Contributing

Contributions, bug reports, and suggestions are welcome.

Before submitting a pull request:

1. Check existing issues.
2. Keep changes focused and modular.
3. Test your changes.
4. Include relevant information in your pull request.

## Disclaimer

XylarBlox is an independent community project and is not affiliated with, endorsed by, or sponsored by Roblox Corporation
Roblox is a trademark of Roblox Corporation!!!!

## License

The project's license will be specified in the repository's `LICENSE` file.
