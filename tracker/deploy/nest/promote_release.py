"""Promote official signed desktop releases without a GitHub-to-Nest SSH credential."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
from urllib.request import Request, urlopen

REPO = "jeremy341/Parallax"
ORIGIN = "https://parallax.dino.icu"
ROOT = Path("/srv/parallax/downloads")
PUBKEY = Path("/etc/parallax/release.pub")
TARGETS = {"linux-aarch64", "linux-x86_64", "macos-aarch64", "macos-x86_64", "windows-x86_64"}
META = {"manifest.json", "manifest.json.sig"}
# The signature the first-install scripts check. Releases made before that key exists do not have it.
OPTIONAL = {"manifest.json.p256.sig"}
MAX_ARCHIVE = 128 * 1024 * 1024
MAX_ARCHIVE_ENTRIES = 4096
MAX_BUNDLE = 256 * 1024 * 1024
NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]{0,100}")
VERSION = re.compile(r"(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})")


def version_tuple(value):
    match = VERSION.fullmatch(value)
    if not match:
        raise ValueError(f"not a stable release version: {value!r}")
    return tuple(map(int, match.groups()))


def response(url):
    return urlopen(Request(url, headers={"User-Agent": "parallax-nest-release/1", "Cache-Control": "no-cache"}), timeout=30)


def bounded_copy(src, dst, limit):
    total = 0
    digest = hashlib.sha256()
    while block := src.read(65536):
        total += len(block)
        if total > limit:
            raise ValueError("download or extracted file exceeds its limit")
        digest.update(block)
        if dst is not None:
            dst.write(block)
    return total, digest.hexdigest()


def read_small(url):
    with response(url) as src:
        body = src.read(262145)
    if len(body) > 262144:
        raise ValueError("unexpectedly large metadata")
    return json.loads(body)


def candidate(release):
    if release["draft"] or release["prerelease"]:
        raise ValueError("release is not stable")
    tag = release["tag_name"]
    if not tag.startswith("v"):
        raise ValueError("release tag is not vX.Y.Z")
    version = tag[1:]
    version_tuple(version)
    name = f"parallax-dist-{version}.tar.gz"
    url = f"https://github.com/{REPO}/releases/download/{tag}/{name}"
    matches = [
        asset for asset in release["assets"]
        if asset["name"] == name and asset["browser_download_url"] == url and asset["state"] == "uploaded"
    ]
    if len(matches) != 1:
        raise ValueError("stable release does not have exactly one complete desktop bundle")
    return version, url


def allowed(parts):
    if len(parts) == 1:
        return parts[0] in TARGETS or parts[0] in META | OPTIONAL
    return (len(parts) == 2 and parts[0] in TARGETS and NAME.fullmatch(parts[1])
            and parts[1] not in {".", ".."})


def extract(archive, dest):
    seen = set()
    total = 0
    with tarfile.open(archive, "r|gz") as tar:
        for count, member in enumerate(tar, start=1):
            if count > MAX_ARCHIVE_ENTRIES:
                raise ValueError("too many archive entries")
            name = member.name.removeprefix("./").rstrip("/")
            if name in {"", "."} and member.isdir():
                continue
            parts = name.split("/")
            if not allowed(parts) or name in seen:
                raise ValueError(f"unexpected archive path: {name!r}")
            seen.add(name)
            path = dest.joinpath(*parts)
            if member.isdir() and len(parts) == 1 and name in TARGETS:
                path.mkdir(exist_ok=True)
            elif member.isfile() and ((len(parts) == 1 and name in META | OPTIONAL) or len(parts) == 2):
                total += member.size
                if total > MAX_BUNDLE:
                    raise ValueError("unpacked release exceeds its limit")
                path.parent.mkdir(exist_ok=True)
                with tar.extractfile(member) as src, path.open("xb") as dst:
                    if bounded_copy(src, dst, member.size)[0] != member.size:
                        raise ValueError("truncated release member")
            else:
                raise ValueError(f"unexpected archive member type: {name!r}")


def validate(dist, work, version, pubkey):
    manifest = dist / "manifest.json"
    sidecar = dist / "manifest.json.sig"
    if not 0 < manifest.stat().st_size <= 262144 or not 0 < sidecar.stat().st_size <= 1024:
        raise ValueError("invalid signature or manifest size")
    for extra in (dist / name for name in OPTIONAL):
        if extra.exists() and not 0 < extra.stat().st_size <= 1024:
            raise ValueError("invalid signature size")
    key = base64.b64decode(pubkey.read_bytes().strip(), validate=True)
    sig = base64.b64decode(sidecar.read_bytes().strip(), validate=True)
    if len(key) != 32 or len(sig) != 64:
        raise ValueError("not an Ed25519 key or signature")
    keyfile, sigfile = work / "public.der", work / "manifest.sig"
    keyfile.write_bytes(bytes.fromhex("302a300506032b6570032100") + key)
    sigfile.write_bytes(sig)
    subprocess.run(
        ["/usr/bin/openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", str(keyfile),
         "-rawin", "-in", str(manifest), "-sigfile", str(sigfile)],
        check=True, stdout=subprocess.DEVNULL, timeout=15,
    )
    document = json.loads(manifest.read_bytes())
    targets = document["targets"]
    if (document["version"] != version or document.get("expires_at") is not None
            or set(targets) != TARGETS or {p.name for p in dist.iterdir()} - OPTIONAL != TARGETS | META):
        raise ValueError("wrong release version, expiry, or incomplete platform coverage")
    for target, info in targets.items():
        folder = dist / target
        files = info["files"]
        suffix = ".exe" if target.startswith("windows-") else ""
        if (not {f"parallax{suffix}", f"parallaxd{suffix}"} <= set(files)
                or {p.name for p in folder.iterdir()} != set(files) | {"SHA256SUMS"}):
            raise ValueError(f"missing or extra files in {target}")
        for name, spec in files.items():
            size, sha = spec["size"], spec["sha256"]
            if not NAME.fullmatch(name) or not 0 < size <= MAX_BUNDLE or not re.fullmatch(r"[a-f0-9]{64}", sha):
                raise ValueError("invalid signed file metadata")
            with (folder / name).open("rb") as src:
                actual = bounded_copy(src, None, size)
            if actual != (size, sha):
                raise ValueError(f"signed checksum mismatch: {target}/{name}")
        sums = "".join(f"{files[name]['sha256']}  {name}\n" for name in sorted(files))
        if (folder / "SHA256SUMS").read_bytes() != sums.encode("ascii"):
            raise ValueError(f"checksum list mismatch: {target}")
    return targets


def write_pointer(root, version):
    fd, filename = tempfile.mkstemp(prefix=".latest-", dir=root)
    path = Path(filename)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write((version + "\n").encode("ascii"))
            os.fchmod(stream.fileno(), 0o644)
            stream.flush()
            os.fsync(stream.fileno())
        path.replace(root / "LATEST")
    finally:
        path.unlink(missing_ok=True)


def verify_windows(version, targets):
    target = "windows-x86_64"
    for name in ("parallax.exe", "parallaxd.exe"):
        spec = targets[target]["files"][name]
        with response(f"{ORIGIN}/download/{version}/{target}/{name}") as src:
            actual = bounded_copy(src, None, spec["size"])
        if actual != (spec["size"], spec["sha256"]):
            raise ValueError(f"public Windows download differs from the signed bundle: {name}")


def promote(version, url, root=ROOT, pubkey=PUBKEY):
    if (root / "latest").is_symlink() or (root / "LATEST").is_symlink():
        raise ValueError("operator must migrate the release pointer to a regular LATEST file")
    previous = (root / "LATEST").read_text().strip()
    if version_tuple(version) <= version_tuple(previous):
        print(f"Keeping current desktop release {previous}")
        return
    with tempfile.TemporaryDirectory(prefix=".desktop-stage-", dir=root) as tmp:
        work = Path(tmp)
        stage = work / "bundle"
        stage.mkdir(mode=0o755)
        archive = work / "release.tar.gz"
        with response(url) as src, archive.open("xb") as dst:
            bounded_copy(src, dst, MAX_ARCHIVE)
        extract(archive, stage)
        targets = validate(stage, work, version, pubkey)
        final = root / version
        if final.exists() or final.is_symlink():
            if final.is_symlink() or validate(final, work, version, pubkey) != targets:
                raise ValueError("existing immutable release differs; not overwriting it")
        else:
            for path in stage.rglob("*"):
                path.chmod(0o755 if path.is_dir() else 0o644)
            stage.chmod(0o755)
            stage.rename(final)
        verify_windows(version, targets)
        write_pointer(root, version)
        try:
            status = read_small(f"{ORIGIN}/api/install-status")
            if status["version"] != version or not all(status.get(os) for os in ("windows", "linux", "macos")):
                raise ValueError("public install status did not recognize the promoted bundle")
        except Exception:
            write_pointer(root, previous)
            raise
    print(f"Promoted verified desktop release {version}; previous release {previous} retained")


if __name__ == "__main__":
    release = read_small(f"https://api.github.com/repos/{REPO}/releases/latest")
    promote(*candidate(release))
