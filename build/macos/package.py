"""Package a native XylarBlox executable with its GTK runtime."""
import argparse
import plistlib
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

from dependencies import bundle, minimum_macos, verify, version_tuple

FONTS_CONF = """<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <dir>/System/Library/Fonts</dir>
  <dir>/Library/Fonts</dir>
  <dir>~/Library/Fonts</dir>
  <cachedir>~/Library/Caches/XylarBlox/fontconfig</cachedir>
  <alias>
    <family>sans-serif</family>
    <prefer><family>Helvetica</family><family>Helvetica Neue</family><family>Arial</family></prefer>
  </alias>
  <alias>
    <family>monospace</family>
    <prefer><family>Menlo</family><family>Monaco</family></prefer>
  </alias>
</fontconfig>
"""


def bundle_runtime_data(contents, cellar):
    fonts = contents / "Resources/etc/fonts"
    fonts.mkdir(parents=True)
    (fonts / "fonts.conf").write_text(FONTS_CONF)
    share = next(iter(sorted(cellar.glob("gtk4/*/share"))), None)
    if share is None:
        return
    icons = share / "icons/hicolor"
    if icons.is_dir():
        shutil.copytree(icons, contents / "Resources/share/icons/hicolor", dirs_exist_ok=True)
    schemas = contents / "Resources/share/glib-2.0/schemas"
    schemas.mkdir(parents=True)
    for schema in sorted((share / "glib-2.0/schemas").glob("*.gschema.xml")):
        shutil.copy(schema, schemas)
    compile_schemas(schemas, cellar)


def compile_schemas(directory, cellar):
    tool = shutil.which("glib-compile-schemas") or next(
        iter(sorted(cellar.glob("glib/*/bin/glib-compile-schemas"))),
        None,
    )
    if tool is None:
        raise RuntimeError("glib-compile-schemas is required to bundle GSettings schemas")
    subprocess.run([tool, str(directory)], check=True)


def sign(bundle_path, contents):
    codesign = shutil.which("codesign")
    if codesign:
        for library in sorted((contents / "Frameworks").glob("*.dylib")):
            subprocess.run([codesign, "--force", "--sign", "-", str(library)], check=True)
        subprocess.run([codesign, "--force", "--sign", "-", str(bundle_path)], check=True)
        print("Ad-hoc signed the application bundle")
        return
    rcodesign = shutil.which("rcodesign") or next(
        (
            path
            for path in (
                Path(__file__).resolve().parents[2] / "target/tools/rcodesign",
                Path.home() / ".local/bin/rcodesign",
            )
            if path.is_file()
        ),
        None,
    )
    if rcodesign:
        subprocess.run([rcodesign, "sign", str(bundle_path)], check=True)
        print("Ad-hoc signed the application bundle with rcodesign")
        return
    print("No codesigning tool found; the bundle is unsigned", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("executable", type=Path)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--cellar", type=Path, required=True)
    parser.add_argument("--architecture", choices=["arm64", "x86_64"])
    args = parser.parse_args()
    with args.executable.open("rb") as binary:
        header = binary.read(8)
    if len(header) != 8 or header[:4] != b"\xcf\xfa\xed\xfe":
        parser.error("Expected a 64-bit little-endian Mach-O executable")
    cpu = struct.unpack("<I", header[4:8])[0]
    architecture = {0x0100000C: "arm64", 0x01000007: "x86_64"}.get(cpu)
    if architecture is None or (args.architecture and args.architecture != architecture):
        parser.error("The executable architecture does not match the requested package")
    if not args.cellar.is_dir():
        parser.error(f"The library cellar {args.cellar} does not exist")
    project = Path(__file__).resolve().parents[2]
    version = tomllib.loads((project / "Cargo.toml").read_text())["package"]["version"]
    args.archive.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.archive.parent) as temp:
        bundle_path = Path(temp) / "XylarBlox.app"
        contents = bundle_path / "Contents"
        macos = contents / "MacOS"
        resources = contents / "Resources"
        macos.mkdir(parents=True)
        resources.mkdir()
        executable = macos / "xylarblox"
        shutil.copy(args.executable, executable)
        shutil.copy(project / "LICENSE", resources)
        bundle(executable, contents, args.cellar)
        bundle_runtime_data(contents, args.cellar)
        binaries = verify(executable, contents, architecture)
        required = max(version_tuple(minimum_macos(path) or "0") for path in binaries)
        linked = version_tuple(minimum_macos(executable) or "0")
        if linked < required:
            raise RuntimeError(
                f"The executable targets macOS {'.'.join(map(str, linked))} but bundled "
                f"libraries require {'.'.join(map(str, required))}"
            )
        png = (project / "data/icons/hicolor/512x512/apps/org.xylarblox.XylarBlox.png").read_bytes()
        icon = struct.pack(">4sI", b"ic09", len(png) + 8) + png
        (resources / "XylarBlox.icns").write_bytes(struct.pack(">4sI", b"icns", len(icon) + 8) + icon)
        metadata = {
            "CFBundleIdentifier": "org.xylarblox.XylarBlox",
            "CFBundleName": "XylarBlox",
            "CFBundleDisplayName": "XylarBlox",
            "CFBundleExecutable": "xylarblox",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version,
            "CFBundleVersion": version,
            "CFBundleIconFile": "XylarBlox",
            "NSHighResolutionCapable": True,
            "LSMinimumSystemVersion": ".".join(map(str, required)),
            "LSArchitecturePriority": [architecture],
        }
        (contents / "Info.plist").write_bytes(plistlib.dumps(metadata))
        sign(bundle_path, contents)
        shutil.make_archive(str(args.archive.with_suffix("")), "zip", temp, "XylarBlox.app")
    print(
        f"Packaged XylarBlox {version} for {architecture}, "
        f"minimum macOS {'.'.join(map(str, required))}"
    )


if __name__ == "__main__":
    main()
