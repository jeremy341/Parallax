#!/usr/bin/env python3
"""Bounded, ordered, synthetic HTTP workload runner. Python standard library only."""
import argparse
import concurrent.futures
import hashlib
import ipaddress
import json
import math
import os
from pathlib import Path
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime, timezone


def percentile(values, fraction):
    if not values:
        return None
    ordered = sorted(values)
    return ordered[max(0, math.ceil(len(ordered) * fraction) - 1)]


def base_origin(value, allow_remote=False):
    parsed = urllib.parse.urlsplit(value)
    if parsed.scheme not in ("http", "https") or not parsed.hostname or parsed.username or parsed.password:
        raise ValueError("base URL must be an http(s) origin without credentials")
    if parsed.path not in ("", "/") or parsed.query or parsed.fragment:
        raise ValueError("base URL must not contain a path, query or fragment")
    try:
        local = ipaddress.ip_address(parsed.hostname).is_loopback
    except ValueError:
        local = parsed.hostname == "localhost"
    if not local and not allow_remote:
        raise ValueError("remote targets require --allow-remote and authorization for the test environment")
    return value.rstrip("/")


def prepare_workload(path, max_requests=10000):
    path = Path(path).resolve()
    raw = path.read_bytes()
    spec = json.loads(raw)
    if spec.get("schema_version") != 1 or not isinstance(spec.get("sessions"), list) or not spec["sessions"]:
        raise ValueError("workload needs schema_version=1 and a nonempty sessions array")
    sessions, count, ids = [], 0, set()
    for session in spec["sessions"]:
        sid = session["id"]
        if not isinstance(sid, str) or not sid or sid in ids:
            raise ValueError("session IDs must be unique nonempty strings")
        ids.add(sid)
        prepared = []
        for item in session.get("requests", []):
            route = item["path"]
            if not isinstance(route, str) or not route.startswith("/") or route.startswith("//") or "#" in route:
                raise ValueError("request paths must be relative to the selected origin")
            method = item.get("method", "GET").upper()
            if method not in ("GET", "POST"):
                raise ValueError("only GET/POST are supported by this workload runner")
            repeat = item.get("repeat", 1)
            if isinstance(repeat, bool) or not isinstance(repeat, int) or repeat < 1:
                raise ValueError("repeat must be a positive integer")
            count += repeat
            if count > max_requests:
                raise ValueError("workload exceeds --max-requests")
            interval = item.get("interval_ms", 0)
            if not isinstance(interval, (int, float)) or not math.isfinite(interval) or interval < 0 or interval > 60000:
                raise ValueError("interval_ms must be between 0 and 60000")
            headers = {"User-Agent": "parallax-load/1 (synthetic)", "Accept": "application/json"}
            for name, value in item.get("headers", {}).items():
                if isinstance(value, dict):
                    value = value.get("prefix", "") + os.environ[value["env"]]
                if not isinstance(value, str) or "\n" in value or "\r" in value:
                    raise ValueError("headers must be strings without newlines")
                headers[name] = value
            body = None
            if "body_file" in item:
                body_path = (path.parent / item["body_file"]).resolve()
                if not body_path.is_relative_to(path.parent):
                    raise ValueError("body files must stay inside the workload directory")
                body = body_path.read_bytes()
                if len(body) > 8 * 1024 * 1024:
                    raise ValueError("body exceeds the upload limit")
                json.loads(body)  # Validate without reserializing sealed events.
                headers.setdefault("Content-Type", "application/json")
            expected = item.get("expected_status", [200])
            if not isinstance(expected, list) or not expected or any(not isinstance(s, int) or s < 100 or s > 599 for s in expected):
                raise ValueError("expected_status must contain HTTP status codes")
            prepared.append({"name": item.get("name", method), "path": route, "method": method,
                             "headers": headers, "body": body, "repeat": repeat,
                             "interval": interval / 1000, "expected": expected})
        if not prepared:
            raise ValueError("each session needs requests")
        sessions.append((sid, prepared))
    return sessions, hashlib.sha256(raw).hexdigest(), count


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def run(origin, sessions, *, concurrency=4, rate=10.0, timeout=10.0):
    lock, next_slot = threading.Lock(), [time.monotonic()]
    started = time.monotonic()

    def one_session(session):
        sid, requests = session
        # No environment proxy: loopback credentials cannot escape via proxy settings.
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
        results = []
        for item in requests:
            for iteration in range(item["repeat"]):
                with lock:
                    due = max(next_slot[0], time.monotonic())
                    next_slot[0] = due + 1 / rate
                time.sleep(max(0, due - time.monotonic()))
                start = time.monotonic()
                status, size, accepted = 0, 0, None
                error = None
                try:
                    request = urllib.request.Request(origin + item["path"], data=item["body"], headers=item["headers"], method=item["method"])
                    with opener.open(request, timeout=timeout) as response:
                        status = response.status
                        data = response.read(16 * 1024 * 1024 + 1)
                        size = len(data)
                        if size > 16 * 1024 * 1024:
                            error = "response_limit"
                        else:
                            try:
                                value = json.loads(data)
                                if isinstance(value, dict) and isinstance(value.get("accepted"), int):
                                    accepted = value["accepted"]
                            except (json.JSONDecodeError, UnicodeDecodeError):
                                pass
                except urllib.error.HTTPError as exc:
                    status = exc.code
                    exc.close()
                except (urllib.error.URLError, TimeoutError, OSError):
                    error = "transport_error"  # Do not log URLs, bodies or tokens.
                ok = status in item["expected"] and error is None
                results.append({"session": sid, "name": item["name"], "iteration": iteration,
                                "status": status, "ok": ok, "latency_ms": (time.monotonic() - start) * 1000,
                                "response_bytes": size, "request_bytes": len(item["body"] or b""),
                                "accepted_events": accepted, "error": error})
                if not ok:
                    # A failed earlier upload must not cause a chain of invalid later batches.
                    return results, len(requests), False
                if item["interval"]:
                    time.sleep(item["interval"])
        return results, len(requests), True

    results, completed = [], 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=concurrency) as pool:
        for records, _, success in pool.map(one_session, sessions):
            results.extend(records)
            completed += int(success)
    duration = time.monotonic() - started
    by_name = {}
    for row in results:
        by_name.setdefault(row["name"], []).append(row)
    groups = {}
    for name, rows in by_name.items():
        latencies = [x["latency_ms"] for x in rows]
        groups[name] = {"requests": len(rows), "errors": sum(not x["ok"] for x in rows),
                        "p50_ms": percentile(latencies, .5), "p95_ms": percentile(latencies, .95),
                        "p99_ms": percentile(latencies, .99)}
    return {"duration_s": duration, "requests": len(results), "completed_sessions": completed,
            "total_sessions": len(sessions), "errors": sum(not x["ok"] for x in results),
            "actual_requests_per_second": len(results) / duration if duration else 0,
            "accepted_events": sum(x["accepted_events"] or 0 for x in results),
            "request_bytes": sum(x["request_bytes"] for x in results),
            "response_bytes": sum(x["response_bytes"] for x in results), "by_name": groups}, results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", required=True)
    parser.add_argument("--workload", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--allow-remote", action="store_true")
    parser.add_argument("--concurrency", type=int, default=4)
    parser.add_argument("--rate", type=float, default=10)
    parser.add_argument("--timeout", type=float, default=10)
    parser.add_argument("--max-requests", type=int, default=10000)
    args = parser.parse_args()
    if not 1 <= args.concurrency <= 512 or not math.isfinite(args.rate) or args.rate <= 0 or args.timeout <= 0 or not math.isfinite(args.timeout):
        parser.error("use concurrency 1..512 and finite positive rate/timeout")
    try:
        origin = base_origin(args.base_url, args.allow_remote)
        sessions, digest, expected = prepare_workload(args.workload, args.max_requests)
    except (ValueError, OSError, KeyError) as exc:
        parser.error(str(exc))
    report, rows = run(origin, sessions, concurrency=args.concurrency, rate=args.rate, timeout=args.timeout)
    report.update({"schema_version": 1, "measurement": "synthetic HTTP workload, not production capacity certification",
                   "recorded_at": datetime.now(timezone.utc).isoformat(), "workload_sha256": digest,
                   "scheduled_requests": expected, "concurrency": args.concurrency, "target_rate": args.rate})
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    args.output.with_suffix(".requests.jsonl").write_text("".join(json.dumps(x) + "\n" for x in rows))
    print(json.dumps(report, indent=2))
    return 0 if not report["errors"] and report["completed_sessions"] == len(sessions) else 1


if __name__ == "__main__":
    raise SystemExit(main())
