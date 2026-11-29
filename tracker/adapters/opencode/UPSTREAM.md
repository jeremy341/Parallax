# Source provenance

This directory includes an adapted, isolated helper derived from the publicly available Apache-2.0 licensed Datadog Trajectory source:

- Repo: https://github.com/datadog-labs/trajectory
- Pinned commit: `54c54ddec94c0bef7e515762cf0e0a14d7fc6fe4`
- Original file: `plugin/trajectory-opencode/src/capture-queue.ts`
- Adapted destination: `src/snapshot.ts`, function `snapshotParallaxPayload`
- Changes: isolated only the bounded detached plain-JSON snapshot routine; reduced limits; removed Trajectory transport, runtime, home/binary discovery, server, account and network dependencies; integrated an independent, Parallax-authored allowlist projector.
- License: Apache-2.0. Original license and NOTICE are retained here. New Parallax code remains subject to the repository's licensing arrangements.

**Status:** preparation primitive, not a live agent adapter. No raw prompts are stored; no native-client subscription or authenticated local transport is implemented by this directory. Source event identities and actor attribution still require validation against actual clients.
