# Desktop update behavior

This page describes the signed desktop updater in the Rust workspace. It is separate from the Nest server/site deployment helper in [deploy/nest/deploy_from_main.py](../deploy/nest/deploy_from_main.py).

## What is shipped

The desktop release has two executables per target: **parallax** and **parallaxd**. The release targets are Windows x64, macOS x64 and arm64, and Linux x64 and arm64. The release workflow builds Linux musl binaries, Windows MSVC binaries with the static CRT, and both macOS architectures.

The updater is enabled only when the executable was built with a valid **PARALLAX_RELEASE_PUBKEY**. The key is compiled into the updater. An unkeyed build reports that updates are disabled; changing **PARALLAX_SERVER** cannot add a trusted key. The source version is maintained in [`Cargo.toml`](../Cargo.toml). This checkout does not establish which tagged releases are currently published; confirm live release availability and the server's install status before describing a release as available.

## Building and signing a desktop release

The **release** GitHub Actions workflow is manually dispatched and defaults to a dry run. It checks that the CLI, core, release tool and agent package versions agree. A real publication must use an existing **vX.Y.Z** tag matching that version, set **dry_run** to false, and provide both the repository variable **PARALLAX_RELEASE_PUBKEY** and the matching **PARALLAX_SIGNING_KEY** secret (in the protected `release` environment). The workflow fails the production path if either is missing. The dry run derives a throwaway key and publishes nothing.

A release can also carry **manifest.json.p256.sig**, an ECDSA P-256 signature over the same manifest, for the first-install scripts. The workflow makes it once [packaging/release-p256.pub](../packaging/release-p256.pub) holds the public key and the **PARALLAX_P256_SIGNING_KEY** secret holds the private one; [INSTALLER-KEY.md](INSTALLER-KEY.md) has the steps. A dry run signs with a throwaway key of each kind.

The platform jobs build and upload target folders. The package job merges them into one **dist** tree and runs the release tool. From the tracker directory, the commands are:

    PARALLAX_SIGNING_KEY=<base64-encoded 32-byte seed> cargo run --locked -p parallax-release -- sign --dist dist --version X.Y.Z
    cargo run --locked -p parallax-release -- verify --dist dist --version X.Y.Z --pubkey <base64-public-key>

**parallax-release sign** requires both executables in every target folder. It hashes each binary with SHA-256 and records its byte size in **manifest.json**. The manifest is pretty JSON with a final newline; those exact bytes are signed with Ed25519. The signature is written as base64 in **manifest.json.sig**. The tool also writes a derived **SHA256SUMS** file in each target folder.

**parallax-release verify** verifies the Ed25519 signature against the supplied public key, checks the requested version, requires exactly the target folders and files described by the manifest, and checks each binary's size and SHA-256. It checks that each **SHA256SUMS** file exactly matches the sums derived from the signed manifest. The package job performs this verification after merging all platform artifacts and before archiving the desktop release. The archive is the artifact later attached to the GitHub release.

The release manifest covers the desktop binaries, not browser extension ZIP files. The workflow builds and uploads versioned extension ZIPs in a separate best-effort job. Those ZIPs are optional attachments and are not used by the desktop updater.

Publishing a GitHub release does **not** make installed clients update. The workflow attaches the signed archive to GitHub, but clients fetch from their configured Parallax server, not from GitHub. The optional Nest **parallax-release.timer** and **promote_release.py** now promote the latest stable signed bundle into **/srv/parallax/downloads/<version>/** and update **/srv/parallax/downloads/LATEST**. The helper validates the archive and signed files before promotion, then checks **/api/install-status** and restores the previous pointer if the server does not recognize all platform downloads. When the timer is not installed and enabled, an operator can use the manual verification and copy procedure in [the Nest runbook](../deploy/nest/README.md). Clients discover the manifest at **/download/latest/manifest.json** and fetch versioned binaries from **/download/<version>/<target>/<filename>**.

## What the installed updater verifies

The CLI and daemon fetch the latest manifest and signature over HTTPS from the saved account server, or from **PARALLAX_SERVER** when there is no saved account, or from the compiled default. **PARALLAX_SERVER** is an origin URL. The saved account takes precedence over the environment variable. **PARALLAX_DIR** selects the local data folder; **PARALLAX_SOCK** selects the Unix event socket. There is no supported Windows install-directory override: **paths::install_dir()** uses **dirs::data_local_dir()** and appends **Programs\Parallax** (normally under **%LOCALAPPDATA%**).

The updater rejects an absent or untrusted signature before it downloads binaries. It parses the signed version as SemVer and proceeds only when it is strictly newer than the installed version. Build metadata is not allowed in release versions. A valid older signed manifest is therefore not installed as a downgrade.

The client does not fetch **SHA256SUMS**. It verifies the signature over **manifest.json**, then streams the two selected binaries from the versioned paths and checks each byte count and SHA-256 against the signed manifest. It limits the manifest to 256 KiB, the signature to 1 KiB, and each binary to 512 MiB. The release tool and workflow verify the **SHA256SUMS** files and the full release tree before publication.

The first-install scripts in [packaging/install.ps1](../packaging/install.ps1) and [packaging/install.sh](../packaging/install.sh) are a separate bootstrap path. The server writes its pinned public keys into them, and they verify the manifest before they check each binary's size and SHA-256 against it. With a P-256 key pinned and **manifest.json.p256.sig** published, they use what the system has (Windows itself, or any **openssl**). Otherwise they verify **manifest.json.sig**, which takes OpenSSL 3; they look for the copy Git for Windows, Homebrew or MacPorts installed as well as the one on **PATH**. A computer that can check neither installs nothing. The scripts themselves arrive over HTTPS, so their integrity depends on the server that serves them.

They refuse a system the release does not run on before downloading the programs: Windows older than 10, 32-bit Windows, Windows 10 on ARM, and macOS older than 12. Windows 11 on ARM runs the x64 programs.

## Installing an update

Run this from a terminal:

    parallax update --check
    parallax update

**--check** reports whether the latest signed manifest is newer and does not install anything. Without **--check**, the CLI takes the exclusive update lock in the data folder, removes leftovers from the previous trial, downloads and verifies both files, smoke-tests **parallaxd --version**, swaps both executables, refreshes an existing startup entry, and releases the lock. If the daemon is running, the CLI starts the new daemon with a handover argument and asks the old daemon to exit by PID. If it is not running, the new version starts at the next login. If the update lock is already held, the command asks the user to try again shortly. The manual CLI path does not consult the automatic rollback skip-version marker.

The client stages files in **.parallax-update** beside the install directory so the final renames stay on one filesystem. It creates new files rather than overwriting them, checks the size and hash while streaming, syncs each file, and runs the new daemon with **--version** before replacing anything. A failed download or smoke test removes staging and leaves the installed files in place. During the swap, the old files are set aside; if a later rename fails, already-replaced files are restored.

On Windows an executable that is currently running cannot be overwritten, so the updater renames it to an **.old** filename (using a PID-specific name if needed) and places the staged executable at its original path. On macOS and Linux it uses a hard link or copy for the old file, then renames the new file into place. Unix downloads are made executable.

## Daemon automatic checks, restart and rollback

Automatic updates run only when **parallaxd** is running from the canonical install directory and the build has a trusted release key. Development or copied binaries outside that folder do not self-update. After startup, the updater waits 2 minutes, then cleans old trial files if it can acquire the lock and performs a check. A successful check or no-update result is followed by a 20-minute interval plus positive jitter of less than 2 minutes 30 seconds. Failures are logged and retried after 5, 10, then 20 minutes, capped at 20 minutes, with positive jitter below one eighth of the current delay. A successful check resets the failure count.

The daemon and CLI share the same exclusive update lock. If another update owns it, the daemon treats that check as a failure and retries later. After installing, the daemon restarts into the new version. Under systemd it exits with status 75 so **RestartForceExitStatus=75** starts the replacement; under launchd it exits unsuccessfully so the configured **KeepAlive** restarts it. On Windows and when no supported supervisor is detected, it starts the previous daemon as a short-term watcher and starts the new daemon with **--replace**. The Windows path asks **parallax.exe uninstall-entry** to refresh an existing Apps entry before handover.

The new daemon records a trial and retains the previous binaries. If the new version repeatedly starts but does not stay running, a later startup puts the old files back and writes that failed version to **update-skip**. Windows' watcher also checks after 45 seconds and again 55 seconds later; if the new daemon is not holding the instance lock, it restores and starts the previous daemon. After the new daemon has remained up for the initial 2-minute interval, it removes the old files and trial record. Rollback only restores the previous local binaries; it does not undo server-side migrations or data changes.

## Offline, invalid signatures and version rollback

If the host is offline, a request times out, a response is missing, or the signature is invalid, the CLI reports an error and installs nothing. The daemon logs the failure and continues running its current version; it retries on the backoff schedule. A bad binary size or hash also aborts before swap and leaves the old install intact. The previous version is retained for startup rollback only after a successful swap.

Automatic rollback marks the failed version in the data folder. The daemon skips that exact version while it remains the latest release; a later version can still install. A manual **parallax update** does not honor that marker and can retry the same release.

The server has an operator-configured minimum-version gate through **PARALLAX_MIN_AGENT_VERSION**. When configured, it rejects event uploads from older clients before writing new events and tells the agent to update; queued events stay on the device for a retry after the update. The gate is unset by the Nest provisioning defaults, so successful automatic updates are not an enforcement boundary unless an operator configures the minimum.

## Safe Windows rehearsal and verification boundary

Run the offline sandbox rehearsal from the repository root:

    powershell -NoProfile -ExecutionPolicy Bypass -File tracker/tests/update-rehearsal.ps1

The script creates a throwaway Ed25519 seed, asks **parallax-release** for its public key, builds fake 9.9.1 and 9.9.2 Windows binaries, signs both fake releases, and serves them on an ephemeral loopback port. The Rust rehearsals install only under a new OS temp directory and cover a newer manifest, a tampered binary, a bad signature, a truncated download, a successful install, a replayed older manifest, and the daemon's automatic check/install function without prompting.

This Windows rehearsal intentionally does not run **parallax update --check**, the user-facing **parallax update**, or a full daemon timer/restart. The CLI install path is fixed to the OS Known Folder location and has no supported test override. The full Windows restart path can also refresh the current user's Run/Apps registration. Adding an override or touching that real install/registry would change product behavior or violate the rehearsal boundary. The script prints these cases as **SKIP**; the core suite has Unix-gated transaction tests for swap and rollback, but they are not proof of Windows file replacement behavior.
