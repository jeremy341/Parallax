# Kairos upstream copy

- `upstream-reference/` is an unmodified copy of https://github.com/hackclub/kairos at commit `500b7cf3264c1f8a77fea2fb843b0ecaf627304b`, exported with `git archive` (298 files, no `.git`). Verified identical to the pinned clone with `diff -rq`.
- Licence: AGPL-3.0 (`upstream-reference/LICENSE`). Keep it and the copyright notices. Anything we add that links to or modifies this code must also be AGPL-3.0 and source-available.
- Rule: do not edit files under `upstream-reference/` until we decide how (see ARCHITECTURE_OPTIONS.md, candidates 1 vs 2). Put our changes in separate directories or on a branch, so the diff against upstream stays visible.
- To update: re-export a newer upstream commit into a clean directory, diff, then replace and record the new hash here.
