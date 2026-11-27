# Harness adapter contract

The active interface is `parallax-kairos/crates/core/src/sources/mod.rs`. `Source: Send` exposes `name()`, optional `harness()`, `poll() -> Vec<Found>`, `state() -> serde_json::Value` and `restore(&Value)`. A `Found` holds observed timestamp, optional local working directory and a typed event `Kind`. The local working directory is resolved to a project; it is not a license to upload absolute paths.

Keep model identity separate from harness capability. An adapter must not award time because a model is expensive, a prompt is long, a diff is large or an API reports many tokens. The same timing rule applies to every model.

## Implementing an adapter

1. Identify the tool's authoritative local metadata format/version and required permissions. Read a bounded incremental tail or snapshot; avoid scanning entire multi-gigabyte logs every poll.
2. Map lifecycle events to typed `Kind` values: prompt metadata, agent start, reply completion, questions/permission answers, safe file/Git metadata as supported. Do not copy prompt/reply/source/command output.
3. Keep cursor/version/parser state in `state`; make `restore` tolerate missing/older fields and restart without replay inflation. File rotation, truncation and replacement need explicit handling.
4. Emit observed timestamps with consistent UTC mapping. Never invent a completion when a tool crashes; let the shared bounded-expiry/unknown semantics apply.
5. Resolve project attribution locally, honor exclusions and pause, and transform both path fields and project names through the recorder's keyed identity layer **before** sealing. Preserve friendly project names only in the private local map; never upload the map automatically. Do not independently hash a guessable path/name.
6. Register in `sources::all()` and preserve existing source names when changing implementation. Declare capabilities and tested source versions in the coverage record.
7. Add synthetic fixtures for ordinary turns, interrupted/missing completion, repeated polls, restart, rotation, oversized/malformed input, clock skew, no-space language and content-marker leakage. Exercise real capture only on consenting test machines.

An unsupported source version should stop or conservatively omit the affected signal and report degraded capability. A parser filename or mock fixture does not establish support for every release of that tool. The local recorder, shared replay rule and server allowlist must agree before shipping a new field.

## Current source inventory

Source modules include Claude/Claude history, Codex, Cursor, Copilot editor/CLI, Gemini CLI, opencode/Kilo CLI, Cline/Roo/Kilo, Qwen, Pi, Hermes, Amp and Antigravity; T3Code helpers also exist. This is an inventory of code, not a compatibility certification. Editor/WakaTime signals and browser localhost-testing signals complement harness events. Preserve any existing heartbeat relay rather than taking over another tracker's data without a clear user choice.

The supported WakaTime integration is the local agent relay configured by `parallax install` (unless `--keep-wakatime`) or `parallax wakatime on`. The central API rejects vanilla heartbeats containing raw entity/project/branch and unsupported fields. It accepts only the constrained opaque-identity format; pointing an unmodified plugin directly at the central service is unsupported. Existing third-party forwarding is separately chosen and may carry the original heartbeat to its previous destination.

| Coverage field | Record per adapter |
| --- | --- |
| Source/version | Tool build, format, test date and fixture version |
| Capabilities | Lifecycle, project, completion, question/permission, file/test/Git metadata |
| Platforms | OS/backend actually exercised; distinguish compiled and captured |
| Recovery | Rotation, restart, offline and missing-completion behavior |
| Privacy | Every emitted field, identifier treatment and marker-leak checks |
| Known limits | What becomes unknown/unreported and how the UI explains it |

Choose the pilot's first two high-usage harnesses from participant usage. Add more adapters when demand and fixture quality justify them. Keep the interface open to community integrations without tying credit to one vendor.
