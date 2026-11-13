#!/usr/bin/env python3
"""Generate the complete embedded resource manifest from repo-owned assets."""
from pathlib import Path
from xml.sax.saxutils import escape

root = Path(__file__).resolve().parents[1]
files = []
for path in sorted((root / "src/ui").rglob("*")):
    if path.is_file() and (path.suffix == ".qml" or path.name == "qmldir"):
        files.append(("ui/" + str(path.relative_to(root / "src/ui")), "../" + str(path.relative_to(root))))
for path in sorted((root / "assets").rglob("*")):
    if path.is_file() and path.suffix in (".svg", ".png", ".jpg") and "source" not in path.relative_to(root / "assets").parts:
        alias = str(path.relative_to(root)).replace("assets/icons/", "icons/")
        files.append((alias, "../" + str(path.relative_to(root))))
text = '<RCC><qresource prefix="/">\n'
text += "".join(f'<file alias="{escape(alias)}">{escape(path)}</file>\n' for alias, path in files)
text += "</qresource></RCC>\n"
(root / "native/resources.qrc").write_text(text)
