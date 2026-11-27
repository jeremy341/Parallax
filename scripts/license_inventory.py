#!/usr/bin/env python3
"""Inventory declared dependency licenses from locked Cargo and npm metadata."""
import argparse
import json
from pathlib import Path
import subprocess


ROOT = Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--format-version", "1"], cwd=ROOT / "parallax-kairos", text=True))
    rust = [{"name": p["name"], "version": p["version"], "license": p.get("license"),
             "license_file": p.get("license_file"), "source": p.get("source")} for p in metadata["packages"]]
    lock = json.loads((ROOT / "site/package-lock.json").read_text())
    npm = [{"path": path, "version": value.get("version"), "license": value.get("license")}
           for path, value in lock.get("packages", {}).items() if path]
    missing = [f"cargo:{p['name']}@{p['version']}" for p in rust if not p["license"]]
    missing += ["npm:" + p["path"] for p in npm if not p["license"]]
    report = {"schema_version": 1, "cargo": rust, "npm": npm, "manual_review_required": missing,
              "vendored_notices": ["parallax-kairos/NOTICE.md", "site/src/components/charts/patterns/LICENSE-visx-pattern"],
              "compliance_certified": False}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    print(f"Inventoried {len(rust)} Rust and {len(npm)} npm package entries; {len(missing)} missing license declarations need review.")


if __name__ == "__main__":
    main()
