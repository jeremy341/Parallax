---
title: "Privacy"
description: "Routine tracking, public sharing and review packets have separate boundaries."
---

## Routine tracking

The tracker records event times, coarse window class, presence/input masks, bounded counts, project/tool/session metadata and safe Git identifiers. It reads harness logs locally to derive metadata; it does not retain prompt/reply text, source contents, screenshots, keystroke characters, window titles or full browsing URLs as routine events.

New events replace file paths and project names with keyed opaque `file:v1:` and `project:v1:` IDs before sealing. The private per-install key and friendly project-name map stay local. Run `parallax projects` to inspect that map on your device. These IDs still reveal repeated work on the same file/project. Timing and explicitly saved labels/repository links can identify what you are working on; treat logs as private. Older logs may contain raw paths/project names and are not rewritten automatically.

Connecting an account uploads validated event metadata to the configured service for history and totals. An unconnected/local-only installation retains its log locally. WakaTime heartbeats routed through Parallax may also continue to their previous destination, such as Hackatime; see [WakaTime and Hackatime](/docs/wakatime/).

## Sharing and review

A public profile handle is separate from publishing your projects. New project history is private until you explicitly choose sharing. Routine event bodies, precise chronological activity and audit evidence are not public profile data.

Saving a project label or GitHub repository link is an explicit upload in project settings; the local name map is not automatically uploaded. Names are optional and sharing stays private unless you change it. The same visibility applies to merged project aliases.

A review packet is a frozen snapshot of a selected project and date range, including only that project's explicitly saved label/repository link. Preview the fields and intended recipient before submitting. Later project-settings changes do not amend an existing packet. Only its owner and explicitly authorized reviewer/program can access it while the grant is live. Grants expire after 30 days and can be revoked sooner. A reviewer verdict does not automatically mean the project or hours reached the Unified Projects DB. Revocation cannot recall a copy someone already downloaded.

## Your controls

- [`parallax pause` and `parallax exclude`](/docs/exclude-and-pause/) affect future collection. Previously recorded events remain until removed through the relevant data controls.
- Export your account data and inspect what is stored before sharing.
- Choose a server history horizon of 30, 90, 180 or 365 days (default 365). The server may keep at most 48 additional hours immediately before the horizon for replay context: an N+2-day raw upper bound. One derived focus checkpoint per device records the coarse class/opaque project at that boundary without the original event timestamp/hash, so retained activity is not lost when focus started earlier.
- Local logs are retained separately until manually removed; a server retention change does not erase them.
- Account deletion removes ordinary live activity and linked evidence. Previously moderated/banned accounts can leave the disclosed minimal HCA subject/trust/staff-note record for abuse prevention; ordinary deletion does not create that exception.
- Operator backups expire under the service's stated policy, not instantly on live deletion. Ask the operator for the actual expiry before participating.

To migrate older raw-path/project-name local logs without uploading that history, use `parallax login --from-now --server URL`. This retains the local log, revokes the prior device and starts a fresh upload boundary. If revocation fails, the account/cursor stays unchanged. Already uploaded data requires separate retention/deletion controls.

## What the tracker cannot know

Presence and a consistent event chain do not prove attention, honesty, learning or productive struggle. Quiet reading, off-device work and missing capabilities can remain uncertain. Reviewers should explain reductions or requests for clarification; uncertainty is not a fraud label.

On shared computers, use separate OS accounts and protect the data folder, local key and account token. Do not paste a real capture log or credential into a public issue. The repository's `docs/data-map.md` gives the complete field/access/retention map for operators.
