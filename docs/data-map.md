# Data map and privacy boundaries

This describes the proposed integrated release; verify it against the exact deployed commit. New controls do not retroactively sanitize an old capture log or recall a downloaded packet.

| Data | Local device | Central routine service | Reviewer | Public profile |
| --- | --- | --- | --- | --- |
| Event time, coarse class, presence/input mask, bounded counts | Sealed daily log | Validated typed events and derived spans/rollups | Only selected snapshot's timeline/aggregates | Chosen aggregates, not raw chronology |
| File identity | Keyed opaque `file:v1:` token in new events; private per-install key | Opaque token, no new raw file paths | Scoped selected evidence only | Not exposed |
| Project identity | Keyed opaque `project:v1:` token; friendly name in a private local map | Opaque token; local name mapping is not uploaded | Only the selected opaque project | Projects remain private until explicitly shared |
| Explicit project label/repository URL | Owner can inspect local names with `parallax projects` | Saved only by an owner settings action; optional label and validated GitHub URL | Selected project's saved metadata frozen in the preview | Label only for projects the owner explicitly shares |
| Tool/session identifiers and Git IDs/counts | Bounded metadata; can identify work | Typed allowlisted metadata | Selected project/date snapshot | No raw chronology or routine event bodies |
| Prompt/reply/code text, screenshots, input characters, titles and full browsing URLs | Not retained by the routine tracker; original harness logs can contain them | Rejected as routine upload fields | Outside the pilot packet schema | Never |
| Identity, login, devices and credentials | Minimum account/device configuration; keep private | Account linkage, sessions and hashed device/program credentials | Minimal authorized identity | Public profile handle; project labels/aggregates require separate sharing |
| Submission packet | Owner can download | Immutable reviewed snapshot and access grant | Recipient/program only, while grant active | Not published by submission |
| Review and confirmed external acceptance | Owner may export | Separate verdict and correction ledger | Scoped program/reviewer access | Only deliberately published summary, no participant record IDs |
| Moderation/security audit | Not part of capture | Minimal disclosed audit; moderated/banned account deletion may preserve HCA subject, trust and staff notes in `departed` | No blanket routine-history access | Never |
| Backups | Operator-controlled encrypted copies | Separate backup retention | No routine access | Never |

Opaque file and project IDs use a random local secret, not a plain hash of a guessable path/name. They preserve identity on that install without publishing names; they still reveal repeated activity. The private project-name map stays local. Explicitly saved names/URLs and timestamps can be sensitive: keep them out of logs/telemetry labels and make sharing visible. A packet freezes only the selected project's explicitly saved metadata before calculating its digest; later label/URL edits do not change the packet.

Owner project settings use `GET /api/app/project-settings?project=ID` and a CSRF-protected `POST` with `{csrf,project,display_name,repo_url,hidden}`. Aliases resolve to the canonical project. Labels are optional, at most 80 characters and contain no control characters. Repository links are optional `https://github.com/OWNER/REPOSITORY` URLs without credentials/query/fragment; the server does not fetch them. Sharing applies to the entire alias group and starts private. The dashboard supplies an owner-only `project_labels` presentation map while all API/filter identities remain stable opaque IDs.

Editor plugins use the local agent's WakaTime relay, which protects routine events before sealing. Direct vanilla WakaTime upload to the central Parallax server is unsupported: raw project/entity/branch fields and unsupported fields are rejected. Forwarding to an existing third-party WakaTime/Hackatime destination is a separate, user-chosen data flow with that service's own policy.

## Retention and removal

- **Server activity:** visible horizon 30/90/180/365 days, default 365. At most 48 additional hours of raw context immediately before the horizon supports bounded replay; the disclosed raw upper bound is N+2 days. One derived focus checkpoint per device can preserve the coarse class and opaque project at that boundary, without its original event timestamp/hash. Tool rollups are clamped to retained history. Only retained input and disclosed derived state can be replayed.
- **Local logs:** retained separately until manually removed. Server retention is not local deletion. Exclusions and pause apply to future capture; historical data needs its own deletion action.
- **Evidence:** submitted snapshots are immutable; their access grant lasts 30 days unless revoked sooner. Corrections create separate records/snapshots. Revocation blocks future access but cannot recall a copy already downloaded.
- **Account deletion:** removes ordinary live account activity and linked evidence according to the release's deletion transaction. Previously moderated/banned accounts may leave the specifically disclosed minimal `departed` moderation record; ordinary deletion does not create such a record. Do not promise that every security-related byte vanishes.
- **Backup copies:** follow operator policy, not immediate live deletion. Before pilot consent, publish the expiry period and restoration/deletion-replay procedure. The runbook proposes 30-day backups; storage lifecycle enforcement and restore drills are operator tasks.

## Older installations

Do not reseal historical events to strip fields: that changes their recorded chain. `parallax login --from-now --server URL` revokes the prior device, keeps its local logs and starts a fresh upload boundary. If revocation fails, the old account/cursor stays intact. Use server deletion/retention controls separately for already uploaded data. Do not upload old raw-path/project-name logs just to preserve a dashboard history.

## Required privacy evidence

Use synthetic marker secrets in every content/path field and test capture, ingestion, public views, packet exports and logs. Verify pause/exclusion, wrong-account/program denials, expiry/revocation, export, retention edge and deletion behavior. Independent reviewers should see only the selected project/range and cannot use an old program key or staff role to bypass the packet grant. Ask privacy-conscious pilot participants what they understood and whether they would use the system. Passing a schema test alone does not establish user acceptance.
