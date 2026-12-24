"""Bundle the GTK DLLs used by the desktop Player launcher from an MSYS2 prefix."""
import argparse
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("executable", type=Path)
parser.add_argument("gtk_prefix", type=Path)
parser.add_argument("archive", type=Path)
args = parser.parse_args()
args.archive.parent.mkdir(parents=True, exist_ok=True)
objdump = shutil.which("llvm-objdump") or "objdump"

with tempfile.TemporaryDirectory(dir=args.archive.parent) as temp:
    root = Path(temp) / "XylarBlox"
    binaries = root / "bin"
    binaries.mkdir(parents=True)
    queue = [Path(shutil.copy(args.executable, binaries / "XylarBlox.exe"))]
    for helper in ("gspawn-win64-helper.exe", "gspawn-win64-helper-console.exe"):
        queue.append(Path(shutil.copy(args.gtk_prefix / "bin" / helper, binaries)))
    dlls = {file.name.lower(): file for file in (args.gtk_prefix / "bin").glob("*.dll")}
    while queue:
        imports = subprocess.check_output([objdump, "-p", queue.pop()], text=True)
        for name in re.findall(r"DLL Name:\s*(\S+)", imports):
            source = dlls.get(name.lower())
            if source and not (binaries / source.name).exists():
                queue.append(Path(shutil.copy(source, binaries)))
    for directory in ("glib-2.0/schemas", "icons", "licenses"):
        shutil.copytree(args.gtk_prefix / "share" / directory, root / "share" / directory)
    subprocess.run(["glib-compile-schemas", root / "share/glib-2.0/schemas"], check=True)
    shutil.copy(Path(__file__).resolve().parents[2] / "LICENSE", root)
    shutil.make_archive(str(args.archive.with_suffix("")), "zip", temp, "XylarBlox")
