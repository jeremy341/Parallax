#!/usr/bin/env python3
"""Sample an existing process without starting capture or collecting its content."""
import argparse
from datetime import datetime, timezone
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import time


def cpu_seconds(value):
    days, clock = value.split("-", 1) if "-" in value else ("0", value)
    parts = [float(x) for x in clock.split(":")]
    result = 0.0
    for part in parts:
        result = result * 60 + part
    return int(days) * 86400 + result


def sample(pid):
    system = platform.system()
    if system == "Linux":
        base = Path("/proc") / str(pid)
        # Process names may contain spaces or parentheses; split after the final closing parenthesis.
        fields = (base / "stat").read_text().rsplit(")", 1)[1].split()
        ticks = os.sysconf("SC_CLK_TCK")
        rss = int(fields[21]) * os.sysconf("SC_PAGE_SIZE")
        return {"cpu_seconds": (int(fields[11]) + int(fields[12])) / ticks, "rss_bytes": rss}
    if system == "Darwin":
        line = subprocess.check_output(["ps", "-p", str(pid), "-o", "time=,rss="], text=True).strip().split()
        return {"cpu_seconds": cpu_seconds(line[0]), "rss_bytes": int(line[1]) * 1024}
    if system == "Windows":
        # PID is parsed as an integer, never arbitrary PowerShell.
        command = f"$p=Get-Process -Id {pid} -ErrorAction Stop; @{{cpu_seconds=$p.CPU; rss_bytes=$p.WorkingSet64}} | ConvertTo-Json -Compress"
        return json.loads(subprocess.check_output(["powershell", "-NoProfile", "-NonInteractive", "-Command", command], text=True))
    raise ValueError("supported platforms: Linux, macOS, Windows")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pid", type=int, required=True)
    parser.add_argument("--seconds", type=float, default=60)
    parser.add_argument("--interval", type=float, default=2)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--scenario", default="unspecified")
    args = parser.parse_args()
    if args.pid < 1 or not all(math.isfinite(v) and v > 0 for v in (args.seconds, args.interval)):
        parser.error("PID, duration and interval must be positive and finite")
    rows = []
    began = time.monotonic()
    while True:
        at = time.monotonic()
        row = sample(args.pid)
        row["elapsed_s"] = at - began
        rows.append(row)
        left = args.seconds - (time.monotonic() - began)
        if left <= 0:
            break
        time.sleep(min(args.interval, left))
    elapsed = rows[-1]["elapsed_s"] - rows[0]["elapsed_s"]
    report = {"schema_version": 1, "recorded_at": datetime.now(timezone.utc).isoformat(), "os": platform.platform(),
              "scenario": args.scenario, "duration_s": elapsed, "samples": rows,
              "cpu_percent_one_core": max(0, rows[-1]["cpu_seconds"] - rows[0]["cpu_seconds"]) / elapsed * 100 if elapsed else None,
              "peak_rss_bytes": max(x["rss_bytes"] for x in rows), "battery_measured": False,
              "disk_io_measured": False, "capture_accuracy_validated": False}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({k: v for k, v in report.items() if k != "samples"}, indent=2))


if __name__ == "__main__":
    main()
