#!/usr/bin/env python3
"""Pull the successful workflow artifact for the current Parallax main commit."""
import hashlib
import io
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path, PurePosixPath
from urllib.error import HTTPError, URLError
from urllib.parse import urlencode, urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

REPO = "jeremy341/Parallax"
BASE = f"https://api.github.com/repos/{REPO}"
WORKFLOW = "nest-build.yml"
TOKEN_FILE = Path("/etc/parallax/github-actions.token")
ROOT = Path("/srv/parallax")
LAUNCHER = ROOT / "parallax-server"
VERSIONS = ROOT / "deploy"
UNIT = "parallax.service"
LOCAL = "http://127.0.0.1:18787"
MAX_ZIP = 96 * 1024 * 1024
MAX_UNPACKED = 192 * 1024 * 1024
REQUIRED = ("site/index.html", "site/docs/index.html", "site/app/index.html")
HEX40 = re.compile(r"[0-9a-f]{40}")
DIGEST = re.compile(r"sha256:[0-9a-f]{64}")
ALLOWED_ARTIFACT_HOSTS = (
    ".actions.githubusercontent.com",
    ".blob.core.windows.net",
    "objects.githubusercontent.com",
)


class DeployError(Exception):
    pass


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def fetch(req, max_bytes, *, redirect=False):
    try:
        with build_opener(NoRedirect()).open(req, timeout=20) as response:
            if redirect:
                raise DeployError("GitHub artifact endpoint did not redirect")
            data = response.read(max_bytes + 1)
            if len(data) > max_bytes:
                raise DeployError("GitHub response exceeded the configured size limit")
            return data
    except HTTPError as error:
        if redirect and error.code == 302:
            location = error.headers.get("Location", "")
            error.close()
            return location
        raise DeployError(f"GitHub download or metadata returned HTTP {error.code}") from None
    except (URLError, OSError, ValueError):
        # Do not print signed storage URLs or authorization headers.
        raise DeployError("GitHub connection or download failed") from None


def api(path, token, *, redirect=False):
    req = Request(BASE + path, headers={
        "Accept": "application/vnd.github+json",
        "Authorization": f"Bearer {token}",
        "X-GitHub-Api-Version": "2022-11-28",
        "User-Agent": "Parallax-Nest-Deploy",
    })
    result = fetch(req, 2 * 1024 * 1024, redirect=redirect)
    return result if redirect else json.loads(result)


def read_token():
    info = TOKEN_FILE.lstat()
    if not stat.S_ISREG(info.st_mode) or info.st_uid != 0 or stat.S_IMODE(info.st_mode) != 0o600:
        raise DeployError("Expected a root-owned 0600 GitHub credential file")
    token = TOKEN_FILE.read_text(encoding="ascii").strip()
    if not 1 <= len(token) <= 256 or not re.fullmatch(r"[A-Za-z0-9_.-]+", token):
        raise DeployError("GitHub credential file is empty or malformed")
    return token


def main_head(token):
    head = api("/git/ref/heads/main", token).get("object", {}).get("sha", "")
    if not isinstance(head, str) or not HEX40.fullmatch(head):
        raise DeployError("GitHub did not return a valid main commit")
    return head


def select_artifact(token, head):
    query = urlencode({"branch": "main", "head_sha": head, "status": "success", "per_page": 10})
    runs = api(f"/actions/workflows/{WORKFLOW}/runs?{query}", token).get("workflow_runs", [])
    for run in runs:
        if (
            run.get("head_sha") != head or run.get("head_branch") != "main"
            or run.get("conclusion") != "success"
            or run.get("event") not in ("push", "workflow_dispatch")
            or run.get("head_repository", {}).get("full_name", "").casefold() != REPO.casefold()
            or type(run.get("id")) is not int
        ):
            continue
        name = f"parallax-nest-{head}"
        result = api(f"/actions/runs/{run['id']}/artifacts?" + urlencode({"name": name}), token)
        matches = [a for a in result.get("artifacts", []) if a.get("name") == name and a.get("expired") is False]
        if not matches:
            continue
        if len(matches) != 1:
            raise DeployError("Expected exactly one artifact for the selected build")
        item = matches[0]
        if (
            type(item.get("id")) is not int
            or not isinstance(item.get("digest"), str)
            or not DIGEST.fullmatch(item["digest"])
        ):
            raise DeployError("Artifact lacks an ID or a SHA-256 digest from GitHub")
        return item
    return None


def _allowed_artifact_host(hostname):
    host = hostname.lower().rstrip(".")
    for allowed in ALLOWED_ARTIFACT_HOSTS:
        if allowed.startswith("."):
            if host == allowed[1:] or host.endswith(allowed):
                return True
        elif host == allowed:
            return True
    return False


def download(item, token):
    location = api(f"/actions/artifacts/{item['id']}/zip", token, redirect=True)
    url = urlsplit(location)
    if url.scheme != "https" or not url.hostname or url.username or url.password:
        raise DeployError("GitHub provided an invalid artifact storage URL")
    if not _allowed_artifact_host(url.hostname):
        raise DeployError("GitHub provided an artifact storage host outside the allowlist")
    # The storage request intentionally does NOT carry the GitHub bearer token.
    data = fetch(Request(location, headers={"User-Agent": "Parallax-Nest-Deploy"}), MAX_ZIP)
    if "sha256:" + hashlib.sha256(data).hexdigest() != item["digest"]:
        raise DeployError("Artifact digest mismatch")
    return data


def unpack(data, dest, head):
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        entries = archive.infolist()
        if len(entries) > 4096 or sum(i.file_size for i in entries) > MAX_UNPACKED:
            raise DeployError("Artifact unpacked size exceeds its configured limits")
        seen = set()
        for info in entries:
            name = PurePosixPath(info.filename)
            parts = info.filename.rstrip("/").split("/")
            mode = (info.external_attr >> 16) & 0xF000
            if (
                not parts or any(p in ("", ".", "..") for p in parts)
                or "\\" in info.filename or mode not in (0, stat.S_IFREG, stat.S_IFDIR)
                or (parts[0] != "site" and info.filename not in ("parallax-server", "commit"))
                or name in seen
            ):
                raise DeployError("Artifact contains an unexpected, unsafe, or duplicate path")
            seen.add(name)
            output = dest.joinpath(*parts)
            if info.is_dir():
                output.mkdir(parents=True, exist_ok=True)
                continue
            output.parent.mkdir(parents=True, exist_ok=True)
            with archive.open(info) as source, output.open("xb") as target:
                shutil.copyfileobj(source, target)
            output.chmod(0o755 if info.filename == "parallax-server" else 0o644)
        if not (dest / "commit").is_file() or (dest / "commit").read_bytes() != (head + "\n").encode("ascii"):
            raise DeployError("Artifact commit marker does not match current main")
        if not all((dest / x).is_file() and (dest / x).stat().st_size for x in REQUIRED):
            raise DeployError("Artifact is missing a required Astro page")
        binary = dest / "parallax-server"
        if not binary.is_file():
            raise DeployError("Artifact is missing the server")
        with binary.open("rb") as handle:
            header = handle.read(20)
        if header[:6] != b"\x7fELF\x02\x01" or header[18:20] != b"\x3e\x00":
            raise DeployError("Artifact server is not an x86-64 Linux executable")


def service(*args):
    return subprocess.run(
        ["/usr/bin/systemctl", *args, UNIT], check=False, timeout=35,
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    ).returncode == 0


def healthy(paths):
    for _ in range(12):
        if service("is-active", "--quiet"):
            for path in paths:
                check = subprocess.run(
                    ["/usr/bin/curl", "--silent", "--show-error", "--fail", "--max-time", "3",
                     "--output", "/dev/null", "--write-out", "%{http_code}", LOCAL + path],
                    check=False, capture_output=True, timeout=4,
                )
                if check.returncode or check.stdout not in (b"200", b"204"):
                    break
            else:
                return True
        time.sleep(2)
    return False


def release_pins():
    """Find mounted subtrees and executable paths visible to this process."""
    pins = set()
    for line in Path("/proc/self/mountinfo").read_text(encoding="utf-8").splitlines():
        # mountinfo encodes spaces and backslashes as octal sequences.
        mount = re.sub(r"\\([0-7]{3})", lambda token: chr(int(token[1], 8)), line.split()[4])
        pins.add(Path(mount))
    for process in Path("/proc").iterdir():
        if process.name.isdecimal():
            try:
                pins.add(Path(os.readlink(process / "exe").removesuffix(" (deleted)")))
            except (FileNotFoundError, ProcessLookupError, PermissionError):
                # The process may vanish or not expose its exe in an unprivileged container.
                continue
    return pins


def managed_bundle(path, owner):
    if path.parent != VERSIONS or not HEX40.fullmatch(path.name):
        return False
    try:
        info = path.lstat()
        if not stat.S_ISDIR(info.st_mode) or info.st_uid != owner or info.st_mode & 0o022:
            return False
        for name in ("commit", "parallax-server"):
            item = (path / name).lstat()
            if not stat.S_ISREG(item.st_mode) or item.st_uid != owner or item.st_mode & 0o022:
                return False
        marker = path / "commit"
        return marker.stat().st_size == 41 and marker.read_bytes() == (path.name + "\n").encode("ascii")
    except FileNotFoundError:
        return False


def replaceable(candidate):
    """A retained bundle may give way to a rebuild only if it is ours and nothing is using it."""
    return (
        managed_bundle(candidate, VERSIONS.stat().st_uid)
        and candidate.stat().st_dev == VERSIONS.stat().st_dev
        and not LAUNCHER.resolve().is_relative_to(candidate)
        and not any(pin.is_relative_to(candidate) for pin in release_pins())
    )


def prune_releases(candidate, previous_binary):
    # The systemd unit holds the same host lock for promotion and retention.
    current_binary = candidate / "parallax-server"
    if (VERSIONS.resolve(strict=True) != VERSIONS or not shutil.rmtree.avoids_symlink_attacks
            or LAUNCHER.resolve(strict=True) != current_binary
            or previous_binary.name != "parallax-server"):
        return
    owner = VERSIONS.stat().st_uid
    keep = {candidate, previous_binary.parent}
    if len(keep) != 2 or not all(managed_bundle(path, owner) for path in keep):
        # A legacy/manual launcher or an unexpected rollback target needs no cleanup.
        return
    pins = release_pins()
    for entry in sorted(VERSIONS.iterdir()):
        if entry in keep or not managed_bundle(entry, owner):
            continue
        if entry.stat().st_dev != VERSIONS.stat().st_dev or any(
            pin.is_relative_to(entry) for pin in pins
        ):
            continue
        if LAUNCHER.resolve(strict=True) != current_binary:
            return
        shutil.rmtree(entry)
        print(f"Pruned inactive Parallax Nest bundle {entry.name}")


def promote(staging, candidate):
    try:
        previous_binary = LAUNCHER.resolve(strict=True)
    except (OSError, RuntimeError):
        previous_binary = None
    backup = staging / "previous"
    switch = staging / "next"
    # Preserve the previous launch entry (a legacy file or relative symlink)
    # without reading or changing its target.
    if LAUNCHER.is_symlink():
        backup.symlink_to(os.readlink(LAUNCHER))
    elif LAUNCHER.is_file():
        os.link(LAUNCHER, backup)
    else:
        raise DeployError("Current Parallax launcher is missing")
    switch.symlink_to(candidate / "parallax-server")
    os.replace(switch, LAUNCHER)
    try:
        if not service("restart") or not healthy(("/healthz", "/", "/docs/", "/app/")):
            raise DeployError("New release failed local health checks")
    except BaseException:
        os.replace(backup, LAUNCHER)
        if not service("restart") or not healthy(("/healthz",)):
            raise DeployError("Launch entry restored, but the prior service did not become healthy") from None
        raise DeployError("New release failed; previous launcher restored and checked") from None
    try:
        if previous_binary is not None:
            prune_releases(candidate, previous_binary)
    except (OSError, RuntimeError) as error:
        # The verified app is already live; retention failure must not roll it back.
        print(f"Parallax Nest retention stopped: {type(error).__name__}", file=sys.stderr)


def file_hash(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").digest()


def deploy():
    if os.geteuid() != 0 or os.uname().machine != "x86_64":
        raise DeployError("Expected root on the x86-64 Parallax Nest container")
    if not service("is-active", "--quiet"):
        print("Parallax is inactive; finish first-time OAuth and bring it up manually before enabling automatic deploys.")
        return
    token = read_token()
    head = main_head(token)
    candidate = VERSIONS / head
    if LAUNCHER.resolve() == candidate / "parallax-server":
        print(f"Already deployed {head}")
        return
    item = select_artifact(token, head)
    if item is None:
        print(f"No successful Nest artifact yet for main {head}")
        return
    if not healthy(("/healthz",)):
        raise DeployError("Current Parallax service failed its health check; no deployment attempted")
    VERSIONS.mkdir(mode=0o755, exist_ok=True)
    version_dir = VERSIONS.lstat()
    if not stat.S_ISDIR(version_dir.st_mode) or version_dir.st_uid != 0 or version_dir.st_mode & 0o022:
        raise DeployError("Release storage directory is not safely root-owned")
    VERSIONS.chmod(0o755)
    failed = VERSIONS / f".failed-{head}-{item['id']}"
    if failed.exists():
        print(f"Main {head} already failed this artifact; rerun the workflow or investigate before retrying")
        return
    with tempfile.TemporaryDirectory(prefix=".deploy-", dir=VERSIONS) as d:
        staging = Path(d)
        stage = staging / "bundle"
        stage.mkdir(mode=0o755)
        unpack(download(item, token), stage, head)
        if main_head(token) != head:
            print("Main moved during download; leaving the current release in place")
            return
        # systemd sets umask 077, so give the unprivileged service read/traverse
        # access only to verified immutable public assets and the server binary.
        for directory, _, _ in os.walk(stage):
            Path(directory).chmod(0o755)
        if candidate.exists():
            # An earlier attempt may have staged this version. Point the service
            # at those bytes only if they match this verified artifact.
            previous = {p.relative_to(candidate): p for p in candidate.rglob("*") if p.is_file()}
            verified = {p.relative_to(stage): p for p in stage.rglob("*") if p.is_file()}
            if previous.keys() != verified.keys() or any(
                p.is_symlink() or file_hash(p) != file_hash(verified[name])
                for name, p in previous.items()
            ):
                # A rebuild of the same commit differs. The retained bundle is
                # discarded with the staging directory, never merged or trusted.
                if not replaceable(candidate):
                    raise DeployError("Previously staged version does not match the verified artifact")
                candidate.rename(staging / "replaced")
                stage.rename(candidate)
        else:
            stage.rename(candidate)
        try:
            promote(staging, candidate)
        except DeployError:
            failed.touch(mode=0o600)
            raise
    print(f"Deployed Parallax main {head}; binary and Astro site passed local health checks")


if __name__ == "__main__":
    try:
        deploy()
    except (DeployError, OSError, ValueError, subprocess.TimeoutExpired, zipfile.BadZipFile) as error:
        print(f"Parallax deployment stopped: {error if isinstance(error, DeployError) else type(error).__name__}", file=sys.stderr)
        sys.exit(1)
