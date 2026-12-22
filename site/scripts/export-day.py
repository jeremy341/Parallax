"""Turn one day of a real Parallax log into the aggregate the site draws (src/data/day.json).

Usage (from the repo root):
    python site/scripts/export-day.py YYYY-MM-DD LOG_DIR PARALLAX_BIN

Run it on a COPY of the log directory. The output holds no project names, session ids, clock times or text:
only seconds or minutes per bin and day totals, counted from the first counted moment.

  counted    seconds the tracker's V8 rule credits (`parallax report --rule v8 --json --spans`)
  no_record  seconds inside a stretch of more than 5 minutes with no event at all in the log
  the rest   events were logged, but the rule did not credit the time

The two views (not the tracker's rule, just what the log shows):

  agent      seconds between an `agent_start` and that session's `reply_done`, under 4 hours; a turn that
             never gets a reply is left out. Parallel sessions count once.
  you        seconds whose bit is set in a `present` line's input mask (keyboard or mouse)
  both       the exact seconds in both
"""
import json
import math
import os
import subprocess
import sys

BIN = 600
QUIET = 300
TURN_MAX = 4 * 3600
HALF = 1800  # bin size for the two-views chart
RULE = "v8"  # The published sample is a historical V8 report.


def overlap(a, b, c, d):
    return max(0.0, min(b, d) - max(a, c))


def views(events, t0, t1):
    you, agent, started = set(), set(), {}
    for e in sorted(events, key=lambda e: e["ts"]):
        if e["kind"] == "present" and e.get("input"):
            bits = int(e["input"], 16)
            you.update(int(e["ts"] - 60 + i) for i in range(60) if bits >> i & 1)
        elif e["kind"] == "agent_start":
            started[e["session"]] = e["ts"]
        elif e["kind"] == "reply_done" and e["session"] in started:
            begin = started.pop(e["session"])
            if e["ts"] - begin < TURN_MAX:
                agent.update(range(int(begin), int(e["ts"])))
    window = set(range(int(t0), int(t1)))
    you &= window
    agent &= window

    both = you & agent
    half_hours = [
        {name: round(sum(1 for s in seconds if lo <= s - int(t0) < lo + HALF) / 60, 1)
         for name, seconds in (("agent", agent), ("you", you), ("both", both))}
        for lo in range(0, math.ceil(max(0.0, t1 - t0) / HALF) * HALF, HALF)
    ]
    return {
        "binSeconds": HALF, "bins": half_hours,
        "agentSeconds": len(agent), "youSeconds": len(you), "bothSeconds": len(both),
    }


def main(date, log_dir, binary):
    env = dict(os.environ, PARALLAX_DIR=os.path.abspath(log_dir))
    out = subprocess.run([binary, "report", "--date", date, "--rule", RULE, "--json", "--spans"], env=env, check=True,
                         capture_output=True, text=True, encoding="utf-8").stdout
    spans = sorted(json.loads(out), key=lambda s: s["start"])
    if not spans:
        raise SystemExit(f"No counted spans for {date}; choose a day with counted activity.")

    events = []
    for name in os.listdir(log_dir):
        if name.startswith("events-") and name.endswith(".jsonl"):
            with open(os.path.join(log_dir, name), encoding="utf-8") as f:
                events += [json.loads(line) for line in f if line.strip()]

    t0, t1 = spans[0]["start"], max(s["end"] for s in spans)
    inside = sorted((e for e in events if t0 <= e["ts"] <= t1), key=lambda e: e["ts"])
    times = [t0] + [e["ts"] for e in inside] + [t1]
    quiet = [(a, b) for a, b in zip(times, times[1:]) if b - a > QUIET]

    bins = []
    start = t0
    while start < t1:
        end = min(start + BIN, t1)
        bins.append({
            "counted": round(sum(overlap(start, end, s["start"], s["end"]) for s in spans)),
            "no_record": round(sum(overlap(start, end, a, b) for a, b in quiet)),
        })
        start += BIN

    classes = {}
    for s in spans:
        classes[s["class"]] = classes.get(s["class"], 0.0) + s["end"] - s["start"]

    data = {
        "note": f"One day from the author's own log, rule {RULE}. Aggregates only. Made by site/scripts/export-day.py.",
        "rule": RULE,
        "binSeconds": BIN,
        "spanSeconds": round(t1 - t0),
        "countedSeconds": round(sum(classes.values())),
        "noRecordSeconds": round(sum(b - a for a, b in quiet)),
        "classes": {k: round(v) for k, v in sorted(classes.items(), key=lambda kv: -kv[1])},
        "prompts": sum(1 for e in inside if e["kind"] == "prompt"),
        "replies": sum(1 for e in inside if e["kind"] == "reply_done"),
        "bins": bins,
        "views": views(events, t0, t1),
    }
    path = os.path.join(os.path.dirname(__file__), "..", "src", "data", "day.json")
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=1)
        f.write("\n")
    v = data["views"]
    print({k: v[k] for k in ("agentSeconds", "youSeconds", "bothSeconds")},
          "half hours:", len(v["bins"]), "bins:", len(bins), "counted:", data["countedSeconds"])


if __name__ == "__main__":
    main(*sys.argv[1:4])
