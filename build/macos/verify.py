"""Verify that a packaged XylarBlox.app is self-contained for one architecture."""
import plistlib
import sys
from pathlib import Path

from dependencies import architectures, minimum_macos, verify, version_tuple


def main():
    if len(sys.argv) != 2:
        raise SystemExit("Usage: verify.py /path/to/XylarBlox.app")
    app = Path(sys.argv[1])
    contents = app / "Contents"
    executable = contents / "MacOS/xylarblox"
    if not executable.is_file():
        raise SystemExit(f"{executable} is missing")
    architecture = architectures(executable)
    if len(architecture) != 1:
        raise SystemExit(f"{executable} is not single-architecture: {architecture}")
    architecture = architecture.pop()
    binaries = verify(executable, contents, architecture)
    required = ".".join(map(str, max(version_tuple(minimum_macos(path) or "0") for path in binaries)))
    metadata = plistlib.loads((contents / "Info.plist").read_bytes())
    declared = metadata.get("LSMinimumSystemVersion")
    if declared != required:
        raise SystemExit(f"LSMinimumSystemVersion {declared} does not match {required}")
    fonts = contents / "Resources/etc/fonts/fonts.conf"
    if not fonts.is_file():
        raise SystemExit(f"{fonts} is missing")
    schemas = contents / "Resources/share/glib-2.0/schemas/gschemas.compiled"
    if not schemas.is_file():
        raise SystemExit(f"{schemas} is missing")
    icons = contents / "Resources/share/icons/hicolor"
    if not icons.is_dir():
        raise SystemExit(f"{icons} is missing")
    print(
        f"Verified {len(binaries)} Mach-O files, architecture {architecture}, "
        f"minimum macOS {required}, {len(list((contents / 'Frameworks').glob('*.dylib')))} libraries"
    )


if __name__ == "__main__":
    main()
