#!/usr/bin/env python3
"""Package native binaries and verify their release manifest; never publish."""
import argparse
import base64
import json
import os
from pathlib import Path
import secrets
import shutil
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
TARGETS = ("linux-x86_64", "linux-aarch64", "macos-aarch64", "macos-x86_64", "windows-x86_64")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", choices=TARGETS, required=True)
    parser.add_argument("--binaries", type=Path, default=ROOT / "parallax-kairos/target/release")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--test-key", action="store_true")
    args = parser.parse_args()
    output = args.output.resolve()
    if output.exists() and any(output.iterdir()):
        parser.error("output must be empty; refusing to overwrite an existing artifact")
    binary_dir = args.binaries.resolve()
    suffix = ".exe" if args.target.startswith("windows-") else ""
    cli, daemon, release = [binary_dir / (name + suffix) for name in ("parallax", "parallaxd", "parallax-release")]
    for file in (cli, daemon, release):
        if not file.is_file():
            parser.error(f"missing build output: {file}")
    version = tomllib.loads((ROOT / "parallax-kairos/Cargo.toml").read_text())["workspace"]["package"]["version"]
    for binary, name in ((cli, "parallax"), (daemon, "parallaxd")):
        got = subprocess.check_output([str(binary), "--version"], text=True).strip()
        if got != f"{name} {version}":
            parser.error(f"{name} version does not match the workspace")
    env = os.environ.copy()
    if args.test_key:
        env["PARALLAX_SIGNING_KEY"] = base64.b64encode(secrets.token_bytes(32)).decode()
    elif not env.get("PARALLAX_SIGNING_KEY"):
        parser.error("set PARALLAX_SIGNING_KEY or explicitly use --test-key")
    dist = output / "dist"
    target = dist / args.target
    target.mkdir(parents=True)
    for binary in (cli, daemon):
        shutil.copy2(binary, target / binary.name)
    subprocess.run([str(release), "sign", "--dist", str(dist), "--version", version], env=env, check=True)
    public_key = subprocess.check_output([str(release), "pubkey"], env=env, text=True).strip()
    command = [str(release), "verify", "--dist", str(dist), "--version", version]
    if args.test_key:
        command.extend(["--pubkey", public_key])
    # A real release must verify against keys compiled into the shipped client.
    subprocess.run(command, check=True)
    for name in ("LICENSE", "parallax-kairos/NOTICE.md", "parallax-kairos/CHANGES.md"):
        shutil.copy2(ROOT / name, output / Path(name).name)
    (output / "build.json").write_text(json.dumps({"version": version, "target": args.target,
        "test_signed": args.test_key, "public_key": public_key, "published": False,
        "os_codesigned": False, "physical_capture_validated": False}, indent=2) + "\n")
    print(f"Verified {'test-signed' if args.test_key else 'release-signed'} artifacts in {output}")


if __name__ == "__main__":
    main()
