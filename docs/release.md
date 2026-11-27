# Release and device validation

The root client workflow builds native Linux x86-64, Windows x86-64, macOS ARM64 and macOS x86-64 binaries. It tests core/release behavior and packages a manifest signed with a throwaway key. It publishes only CI artifacts, never a GitHub release, service deployment or real signing identity.

```sh
cd parallax-kairos
cargo build --locked --release -p parallax-cli -p parallax-agent -p parallax-release
cd ..
python3 scripts/package-client.py --target linux-x86_64 --test-key --output artifacts/client-linux
```

The script checks binary versions, creates checksums/manifest, verifies the signature and includes license/provenance files. Test-signed artifacts cannot be promoted as production updates. For a release, configure the intended public trust key in the client and supply its matching `PARALLAX_SIGNING_KEY` securely; run without `--test-key` so verification uses compiled trust. Never commit private signing material. Key rotation, trusted update origin, macOS signing/notarization and Windows Authenticode are distinct release gates. The manifest signature alone does not satisfy OS signing requirements.

The existing source installer/updater defaults include `parallax.example`; replace those with a verified service and verify the complete installer/update/download path before public promotion. Publish the exact corresponding AGPL source and dependency notices. A compiler success does not certify foreground capture, idle detection or low-spec reliability.

## Physical smoke matrix

Record OS/version, CPU/RAM, device age, display backend, power state, tool/version, commit and observer. Include a low-spec physical Windows laptop. Use synthetic projects and consent before collecting any real study data.

| Scenario | Expected observation |
| --- | --- |
| Clean install and first login | Clear collection explanation; paired account; first event appears without a manual timer |
| Short and long work; project switches | Correct project/day; no overlap counted twice; unknown remains visible |
| Unattended agent run | Runtime visible; no automatic human credit |
| Lock, sleep/wake, reboot | No invented activity during gaps; usable diagnostics and resumed capture |
| Offline queue and late upload | Same totals after resync; retry does not duplicate credit |
| Pause and excluded project | Future capture/upload boundary respected; previous data remains explicit |
| Unsupported backend/tool version | Visible capability limitation; no fabricated presence |
| Update and failed update rollback | Version/signature verified; data/cursor preserved; previous build recoverable |
| Device revocation | Old credential denied; reconnect behavior explicit |
| Uninstall | Startup/editor relay changes restored appropriately; retained local data disclosed |

## Footprint measurement

Find the existing `parallaxd` PID using OS tools. `footprint.py` does not start capture, read logs or change settings:

```sh
python3 scripts/footprint.py --pid 12345 --seconds 300 --interval 2 --scenario idle --output artifacts/windows-idle.json
```

Repeat during idle, typing, a large log rescan, offline capture and upload recovery on every supported OS. The script measures process CPU time (one-core percent) and resident memory. Measure battery drain, disk writes/size and wakeups separately with native instrumentation; compare against the same machine's no-tracker baseline. Include child-process overhead where applicable. Do not present these process samples as system-wide power use or capture accuracy.

Record p50/p95 resource results, crash/restart behavior, sample duration, repeated runs and known noise. Agree numeric limits before expanding the pilot. Do not create fabricated thresholds that pretend to be organizer requirements.
