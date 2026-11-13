#!/usr/bin/env python3
"""Linux-only launcher overhead sample, separate from any in-game benchmark."""
import json
import os
import pathlib
import platform
import subprocess
import sys
import tempfile
import time

root = pathlib.Path(__file__).resolve().parents[1]
binary = (root / "target/release/xylarblox").resolve()
output_path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None
if output_path and (output_path.suffix != ".json" or output_path.resolve() == binary):
    raise SystemExit("Usage: measure-idle.py [report.json]. The binary path is fixed; output must be a JSON file.")

def ticks(pid):
    fields = pathlib.Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return int(fields[11]) + int(fields[12])

with tempfile.TemporaryDirectory(prefix="xylarblox-idle-") as scratch:
    env = dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", XYLARBLOX_DATA_DIR=scratch, XYLARBLOX_PERF_LOG="1")
    env.pop("XYLARBLOX_SMOKE", None)
    with subprocess.Popen([str(binary)], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as app:
        try:
            time.sleep(2)
            if app.poll() is not None:
                raise RuntimeError(app.stderr.read().decode())
            start_ticks, start = ticks(app.pid), time.monotonic()
            time.sleep(5)
            elapsed = time.monotonic() - start
            cpu = 100 * (ticks(app.pid) - start_ticks) / os.sysconf("SC_CLK_TCK") / elapsed
            status = pathlib.Path(f"/proc/{app.pid}/status").read_text().splitlines()
            rss = int(next(s for s in status if s.startswith("VmRSS:")).split()[1])
            report = {
                "os": platform.system(), "architecture": platform.machine(),
                "binaryBytes": binary.stat().st_size, "residentKiB": rss,
                "cpuPercentOfOneCore": round(cpu, 3), "sampleSeconds": round(elapsed, 3),
                "settleSeconds": 2, "renderer": "Qt offscreen / software",
                "conditions": "Release build; first-run window visible; no network request, runtime or game running",
                "limits": "Single local launcher sample. Does not measure GPU desktop behavior, peak memory, startup latency or Roblox FPS."
            }
        finally:
            app.terminate()
            app.wait(timeout=5)
        stderr=app.stderr.read().decode(errors="replace")
        frames=[json.loads(line) for line in stderr.splitlines() if line.startswith('{"qtFirstFrameMs":')]
        report["qtFirstFrameMs"]=frames[0]["qtFirstFrameMs"] if frames else None
        report["startupScope"]="Qt initialization to first frame; excludes dynamic linking and Rust initialization; software renderer"
print(json.dumps(report, indent=2))
if output_path:
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(json.dumps(report, indent=2) + "\n")
