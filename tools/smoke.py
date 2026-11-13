#!/usr/bin/env python3
"""Compile separately, then render all native pages with isolated real storage."""
import os
import pathlib
import subprocess
import sys
import tempfile

root = pathlib.Path(__file__).resolve().parents[1]
binary = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else root / "target/release/xylarblox"
with tempfile.TemporaryDirectory(prefix="xylarblox-native-") as scratch:
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software",
               XYLARBLOX_DATA_DIR=str(pathlib.Path(scratch) / "data"), XYLARBLOX_SMOKE="tour")
    if len(sys.argv) > 2:
        env["XYLARBLOX_SCREENSHOT_DIR"] = str(pathlib.Path(sys.argv[2]).resolve())
    result = subprocess.run([str(binary.resolve())], env=env, capture_output=True, text=True, timeout=30)
    sys.stdout.write(result.stdout)
    sys.stderr.write(result.stderr)
    assert result.returncode == 0, f"Native tour exited {result.returncode}"
    assert "qrc:/ui" not in result.stderr, "QML warnings detected"
    assert "UI tour passed" in result.stderr
    assert (pathlib.Path(scratch) / "data/settings.json").exists(), "QML settings action did not persist"
print("Native smoke passed: every page and settings section in dark/light themes, real QML controls, isolated persistence.")
