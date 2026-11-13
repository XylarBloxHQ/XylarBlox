#!/usr/bin/env python3
"""Check resource completeness, icon provenance and static Rust action wiring."""
from pathlib import Path
import re
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[1]
manifest = ET.parse(root / "native/resources.qrc")
aliases = {entry.attrib["alias"] for entry in manifest.findall(".//file")}
rust = "\n".join(p.read_text() for p in (root / "src/core").glob("*.rs"))
actions = set(re.findall(r'"([a-zA-Z]+)"\s*(?:=>|\|)', rust))
requested = set()
for path in (root / "src/ui").rglob("*.qml"):
    text = path.read_text()
    assert "ui/" + str(path.relative_to(root / "src/ui")) in aliases, path
    assert not re.search("[⌂◎▤◉▣↗⚑▥★☆◇●→›]", text), f"Text icon in {path}"
    requested.update(re.findall(r'\b(?:app|root)\.send\(\s*"([a-zA-Z]+)"', text))
    requested.update(re.findall(r'\bview\.request\(\s*"([a-zA-Z]+)"', text))
    # Actions routed through the shared confirmation dialog.
    requested.update(re.findall(r'\baction:\s*"([a-zA-Z]+)"', text))
    icons = re.findall(r'\b(?:iconName|icon|i):\s*"([a-z0-9-]+)"', text)
    icons += re.findall(r'XIcon\s*\{[^}]*?\bname:\s*"([a-z0-9-]+)"', text)
    for icon in icons:
        assert (root / "assets/icons/dark" / (icon + ".svg")).is_file(), f"Unknown icon {icon} in {path}"
for name in requested:
    assert name in actions, f"QML action has no Rust route: {name}"
for path in (root / "assets/icons").rglob("*.svg"):
    ET.parse(path)
    assert "icons/" + str(path.relative_to(root / "assets/icons")) in aliases
assert (root / "assets/icons/LICENSE").is_file()
assert (root / "assets/icons/SOURCE.json").is_file()
print(f"UI audit passed: {len(requested)} static actions, complete resources, licensed SVG icons.")
