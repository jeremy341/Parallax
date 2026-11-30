#!/usr/bin/env python3
"""Build clean Chrome and Firefox extension archives at the tracker release version."""
import argparse
import json
import re
import shutil
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TRACKER = ROOT.parent
VERSION_PATTERN = re.compile(r"^\d+\.\d+\.\d+$")


def release_version():
    cargo = (TRACKER / "Cargo.toml").read_text(encoding="utf-8")
    workspace = re.search(r"(?ms)^\[workspace\.package\]\s*(.*?)(?=^\[|\Z)", cargo)
    version_line = re.search(r'^version\s*=\s*"([^"]+)"\s*$', workspace.group(1), re.MULTILINE) if workspace else None
    if not version_line:
        raise ValueError("tracker/Cargo.toml has no [workspace.package] version")
    version = version_line.group(1)
    if not VERSION_PATTERN.fullmatch(version):
        raise ValueError(f"workspace version {version!r} is not a stable three-part browser-extension version")
    return version


def merge(base, extra):
    for key, value in extra.items():
        if isinstance(value, dict) and isinstance(base.get(key), dict):
            merge(base[key], value)
        else:
            base[key] = value
    return base


def referenced(manifest):
    files = set(manifest.get("icons", {}).values())
    files.add(manifest["action"]["default_popup"])
    files.update(manifest["action"]["default_icon"].values())
    background = manifest["background"]
    files.update(background.get("scripts", []))
    if "service_worker" in background:
        files.add(background["service_worker"])
    return files


def package(target, output_root, version):
    out = output_root / target
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(ROOT / "src", out)

    manifest = merge(
        json.loads((ROOT / "manifest.json").read_text(encoding="utf-8")),
        json.loads((ROOT / f"manifest.{target}.json").read_text(encoding="utf-8")),
    )
    manifest["version"] = version
    if target == "chrome" and (manifest.get("manifest_version") != 3 or not manifest.get("minimum_chrome_version")):
        raise ValueError("Chrome package must be Manifest V3 and declare minimum_chrome_version")
    if target == "firefox" and not manifest.get("browser_specific_settings", {}).get("gecko", {}).get("strict_min_version"):
        raise ValueError("Firefox package must declare a Gecko strict_min_version")

    missing = sorted(file for file in referenced(manifest) if not (out / file).is_file())
    if missing:
        raise ValueError(f"{target}: manifest references missing files: {', '.join(missing)}")
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    (out / "version.js").write_text(f"export const EXTENSION_VERSION = '{version}';\n", encoding="utf-8")

    for previous in output_root.glob(f"parallax-{target}-*.zip"):
        previous.unlink()
    archive = output_root / f"parallax-{target}-{version}.zip"
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
        for path in sorted(out.rglob("*")):
            if path.is_file():
                info = zipfile.ZipInfo(path.relative_to(out).as_posix(), date_time=(2026, 1, 1, 0, 0, 0))
                info.compress_type = zipfile.ZIP_DEFLATED
                info.external_attr = 0o644 << 16
                bundle.writestr(info, path.read_bytes())
    return archive


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("target", choices=("chrome", "firefox"))
    parser.add_argument("--output-dir", type=Path, default=ROOT / "dist", help="directory for target folders and archives")
    args = parser.parse_args()
    try:
        version = release_version()
        args.output_dir.mkdir(parents=True, exist_ok=True)
        archive = package(args.target, args.output_dir, version)
    except (OSError, KeyError, ValueError) as error:
        sys.exit(str(error))
    print(archive)


if __name__ == "__main__":
    main()
