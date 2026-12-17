# Kairos upstream history

This is a historical note from the initial rebrand. The current repository does not track `upstream-reference/` or `ARCHITECTURE_OPTIONS.md`. Parallax's current provenance and license are documented in [tracker/NOTICE.md](tracker/NOTICE.md), and the current Rust workspace is in `tracker/`.

- The initial rebrand snapshot recorded an unmodified export of https://github.com/hackclub/kairos at commit `500b7cf3264c1f8a77fea2fb843b0ecaf627304b`, created with `git archive` (298 files, no `.git`) and compared with a pinned clone.
- The snapshot was licensed under AGPL-3.0. See the current [upstream notice](tracker/NOTICE.md) and [tracker license](tracker/LICENSE) for the maintained attribution and license terms.
- The earlier plan was to keep changes outside `upstream-reference/` until an architecture choice in `ARCHITECTURE_OPTIONS.md`. Those paths are not part of the current tree; treat that rule as historical, not as current repository guidance.
- The original update procedure proposed exporting a newer upstream commit into a clean directory, diffing it, and recording the new hash. Current product changes and provenance are tracked in [tracker/CHANGES.md](tracker/CHANGES.md).
