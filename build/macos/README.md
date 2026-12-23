# macOS builds

Supported build targets are aarch64-apple-darwin for Apple Silicon and x86_64-apple-darwin for Intel. Both use the native desktop view and shared Player settings editor.

On a Mac with Rust, Python 3.11+, pkg-config and GTK4 4.18+ development libraries installed, run from the project directory:

```sh
bash build/macos/build.sh
```

The script tests and builds the host architecture, verifies the Mach-O architecture, and writes target/dist/XylarBlox-macOS-arm64.zip or target/dist/XylarBlox-macOS-x86_64.zip. Dependencies must match the host architecture. The macOS workflow performs these steps on separate Apple Silicon and Intel runners.

Packages bundle GTK4, libadwaita and their runtime libraries and data. Current binaries require macOS 15+. Bundles are ad-hoc signed when a signing tool is available. Native execution still requires testing on Intel and Apple Silicon. See MAC_TESTS_IT.md in the project root.

Both ARM64 and Intel x86_64 binaries have been cross-linked on Linux and packaged with verified Mach-O architectures. Native runtime validation remains pending. A successful package metadata check alone does not establish runtime compatibility.
