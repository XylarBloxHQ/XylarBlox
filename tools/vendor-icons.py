#!/usr/bin/env python3
"""Vendor lucide-static SVGs as dark, light and inverse (on-primary) variants.

Usage: tools/vendor-icons.py DIR_WITH_LUCIDE_STATIC_ICONS
Only `currentColor` is replaced; paths are copied unchanged.
"""
import hashlib
import json
from pathlib import Path
import sys

source = Path(sys.argv[1])
root = Path(__file__).resolve().parents[1] / 'assets/icons'
colors = {'dark': '#a8adb7', 'light': '#555d6b', 'inverse': '#ffffff'}
manifest = json.loads((root / 'SOURCE.json').read_text())
digests = {}
for svg in sorted(source.glob('*.svg')):
    text = svg.read_text()
    assert text.startswith('<!-- @license lucide-static v' + manifest['version']), svg
    assert 'currentColor' in text, svg
    digests[svg.stem] = hashlib.sha256(text.encode()).hexdigest()
    for variant, color in colors.items():
        out = root / variant / svg.name
        out.parent.mkdir(exist_ok=True)
        out.write_text(text.replace('currentColor', color))
manifest['sourceSha256'] = digests
(root / 'SOURCE.json').write_text(json.dumps(manifest, indent=2) + '\n')
print(f'Vendored {len(digests)} icons in {len(colors)} variants')
