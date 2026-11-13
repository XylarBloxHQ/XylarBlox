# Third-party components

Qt 6 Core, Gui, Qml, Quick, Quick Controls and their runtime dependencies are
dynamically linked. They are not copied into this source repository. Follow the
license terms for the exact Qt distribution used, including LGPLv3 notices and
relinking requirements where applicable: https://doc.qt.io/qt-6/licensing.html.
The Qt Quick Controls Basic style is used. No proprietary Lunar assets are used.

MacOBlox (https://github.com/narezy/MacOBlox) is MIT licensed and publishes the documented Darling Flatpak. XylarBlox downloads
it only on request and does not include it in its source or launcher package.
`assets/runtime/libXylarCompat.dylib` is XylarBlox's own code
(`src/runtime/compat/xylar_compat.c`), built with clang and the Rust toolchain's
lld; it contains no third-party code.

Lucide SVG icons are vendored from a locally available lucide-static 1.60.0
package. Their ISC/MIT license is reproduced in assets/icons/LICENSE, with source
provenance and original hashes in assets/icons/SOURCE.json. Only currentColor was
replaced to provide light/dark variants. No React/npm dependency is shipped.

curl is used as an installed TLS/HTTP client. Its source is not included.
Roblox assets remain remotely hosted by Roblox and are not distributed here. The
official Roblox client is downloaded by each user from Roblox's own CDN at runtime
and is subject to Roblox's terms; it is never included in a XylarBlox package.
The XylarBlox project's own license is still for its owner to select.
